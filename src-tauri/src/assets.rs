//! Copying pasted / dropped files into a notebook's `assets/` folder.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;

/// Make a file name safe for every OS: no path separators or reserved characters.
pub fn sanitize_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "file".into()
    } else {
        cleaned
    }
}

/// `name.png`, or `name-1.png`, `name-2.png`… if it already exists.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (1..)
        .map(|n| dir.join(format!("{stem}-{n}{ext}")))
        .find(|p| !p.exists())
        .expect("an unused name always exists")
}

/// Write bytes into `assets_dir` and return the path relative to the notebook.
pub fn save_bytes(assets_dir: &Path, name: &str, bytes: &[u8]) -> AppResult<String> {
    fs::create_dir_all(assets_dir)?;
    let target = unique_path(assets_dir, &sanitize_name(name));
    write_atomic(&target, bytes)?;
    Ok(rel_name(&target))
}

/// Copy an existing file (e.g. dropped from Explorer) into `assets_dir`.
pub fn copy_file(assets_dir: &Path, src: &Path) -> AppResult<String> {
    if !src.is_file() {
        return Err(AppError::Other(format!("not a file: {}", src.display())));
    }
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    fs::create_dir_all(assets_dir)?;
    let target = unique_path(assets_dir, &sanitize_name(&name));
    fs::copy(src, &target)?;
    Ok(rel_name(&target))
}

fn rel_name(target: &Path) -> String {
    format!(
        "assets/{}",
        target.file_name().unwrap_or_default().to_string_lossy()
    )
}

/// Decode `%XX` escapes (used for header values and protocol URLs).
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_name("..\\..\\evil.png"), "evil.png");
        assert_eq!(sanitize_name("a:b?.png"), "a-b-.png");
        assert_eq!(sanitize_name("..."), "file");
    }

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("MSc%2FDSP%2Fa%20b.png"), "MSc/DSP/a b.png");
        assert_eq!(percent_decode("%E7%AE%AA"), "箪");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn dedupes_names() {
        let dir = scratch_dir("assets");
        assert_eq!(
            save_bytes(&dir, "shot.png", b"1").unwrap(),
            "assets/shot.png"
        );
        assert_eq!(
            save_bytes(&dir, "shot.png", b"2").unwrap(),
            "assets/shot-1.png"
        );
        assert_eq!(fs::read(dir.join("shot-1.png")).unwrap(), b"2");
        fs::remove_dir_all(&dir).unwrap();
    }
}
