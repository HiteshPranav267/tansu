//! Deleting notebooks and folders, and getting them back.
//!
//! Nothing is really deleted: each delete moves one notebook or folder to
//! `.tansu/trash/<when>/`, where it keeps its path, with a note (`.item`) of
//! what it was. The phone sync puts single files in the same place, without one.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clock::now_iso;
use crate::error::{AppError, AppResult};
use crate::locking;
use crate::vault::paths::to_rel;
use crate::vault::{resolve_in_vault, NOTEBOOK_EXT};

const NOTE: &str = ".item";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashItem {
    /// The folder in the trash that holds it.
    pub id: String,
    /// Where it was in the vault.
    pub path: String,
    /// `2026-12-14T10:30:00Z`
    pub at: String,
}

fn trash_dir(root: &Path) -> PathBuf {
    root.join(".tansu").join("trash")
}

/// Move a notebook or folder to the trash.
pub fn discard(root: &Path, rel: &str) -> AppResult<TrashItem> {
    let from = resolve_in_vault(root, rel)?;
    let rel = to_rel(root, &from);
    if rel.is_empty() || rel.starts_with('.') {
        return Err(AppError::Other(format!("can't delete {rel:?}")));
    }
    if !from.exists() {
        return Err(AppError::Other(format!("not found: {rel}")));
    }
    if locking::protected(root).contains(&rel) {
        return Err(AppError::Other(format!(
            "{rel} has a password; remove the password before deleting it"
        )));
    }
    let at = now_iso();
    // `:` can't be in a Windows file name.
    let home = crate::assets::unique_path(&trash_dir(root), &at.replace(':', ""));
    let to = home.join(&rel);
    fs::create_dir_all(to.parent().unwrap_or(&home))?;
    fs::write(home.join(NOTE), &rel)?;
    if let Err(e) = fs::rename(&from, &to) {
        // It is still where it was; leave no empty entry behind.
        let _ = fs::remove_dir_all(&home);
        return Err(AppError::Other(format!("could not delete {rel}: {e}")));
    }
    Ok(TrashItem {
        id: name_of(&home),
        path: rel,
        at,
    })
}

/// What can be put back, newest first.
pub fn list(root: &Path) -> Vec<TrashItem> {
    let mut all: Vec<TrashItem> = fs::read_dir(trash_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let path = noted(&e.path())?;
            resolve_in_vault(&e.path(), &path).ok()?.exists().then(|| {
                let at = readable(&id);
                TrashItem { id, path, at }
            })
        })
        .collect();
    all.sort_by(|a, b| b.id.cmp(&a.id));
    all
}

/// Put something back where it was. If that place is taken, it comes back
/// under a new name. Returns its path.
pub fn restore(root: &Path, id: &str) -> AppResult<String> {
    let gone = || AppError::Other("that is no longer in the trash".into());
    if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\', ':']) {
        return Err(gone());
    }
    let home = trash_dir(root).join(id);
    let rel = noted(&home).ok_or_else(gone)?;
    let from = resolve_in_vault(&home, &rel)?;
    if !from.exists() {
        return Err(gone());
    }
    locking::check_free(root, &rel)?;
    let to = free_place(&resolve_in_vault(root, &rel)?);
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(&from, &to)?;
    // Only empty folders are left in it.
    fs::remove_file(home.join(NOTE))?;
    let mut dir = from.parent();
    while let Some(d) = dir.filter(|d| d.starts_with(&home)) {
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
    Ok(to_rel(root, &to))
}

/// Remove what was deleted from a workspace that is being locked: its notes
/// must not stay readable in the trash.
pub fn forget_workspace(root: &Path, name: &str) {
    for e in fs::read_dir(trash_dir(root))
        .into_iter()
        .flatten()
        .flatten()
    {
        let ours = noted(&e.path()).is_some_and(|p| p.split('/').next() == Some(name));
        let _ = if ours {
            fs::remove_dir_all(e.path())
        } else {
            fs::remove_dir_all(e.path().join(name))
        };
    }
}

fn noted(home: &Path) -> Option<String> {
    let rel = fs::read_to_string(home.join(NOTE)).ok()?;
    (!rel.is_empty()).then_some(rel)
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `2026-12-14T103000Z` → `2026-12-14T10:30:00Z`
fn readable(id: &str) -> String {
    match (id.get(..13), id.get(13..15), id.get(15..17)) {
        (Some(hour), Some(min), Some(sec)) => format!("{hour}:{min}:{sec}Z"),
        _ => id.to_string(),
    }
}

/// `Note.tansu`, or `Note (restored).tansu` if there is a new one by now.
fn free_place(to: &Path) -> PathBuf {
    let name = name_of(to);
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && (name.ends_with(NOTEBOOK_EXT) || to.extension().is_some()) => {
            name.split_at(i)
        }
        _ => (name.as_str(), ""),
    };
    std::iter::once(name.clone())
        .chain(std::iter::once(format!("{stem} (restored){ext}")))
        .chain((2..).map(|n| format!("{stem} (restored {n}){ext}")))
        .map(|n| to.with_file_name(n))
        .find(|p| !p.exists())
        .expect("an unused name always exists")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    fn vault() -> PathBuf {
        let v = scratch_dir("trash");
        for n in ["MSc/DSP/Lab 1.tansu", "MSc/DSP/Lab 2.tansu"] {
            fs::create_dir_all(v.join(n)).unwrap();
            fs::write(v.join(n).join("notebook.md"), n).unwrap();
        }
        v
    }

    #[test]
    fn deletes_and_puts_back() {
        let v = vault();
        let one = discard(&v, "MSc/DSP/Lab 1.tansu").unwrap();
        assert!(!v.join("MSc/DSP/Lab 1.tansu").exists());
        assert_eq!(list(&v)[0].path, "MSc/DSP/Lab 1.tansu");
        assert_eq!(list(&v)[0].at, one.at);

        // Then the whole folder, and both come back even so.
        let folder = discard(&v, "MSc/DSP").unwrap();
        assert_eq!(list(&v).len(), 2);
        assert_eq!(restore(&v, &one.id).unwrap(), "MSc/DSP/Lab 1.tansu");
        assert_eq!(restore(&v, &folder.id).unwrap(), "MSc/DSP (restored)");
        let back = v.join("MSc/DSP (restored)/Lab 2.tansu/notebook.md");
        assert_eq!(fs::read_to_string(back).unwrap(), "MSc/DSP/Lab 2.tansu");
        assert!(list(&v).is_empty());
        assert_eq!(fs::read_dir(trash_dir(&v)).unwrap().count(), 0);
        fs::remove_dir_all(&v).unwrap();
    }

    #[test]
    fn never_replaces_a_newer_note() {
        let v = vault();
        let t = discard(&v, "MSc/DSP/Lab 1.tansu").unwrap();
        fs::create_dir_all(v.join("MSc/DSP/Lab 1.tansu")).unwrap();
        assert_eq!(
            restore(&v, &t.id).unwrap(),
            "MSc/DSP/Lab 1 (restored).tansu"
        );
        fs::remove_dir_all(&v).unwrap();
    }

    #[test]
    fn refuses_what_is_not_a_note() {
        let v = vault();
        fs::create_dir_all(v.join(".tansu/engines")).unwrap();
        for bad in ["", ".", ".tansu", ".tansu/engines", "../x", "MSc/none"] {
            assert!(discard(&v, bad).is_err(), "{bad}");
        }
        for bad in ["", "..", "../..", "none"] {
            assert!(restore(&v, bad).is_err(), "{bad}");
        }
        fs::remove_dir_all(&v).unwrap();
    }

    #[test]
    fn a_locked_workspace_leaves_nothing() {
        let v = vault();
        discard(&v, "MSc/DSP/Lab 1.tansu").unwrap();
        fs::create_dir_all(v.join("Other/A.tansu")).unwrap();
        discard(&v, "Other/A.tansu").unwrap();
        // As the phone sync leaves it: files of several workspaces, no note.
        fs::create_dir_all(v.join(".tansu/trash/2026-12-01/MSc/B.tansu")).unwrap();
        fs::create_dir_all(v.join(".tansu/trash/2026-12-01/Other/C.tansu")).unwrap();
        forget_workspace(&v, "MSc");
        let left: Vec<String> = list(&v).into_iter().map(|t| t.path).collect();
        assert_eq!(left, ["Other/A.tansu"]);
        assert!(!v.join(".tansu/trash/2026-12-01/MSc").exists());
        assert!(v.join(".tansu/trash/2026-12-01/Other/C.tansu").exists());
        fs::remove_dir_all(&v).unwrap();
    }
}
