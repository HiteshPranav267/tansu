//! Jupyter kernels. Rust starts `bridge.py` with the user's Python; the bridge
//! runs the kernel through `jupyter_client` and sends JSON lines back.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use super::manifest::Manifest;
use super::process::command;

pub const BRIDGE: &str = include_str!("bridge.py");

pub struct Kernel {
    stdin: Mutex<ChildStdin>,
    events: Mutex<Receiver<Value>>,
    child: Mutex<Child>,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
    /// e.g. "python 3.14.7", shown in the status bar.
    pub label: String,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Kernel {
    pub fn start(m: &Manifest, bridge: &Path, cwd: &Path) -> Result<Kernel, String> {
        let python = m.python.clone().unwrap_or_else(|| "python".into());
        let kernel = m.kernel.clone().unwrap_or_else(|| "python3".into());
        let args = vec![
            python.clone(),
            "-u".into(),
            bridge.display().to_string(),
            kernel.clone(),
            cwd.display().to_string(),
        ];
        // The kernel inherits this, so cells can `import tansu_helpers`
        // (written next to the bridge).
        let helpers = bridge
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let sep = if cfg!(windows) { ";" } else { ":" };
        let pythonpath = match std::env::var("PYTHONPATH") {
            Ok(old) if !old.is_empty() => format!("{helpers}{sep}{old}"),
            _ => helpers,
        };
        let mut child = command(&args)
            .current_dir(cwd)
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONPATH", pythonpath)
            .env("TANSU_STARTUP", m.startup.as_deref().unwrap_or_default())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not start `{python}`: {e}"))?;

        // One thread turns stdout lines into JSON events; another keeps the
        // last lines of stderr for error messages.
        let (tx, rx) = std::sync::mpsc::channel();
        let out = child.stdout.take().ok_or("no stdout")?;
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        let err = child.stderr.take().ok_or("no stderr")?;
        let t2 = tail.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let mut t = lock(&t2);
                t.push_back(line);
                if t.len() > 40 {
                    t.pop_front();
                }
            }
        });
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let k = Kernel {
            stdin: Mutex::new(stdin),
            events: Mutex::new(rx),
            child: Mutex::new(child),
            stderr_tail: tail,
            label: kernel,
        };

        // Wait for "ready" (or a fatal error) before accepting code.
        let first = lock(&k.events).recv_timeout(Duration::from_secs(120));
        match first {
            Ok(v) if v["ev"] == "ready" => {
                let lang = v["language"].as_str().unwrap_or_default();
                let ver = v["version"].as_str().unwrap_or_default();
                let label = format!("{lang} {ver}").trim().to_string();
                Ok(Kernel {
                    label: if label.is_empty() {
                        k.label.clone()
                    } else {
                        label
                    },
                    ..k
                })
            }
            Ok(v) => {
                k.kill();
                Err(v["message"]
                    .as_str()
                    .unwrap_or("kernel failed to start")
                    .to_string())
            }
            Err(_) => {
                let tail = k.stderr_text();
                k.kill();
                Err(format!("kernel did not start. {tail}").trim().to_string())
            }
        }
    }

    fn send(&self, v: Value) -> Result<(), String> {
        let mut s = lock(&self.stdin);
        writeln!(s, "{v}")
            .and_then(|_| s.flush())
            .map_err(|_| "the kernel has stopped".to_string())
    }

    /// Run code; `on_event` sees every bridge event until "done".
    pub fn execute(&self, code: &str, on_event: impl FnMut(&Value)) -> Result<(), String> {
        self.execute_opts(code, false, on_event)
    }

    /// `silent`: no execution count and no history (used for parameters).
    pub fn execute_opts(
        &self,
        code: &str,
        silent: bool,
        mut on_event: impl FnMut(&Value),
    ) -> Result<(), String> {
        let events = lock(&self.events);
        // Drop leftovers from an earlier, interrupted run.
        while events.try_recv().is_ok() {}
        self.send(json!({ "op": "execute", "code": code, "silent": silent }))?;
        loop {
            match events.recv_timeout(Duration::from_millis(500)) {
                Ok(v) if v["ev"] == "done" => return Ok(()),
                Ok(v) => on_event(&v),
                Err(RecvTimeoutError::Timeout) if self.alive() => {}
                Err(_) => {
                    return Err(format!("the kernel stopped. {}", self.stderr_text())
                        .trim()
                        .to_string())
                }
            }
        }
    }

    pub fn interrupt(&self) -> Result<(), String> {
        self.send(json!({ "op": "interrupt" }))
    }

    pub fn alive(&self) -> bool {
        matches!(lock(&self.child).try_wait(), Ok(None))
    }

    fn stderr_text(&self) -> String {
        lock(&self.stderr_tail)
            .iter()
            .rev()
            .take(6)
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn kill(&self) {
        let _ = lock(&self.child).kill();
    }

    /// Ask the bridge to shut the kernel down; force it after two seconds.
    pub fn shutdown(&self) {
        let _ = self.send(json!({ "op": "shutdown" }));
        for _ in 0..40 {
            if !self.alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.kill();
    }
}

/// Minimal standard base64 decoder for kernel images (ignores whitespace).
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let clean: Vec<u8> = s
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..chunk.len().saturating_sub(1)]);
    }
    Some(out)
}
