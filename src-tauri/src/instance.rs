//! One Tansu at a time. With the window hidden it is easy to start the app
//! again; the second one asks the first to show itself, and leaves.
//!
//! The first holds a lock on a file, which Windows frees even after a crash,
//! and listens on a port of this computer only. A connection there can do one
//! thing: show the window.

use std::fs::File;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

pub struct Only {
    _lock: File, // held until the app ends
    listener: Option<TcpListener>,
}

impl Only {
    /// Call `show` whenever another Tansu was started.
    pub fn listen(self, show: impl Fn() + Send + 'static) {
        std::thread::spawn(move || {
            // A closure takes only the fields it uses; this makes it keep the lock too.
            let only = self;
            let Some(listener) = &only.listener else {
                // No port to be had: still keep the lock.
                loop {
                    std::thread::park();
                }
            };
            for _ in listener.incoming().flatten() {
                show();
            }
        });
    }
}

/// `None` if Tansu is running already; it has been asked to show its window.
pub fn claim(data_dir: &Path) -> std::io::Result<Option<Only>> {
    std::fs::create_dir_all(data_dir)?;
    // The dev build and the installed app may run side by side.
    let name = if cfg!(debug_assertions) {
        "running.dev"
    } else {
        "running"
    };
    let port_file = data_dir.join(format!("{name}.port"));
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join(format!("{name}.lock")))?;
    if lock.try_lock().is_err() {
        // The first one may still be starting: give it a moment to write its port.
        for _ in 0..20 {
            let port = std::fs::read_to_string(&port_file)
                .ok()
                .and_then(|t| t.trim().parse::<u16>().ok());
            if let Some(port) = port {
                let to = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
                if TcpStream::connect_timeout(&to, Duration::from_millis(300)).is_ok() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        return Ok(None);
    }
    let _ = std::fs::remove_file(&port_file); // left by an earlier run
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
    if let Some(addr) = listener.as_ref().and_then(|l| l.local_addr().ok()) {
        std::fs::write(&port_file, addr.port().to_string())?;
    }
    Ok(Some(Only {
        _lock: lock,
        listener,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;
    use std::sync::mpsc;

    #[test]
    fn the_second_one_wakes_the_first() {
        let dir = scratch_dir("instance");
        let first = claim(&dir).unwrap().expect("nothing is running yet");
        let (tx, rx) = mpsc::channel();
        first.listen(move || tx.send(()).unwrap());
        assert!(claim(&dir).unwrap().is_none());
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn a_crash_leaves_nothing_in_the_way() {
        let dir = scratch_dir("instance-crash");
        drop(claim(&dir).unwrap().unwrap());
        assert!(claim(&dir).unwrap().is_some());
    }
}
