//! Where to look for tools.
//!
//! A running program keeps the PATH it was started with, so a tool installed
//! since then would stay "not found" until the next restart. And several
//! installers (KiCad, Octave, Wireshark) never add themselves to PATH at all.
//! `refresh` adds both to our own PATH, which every engine inherits.

use std::path::{Path, PathBuf};

/// Folders that installers use without telling PATH. `%NAME%` is an
/// environment variable; a `*` in a name stands for anything, such as a version.
const USUAL: &[&str] = &[
    r"%LOCALAPPDATA%\Microsoft\WinGet\Links",
    r"%APPDATA%\npm",
    r"%USERPROFILE%\.platformio\penv\Scripts",
    r"%LOCALAPPDATA%\Pandoc",
    r"%LOCALAPPDATA%\Programs\KiCad\*\bin",
    r"%ProgramFiles%\KiCad\*\bin",
    r"%ProgramFiles%\Wireshark",
    r"%ProgramFiles%\Pandoc",
    r"%ProgramFiles(x86)%\Arm GNU Toolchain arm-none-eabi\*\bin",
    r"%ProgramFiles%\Arm GNU Toolchain arm-none-eabi\*\bin",
    r"%SystemDrive%\Xilinx\Vivado\*\bin",
    r"%SystemDrive%\Xilinx\*\Vivado\bin",
    r"%SystemDrive%\AMDDesignTools\*\Vivado\bin",
    r"%SystemDrive%\Spice64\bin",
    r"%SystemDrive%\msys64\ucrt64\bin",
    r"%SystemDrive%\oss-cad-suite\bin",
    r"%SystemDrive%\oss-cad-suite\lib",
    r"%LOCALAPPDATA%\Programs\GNU Octave\*\mingw64\bin",
    r"%ProgramFiles%\GNU Octave\*\mingw64\bin",
];

/// Look again at the saved PATH and the usual folders. New folders go at the
/// end, so a tool that was found before is never replaced by another copy.
pub fn refresh() {
    if !cfg!(windows) {
        return;
    }
    let now = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&now).collect();
    let saved = [
        r"HKCU\Environment",
        r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
    ]
    .into_iter()
    .filter_map(saved_path)
    .flat_map(|v| {
        std::env::split_paths(&v)
            .map(|p| expand(&p.to_string_lossy()))
            .collect::<Vec<_>>()
    })
    .map(PathBuf::from);
    let usual = USUAL.iter().flat_map(|p| matching(&expand(p)));
    let before = dirs.len();
    for dir in saved.chain(usual) {
        if dir.is_dir() && !dirs.iter().any(|d| same(d, &dir)) {
            dirs.push(dir);
        }
    }
    if dirs.len() > before {
        if let Ok(path) = std::env::join_paths(dirs) {
            std::env::set_var("PATH", path);
        }
    }
}

/// The PATH stored in the registry, where installers write it.
fn saved_path(key: &str) -> Option<String> {
    let args = ["reg", "query", key, "/v", "Path"].map(String::from);
    let (ok, text) = super::process::run_capture(&args, std::time::Duration::from_secs(5)).ok()?;
    ok.then(|| parse_reg(&text)).flatten()
}

/// `    Path    REG_EXPAND_SZ    C:\a;C:\b`
fn parse_reg(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (name, rest) = l.trim().split_once("REG_")?;
        let (_kind, value) = rest.split_once(char::is_whitespace)?;
        name.trim()
            .eq_ignore_ascii_case("path")
            .then(|| value.trim().to_string())
    })
}

/// Fill in `%NAME%`; unknown names stay as they are.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%') {
            Some((name, tail)) if std::env::var(name).is_ok() => {
                out.push_str(&std::env::var(name).unwrap_or_default());
                rest = tail;
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// Folders matching a pattern with at most one `*` folder, newest version first.
fn matching(pattern: &str) -> Vec<PathBuf> {
    let Some((parent, tail)) = pattern.split_once('*') else {
        return vec![PathBuf::from(pattern)];
    };
    let tail = tail.trim_start_matches(['\\', '/']);
    let mut found: Vec<PathBuf> = std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join(tail))
        .filter(|p| p.is_dir())
        .collect();
    found.sort_by_key(|p| std::cmp::Reverse(numbers(p)));
    found
}

/// The numbers in a path, so that version 10 sorts after version 9.
fn numbers(p: &Path) -> Vec<u64> {
    p.to_string_lossy()
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    #[test]
    fn reads_the_registry_answer() {
        let text = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    C:\\a b;%X%\\c\r\n\r\n";
        assert_eq!(parse_reg(text).as_deref(), Some("C:\\a b;%X%\\c"));
        assert_eq!(parse_reg("ERROR: not found"), None);
    }

    #[test]
    fn fills_in_variables() {
        let path = std::env::var("PATH").unwrap();
        assert_eq!(expand("<%PATH%>"), format!("<{path}>"));
        assert_eq!(expand("%NO_SUCH_NAME%\\x 100%"), "%NO_SUCH_NAME%\\x 100%");
    }

    #[test]
    fn finds_versions_newest_first() {
        let dir = scratch_dir("tool-path");
        for v in ["9.0", "10.0", "notes"] {
            std::fs::create_dir_all(dir.join(v)).unwrap();
        }
        for v in ["9.0", "10.0"] {
            std::fs::create_dir_all(dir.join(v).join("bin")).unwrap();
        }
        let sep = std::path::MAIN_SEPARATOR;
        let found = matching(&format!("{}{sep}*{sep}bin", dir.display()));
        assert_eq!(found, [dir.join("10.0/bin"), dir.join("9.0/bin")]);
        assert!(matching(&format!("{}{sep}none{sep}*{sep}bin", dir.display())).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
