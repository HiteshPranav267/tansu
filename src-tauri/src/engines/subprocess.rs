//! Runs a subprocess engine: writes the cell to a temp file, runs each
//! command line in turn, streams stdout/stderr live, then collects files.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::manifest::{expand, split_args, Cwd, Manifest};
use super::outputs::{self, Output};
use super::process::command;

/// Shared between the run and the Interrupt button.
#[derive(Default)]
pub struct RunControl {
    pub cancel: AtomicBool,
    pub child: Mutex<Option<Child>>,
}

impl RunControl {
    pub fn interrupt(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(c) = self
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            let _ = c.kill();
        }
    }
}

pub struct RunCtx<'a> {
    pub bundle: &'a Path,
    pub cell_id: &'a str,
    pub source: &'a str,
    pub attrs: &'a [(String, String)],
    pub params: &'a [(String, String)],
    /// Temp folder for this cell's run (`{out}`).
    pub scratch: PathBuf,
    pub control: Arc<RunControl>,
    pub emit: &'a (dyn Fn(Output) + Sync),
}

pub struct RunOutcome {
    pub status: String,
    pub commands: Vec<String>,
    pub outputs: Vec<Output>,
}

const MAX_TEXT: usize = 2 * 1024 * 1024;

/// Collected streams; neighbouring chunks of the same stream are merged.
#[derive(Default)]
struct Streams {
    items: Vec<Output>,
    bytes: usize,
    truncated: bool,
}

impl Streams {
    fn push(&mut self, name: &str, text: &str) -> bool {
        if self.bytes > MAX_TEXT {
            self.truncated = true;
            return false;
        }
        self.bytes += text.len();
        if let Some(Output::Stream { name: n, text: t }) = self.items.last_mut() {
            if n == name {
                t.push_str(text);
                return true;
            }
        }
        self.items.push(Output::Stream {
            name: name.into(),
            text: text.into(),
        });
        true
    }
}

pub fn run(m: &Manifest, ctx: &RunCtx) -> RunOutcome {
    let fail = |msg: String| RunOutcome {
        status: "error".into(),
        commands: vec![],
        outputs: vec![error("EngineError", &msg)],
    };
    let _ = std::fs::remove_dir_all(&ctx.scratch);
    if let Err(e) = std::fs::create_dir_all(&ctx.scratch) {
        return fail(format!("could not create a temp folder: {e}"));
    }
    let file = ctx.scratch.join(format!("cell{}", m.file_ext));
    if let Err(e) = std::fs::write(&file, ctx.source) {
        return fail(format!("could not write the cell to a temp file: {e}"));
    }
    let vars = variables(m, ctx, &file);
    let cwd = match m.cwd {
        Cwd::Notebook => ctx.bundle.to_path_buf(),
        Cwd::Out => ctx.scratch.clone(),
    };

    let streams = Mutex::new(Streams::default());
    let mut commands = Vec::new();
    let mut status = "ok".to_string();
    let started = Instant::now();
    for line in m.lines() {
        let args = expand(&split_args(&line), &vars);
        if args.is_empty() {
            continue;
        }
        commands.push(args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "));
        match run_step(m, ctx, &args, &cwd, &streams, started) {
            Ok(true) => {}
            Ok(false) => {
                status = "error".into();
                break;
            }
            Err(s) => {
                status = s;
                break;
            }
        }
    }

    let mut outputs = std::mem::take(&mut streams.lock().unwrap_or_else(|e| e.into_inner()).items);
    if streams.lock().map(|s| s.truncated).unwrap_or(false) {
        outputs.push(Output::Stream {
            name: "stderr".into(),
            text: "\n… output truncated (over 2 MB)\n".into(),
        });
    }
    match status.as_str() {
        "timeout" => outputs.push(error(
            "Timeout",
            &format!("stopped after {} s", m.timeout_s),
        )),
        "interrupted" => outputs.push(error("Interrupted", "stopped by the user")),
        _ => {}
    }
    outputs.extend(collect(m, ctx));
    RunOutcome {
        status,
        commands,
        outputs,
    }
}

fn error(ename: &str, evalue: &str) -> Output {
    Output::Error {
        ename: ename.into(),
        evalue: evalue.into(),
        traceback: vec![],
    }
}

fn quote(a: &str) -> String {
    if a.contains(char::is_whitespace) {
        format!("\"{a}\"")
    } else {
        a.to_string()
    }
}

fn variables(m: &Manifest, ctx: &RunCtx, file: &Path) -> HashMap<String, String> {
    let exe = ctx
        .scratch
        .join(if cfg!(windows) { "cell.exe" } else { "cell" });
    let mut v = HashMap::from([
        ("file".to_string(), file.display().to_string()),
        ("out".to_string(), ctx.scratch.display().to_string()),
        ("dir".to_string(), ctx.bundle.display().to_string()),
        ("exe".to_string(), exe.display().to_string()),
        ("stem".to_string(), "cell".to_string()),
        ("cell".to_string(), ctx.cell_id.to_string()),
    ]);
    // Only attributes the manifest allows; missing ones become empty.
    for a in &m.attrs {
        let val = ctx
            .attrs
            .iter()
            .find(|(k, _)| k == a)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        v.insert(format!("attr.{a}"), val);
    }
    v
}

/// Ok(success) or Err(status) for timeout / interrupted.
fn run_step(
    m: &Manifest,
    ctx: &RunCtx,
    args: &[String],
    cwd: &Path,
    streams: &Mutex<Streams>,
    started: Instant,
) -> Result<bool, String> {
    let mut cmd = command(args);
    // Parameters are also visible to any tool as TANSU_PARAM_<name>.
    for (n, v) in ctx.params {
        cmd.env(format!("TANSU_PARAM_{n}"), v.trim_matches('"'));
    }
    let spawned = cmd
        .current_dir(cwd)
        .env("TANSU_OUT", &ctx.scratch)
        .env("MPLBACKEND", "Agg")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("could not start `{}`: {e}\n", args[0]);
            send(streams, ctx, "stderr", msg);
            return Ok(false);
        }
    };
    let (out, err) = (child.stdout.take(), child.stderr.take());
    *ctx.control.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);

    // Scoped threads may borrow `ctx` and `streams`: Rust guarantees they
    // finish before `scope` returns.
    std::thread::scope(|s| {
        s.spawn(|| pump(out, "stdout", streams, ctx));
        s.spawn(|| pump(err, "stderr", streams, ctx));

        let limit = (m.timeout_s > 0).then(|| Duration::from_secs(m.timeout_s));
        let result = loop {
            if ctx.control.cancel.load(Ordering::SeqCst) {
                break Err("interrupted".to_string());
            }
            if limit.is_some_and(|l| started.elapsed() > l) {
                break Err("timeout".to_string());
            }
            {
                let mut slot = ctx.control.child.lock().unwrap_or_else(|e| e.into_inner());
                match slot.as_mut().map(|c| c.try_wait()) {
                    Some(Ok(Some(st))) => break Ok(st.success()),
                    Some(Ok(None)) => {}
                    _ => break Ok(false),
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        if let Some(mut c) = ctx
            .control
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            if result.is_err() {
                let _ = c.kill();
            }
            let _ = c.wait();
        }
        result
    })
}

fn send(streams: &Mutex<Streams>, ctx: &RunCtx, name: &str, text: String) {
    // Tools print the temp file's full path (`C:\...\run\ab12\c-1\cell.sv:22`);
    // show just `cell.sv:22`.
    let dir = ctx.scratch.display().to_string();
    let text = text
        .replace(&format!("{dir}\\"), "")
        .replace(&format!("{dir}/"), "")
        .replace(&dir, ".");
    if streams
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(name, &text)
    {
        (ctx.emit)(Output::Stream {
            name: name.into(),
            text,
        });
    }
}

/// Read a pipe line by line, saving and emitting each chunk.
fn pump<R: Read>(pipe: Option<R>, name: &str, streams: &Mutex<Streams>, ctx: &RunCtx) {
    let Some(pipe) = pipe else { return };
    let mut r = BufReader::new(pipe);
    let mut buf = Vec::new();
    while r.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
        send(
            streams,
            ctx,
            name,
            String::from_utf8_lossy(&buf).into_owned(),
        );
        buf.clear();
    }
}

/// Copy files the run produced (images, CSV, VCD…) into `outputs/`.
fn collect(m: &Manifest, ctx: &RunCtx) -> Vec<Output> {
    let mut out = Vec::new();
    let mut n = 0;
    for spec in &m.outputs {
        let Some(glob) = &spec.glob else { continue };
        let pattern = glob
            .trim_start_matches("{out}/")
            .trim_start_matches("{out}\\");
        for f in outputs::glob_files(&ctx.scratch, pattern) {
            let Ok(bytes) = std::fs::read(&f) else {
                continue;
            };
            let ext = f
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("bin")
                .to_lowercase();
            n += 1;
            let Ok(path) = outputs::save_file(ctx.bundle, ctx.cell_id, n, &ext, &bytes) else {
                continue;
            };
            out.push(match spec.kind.as_str() {
                "image" => Output::Image {
                    mime: if ext == "svg" {
                        "image/svg+xml".into()
                    } else {
                        format!("image/{ext}")
                    },
                    path,
                },
                kind => Output::File {
                    kind: kind.into(),
                    path,
                },
            });
        }
    }
    out
}
