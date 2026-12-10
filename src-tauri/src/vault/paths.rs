//! Turning vault-relative paths from the frontend into real paths, safely.

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Join a vault-relative path (always written with `/`) onto the vault root.
///
/// Rejects absolute paths, drive letters and `..` so the frontend can never
/// reach a file outside the vault, even by accident.
pub fn resolve_in_vault(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let rel_path = Path::new(rel);
    let mut out = root.to_path_buf();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return Err(AppError::OutsideVault(rel.to_string())),
        }
    }
    Ok(out)
}

/// The reverse: a path inside the vault as a `/`-separated relative string.
pub fn to_rel(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_relative_paths() {
        let root = Path::new("vault");
        let p = resolve_in_vault(root, "MSc/DSP/Lecture 05.tansu").unwrap();
        assert_eq!(p, Path::new("vault/MSc/DSP/Lecture 05.tansu"));
        assert_eq!(to_rel(root, &p), "MSc/DSP/Lecture 05.tansu");
    }

    #[test]
    fn rejects_escapes() {
        let root = Path::new("vault");
        assert!(resolve_in_vault(root, "../secret").is_err());
        assert!(resolve_in_vault(root, "MSc/../../x").is_err());
        assert!(resolve_in_vault(root, "/etc/passwd").is_err());
        assert!(resolve_in_vault(root, "C:\\Windows").is_err());
    }
}
