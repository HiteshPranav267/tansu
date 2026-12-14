//! Starting external programs without a console window flashing up, and
//! waiting for them with a time limit.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A `Command` for `args[0]` with the rest as arguments. No shell is involved.
pub fn command(args: &[String]) -> Command {
    let mut cmd = Command::new(resolve(&args[0]));
    cmd.args(&args[1..]);
    #[cfg(windows)]
    {
        // Windows-only trait: lets us pass process creation flags.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Tools installed with npm are `.cmd` files on Windows, which `Command`
/// doesn't look for by itself, and MSYS2 calls its `make` `mingw32-make`.
/// Everything else is left as written.
#[cfg(windows)]
fn resolve(name: &str) -> std::ffi::OsString {
    let bare = !name.contains(['/', '\\', '.']);
    let path = std::env::var_os("PATH").filter(|_| bare);
    let dirs = || path.iter().flat_map(std::env::split_paths);
    for dir in dirs() {
        if dir.join(format!("{name}.exe")).is_file() {
            break;
        }
        let script = dir.join(format!("{name}.cmd"));
        if script.is_file() {
            return script.into_os_string();
        }
    }
    let has = |exe: &str| dirs().any(|d| d.join(exe).is_file());
    if name == "make" && !has("make.exe") && has("mingw32-make.exe") {
        return "mingw32-make".into();
    }
    name.into()
}
#[cfg(not(windows))]
fn resolve(name: &str) -> std::ffi::OsString {
    name.into()
}

/// Run to completion with a time limit; returns (success, stdout + stderr).
pub fn run_capture(args: &[String], timeout: Duration) -> Result<(bool, String), String> {
    run_split(args, timeout).map(|(ok, out, err)| (ok, out + &err))
}

/// The same, with stdout and stderr kept apart.
pub fn run_split(args: &[String], timeout: Duration) -> Result<(bool, String, String), String> {
    if args.is_empty() {
        return Err("empty command".into());
    }
    let mut child = command(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", args[0]))?;
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let ok = wait_with_timeout(&mut child, timeout)?;
    Ok((
        ok,
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    ))
}

fn drain<R: Read + Send + 'static>(r: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut s);
        }
        String::from_utf8_lossy(&s).into_owned()
    })
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Result<bool, String> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(status.success());
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err("timed out".into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
