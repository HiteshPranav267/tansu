//! Serial monitor: one reader thread per open port. Lines are stamped with
//! the time since the port was opened and handed over in small batches.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    /// Seconds since the port was opened.
    pub t: f64,
    pub text: String,
}

/// What the reader thread reports.
pub enum Event {
    Lines(Vec<Line>),
    /// The port was closed, or is gone (then with the reason).
    Closed(Option<String>),
}

struct Session {
    port: String,
    stop: Arc<AtomicBool>,
    writer: Mutex<Box<dyn Write + Send>>,
    thread: JoinHandle<()>,
}

/// Every open port, keyed by `notebook#cell`.
#[derive(Default)]
pub struct SerialHub {
    open: Mutex<HashMap<String, Session>>,
}

#[derive(Debug, Serialize)]
pub struct PortInfo {
    /// `COM5`.
    pub name: String,
    /// `USB-SERIAL CH340`, or empty.
    pub description: String,
}

#[cfg(desktop)]
pub fn ports() -> Result<Vec<PortInfo>, String> {
    use serialport::SerialPortType;
    let list = serialport::available_ports().map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .map(|p| PortInfo {
            description: match p.port_type {
                SerialPortType::UsbPort(u) => u.product.or(u.manufacturer).unwrap_or_default(),
                SerialPortType::BluetoothPort => "Bluetooth".into(),
                _ => String::new(),
            },
            name: p.port_name,
        })
        .collect())
}

#[cfg(mobile)]
pub fn ports() -> Result<Vec<PortInfo>, String> {
    Ok(Vec::new())
}

impl SerialHub {
    #[cfg(desktop)]
    pub fn open(
        &self,
        key: &str,
        port: &str,
        baud: u32,
        emit: impl Fn(Event) + Send + 'static,
    ) -> Result<(), String> {
        self.close(key);
        if let Some(other) = self.user_of(port) {
            return Err(format!("{port} is already open in {other}"));
        }
        let mut reader = serialport::new(port, baud)
            .timeout(Duration::from_millis(40))
            .open()
            .map_err(|e| format!("could not open {port}: {e}"))?;
        // Many boards only start sending once DTR is raised.
        let _ = reader.write_data_terminal_ready(true);
        let writer = reader.try_clone().map_err(|e| e.to_string())?;
        self.attach(key, port, reader, Box::new(writer), emit);
        Ok(())
    }

    #[cfg(mobile)]
    pub fn open(
        &self,
        _key: &str,
        _port: &str,
        _baud: u32,
        _emit: impl Fn(Event) + Send + 'static,
    ) -> Result<(), String> {
        Err("serial ports need the desktop app".into())
    }

    #[cfg_attr(mobile, allow(dead_code))]
    fn attach(
        &self,
        key: &str,
        port: &str,
        reader: impl Read + Send + 'static,
        writer: Box<dyn Write + Send>,
        emit: impl Fn(Event) + Send + 'static,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || pump(reader, &flag, &emit));
        let session = Session {
            port: port.into(),
            stop,
            writer: Mutex::new(writer),
            thread,
        };
        self.lock().insert(key.into(), session);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Session>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The notebook that has this port open right now.
    #[cfg_attr(mobile, allow(dead_code))]
    fn user_of(&self, port: &str) -> Option<String> {
        self.lock()
            .iter()
            .find(|(_, s)| s.port.eq_ignore_ascii_case(port) && !s.thread.is_finished())
            .map(|(k, _)| k.split('#').next().unwrap_or_default().to_string())
    }

    pub fn write(&self, key: &str, text: &str) -> Result<(), String> {
        let open = self.lock();
        let s = open.get(key).ok_or("the port is not open")?;
        let mut w = s.writer.lock().unwrap_or_else(|e| e.into_inner());
        w.write_all(text.as_bytes())
            .and_then(|()| w.flush())
            .map_err(|e| e.to_string())
    }

    /// Stop the reader and release the port before returning.
    pub fn close(&self, key: &str) {
        let session = self.lock().remove(key);
        if let Some(s) = session {
            s.stop.store(true, Ordering::SeqCst);
            let _ = s.thread.join();
        }
    }

    pub fn close_all(&self) {
        let keys: Vec<String> = self.lock().keys().cloned().collect();
        for k in keys {
            self.close(&k);
        }
    }
}

const BATCH: Duration = Duration::from_millis(50);
const MAX_LINE: usize = 4096;

/// Read until told to stop, the port fails, or the stream ends.
fn pump(mut port: impl Read, stop: &AtomicBool, emit: &impl Fn(Event)) {
    let started = Instant::now();
    let mut buf = [0u8; 4096];
    let mut partial: Vec<u8> = Vec::new();
    let mut batch: Vec<Line> = Vec::new();
    let mut sent = Instant::now();
    let reason = loop {
        if stop.load(Ordering::SeqCst) {
            break None;
        }
        match port.read(&mut buf) {
            Ok(0) => break Some("the port closed".to_string()),
            Ok(n) => {
                let t = started.elapsed().as_secs_f64();
                for &c in &buf[..n] {
                    if c == b'\n' || partial.len() >= MAX_LINE {
                        batch.push(line(t, &mut partial));
                    }
                    if c != b'\n' {
                        partial.push(c);
                    }
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => break Some(e.to_string()),
        }
        if !batch.is_empty() && sent.elapsed() >= BATCH {
            emit(Event::Lines(std::mem::take(&mut batch)));
            sent = Instant::now();
        }
    };
    if !partial.is_empty() {
        batch.push(line(started.elapsed().as_secs_f64(), &mut partial));
    }
    if !batch.is_empty() {
        emit(Event::Lines(batch));
    }
    emit(Event::Closed(reason));
}

fn line(t: f64, bytes: &mut Vec<u8>) -> Line {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches('\r').to_string();
    bytes.clear();
    Line { t, text }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A pretend port: hands out chunks, then times out (or ends).
    struct Fake {
        chunks: Vec<&'static [u8]>,
        ends: bool,
    }
    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.chunks.is_empty() {
                std::thread::sleep(Duration::from_millis(2));
                return if self.ends {
                    Ok(0)
                } else {
                    Err(ErrorKind::TimedOut.into())
                };
            }
            let c = self.chunks.remove(0);
            buf[..c.len()].copy_from_slice(c);
            Ok(c.len())
        }
    }

    #[test]
    fn splits_lines_across_reads() {
        let (tx, rx) = mpsc::channel();
        let fake = Fake {
            chunks: vec![b"temp=2", b"4.5\r\ntem", b"p=25\n", b"tail"],
            ends: true,
        };
        pump(fake, &AtomicBool::new(false), &|e| tx.send(e).unwrap());
        drop(tx);
        let mut text = Vec::new();
        let mut closed = None;
        for e in rx {
            match e {
                Event::Lines(l) => text.extend(l.into_iter().map(|l| l.text)),
                Event::Closed(r) => closed = r,
            }
        }
        assert_eq!(text, ["temp=24.5", "temp=25", "tail"]);
        assert!(closed.is_some());
    }

    #[test]
    fn close_stops_the_reader_and_frees_the_port() {
        let hub = SerialHub::default();
        let (tx, rx) = mpsc::channel();
        let fake = Fake {
            chunks: vec![b"hi\n"],
            ends: false,
        };
        hub.attach("nb#c", "COM9", fake, Box::new(Vec::new()), move |e| {
            let _ = tx.send(e);
        });
        assert_eq!(hub.user_of("com9").as_deref(), Some("nb"));
        hub.write("nb#c", "go\n").unwrap();
        hub.close("nb#c");
        assert!(hub.user_of("COM9").is_none());
        assert!(hub.write("nb#c", "x").is_err());
        assert!(rx.iter().any(|e| matches!(e, Event::Closed(None))));
    }
}
