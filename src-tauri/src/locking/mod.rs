//! Locking a workspace with a password (SPEC "Workspace encryption").
//!
//! A locked workspace is one encrypted file, `.tansu/locked/<name>.tlock`,
//! and its folder is gone. Unlocking puts the folder back, so while it is
//! unlocked the notes are ordinary files that every other part of the app can
//! use. The encrypted file stays and is replaced the next time it is locked.
//!
//! The folder is only deleted after the encrypted file has been written and
//! read back, and every step before that can be undone by a rename.

mod archive;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

pub use archive::Unlocked;
use archive::{read_archive, write_archive, Entry, Kind};

use crate::clock::unix_secs;
use crate::crypto::Cost;
use crate::error::{AppError, AppResult};
use crate::snapshots;
use crate::vault::{paths::to_rel, resolve_in_vault, NOTEBOOK_EXT};

const EXT: &str = ".tlock";

/// Keys of the workspaces unlocked since the app started, so locking them
/// again doesn't ask for the password. Only ever in memory.
pub type Keys = HashMap<(PathBuf, String), Unlocked>;

pub fn locked_dir(root: &Path) -> PathBuf {
    root.join(".tansu").join("locked")
}
fn work_dir(root: &Path) -> PathBuf {
    root.join(".tansu").join("lock-work")
}
fn archive_path(root: &Path, name: &str) -> PathBuf {
    locked_dir(root).join(format!("{name}{EXT}"))
}

/// Present while a workspace is unlocked. Without it, a folder with the same
/// name is something else (made by hand, or by another program) and must
/// never replace the encrypted notes.
fn marker(root: &Path, name: &str) -> PathBuf {
    locked_dir(root).join(format!("{name}.open"))
}

/// Workspaces that have a password, locked or not.
pub fn protected(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(locked_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let ws = name.strip_suffix(EXT)?;
            (!ws.starts_with('.')).then(|| ws.to_string())
        })
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}

/// Of those, the ones that are locked right now.
pub fn locked(root: &Path) -> Vec<String> {
    let mut v = protected(root);
    v.retain(|n| !root.join(n).exists() || !marker(root, n).is_file());
    v
}

/// Refuse to create or rename something that would collide with a locked
/// workspace. `rel` is a vault path.
pub fn check_free(root: &Path, rel: &str) -> AppResult<()> {
    let ws = rel.split('/').next().unwrap_or_default().to_lowercase();
    match locked(root).iter().find(|n| n.to_lowercase() == ws) {
        Some(n) => Err(AppError::Other(format!("{n} is locked; unlock it first"))),
        None => Ok(()),
    }
}

/// A workspace with a password keeps its name: the encrypted file has it too.
pub fn check_movable(root: &Path, rel: &str) -> AppResult<()> {
    if protected(root).iter().any(|n| n == rel) {
        return Err(AppError::Other(format!(
            "{rel} has a password; remove the password before renaming it"
        )));
    }
    Ok(())
}

/// A workspace is a plain folder name directly in the vault.
fn check_workspace(name: &str) -> AppResult<()> {
    let plain = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':']);
    if plain {
        Ok(())
    } else {
        Err(AppError::Other(format!("not a workspace: {name}")))
    }
}

/// Finish or undo a lock that a crash interrupted. Runs when a vault opens.
pub fn recover(root: &Path) {
    let work = work_dir(root);
    let closing = fs::read_dir(work.join("closing"));
    for e in closing.into_iter().flatten().flatten() {
        // The folder is whole (deleting only starts after it is moved to
        // `trash`), so it simply goes back.
        let home = root.join(e.file_name());
        if !home.exists() {
            let _ = fs::rename(e.path(), home);
        }
    }
    let _ = fs::remove_dir_all(work.join("trash"));
    let _ = fs::remove_dir_all(work.join("opening"));
}

/// Encrypt the workspace `name` and remove its folder.
pub fn lock(
    root: &Path,
    data_dir: &Path,
    keys: &mut Keys,
    name: &str,
    password: Option<&str>,
    cost: Cost,
) -> AppResult<()> {
    check_workspace(name)?;
    let home = root.join(name);
    if !home.is_dir() {
        return Err(AppError::Other(format!("{name} is already locked")));
    }
    let archive = archive_path(root, name);
    let open = marker(root, name);
    if archive.is_file() && !open.is_file() {
        return Err(AppError::Other(format!(
            "there is already a locked workspace called {name}; rename this folder first"
        )));
    }
    let id = (root.to_path_buf(), name.to_string());
    let key = match (keys.get(&id), password) {
        (Some(k), _) if archive.is_file() => k.clone(),
        (_, Some(p)) if archive.is_file() => Unlocked::for_archive(p, &archive)?,
        (_, Some(p)) if p.chars().count() >= 8 => Unlocked::new(p, cost)?,
        (_, Some(_)) => {
            return Err(AppError::Other(
                "use at least 8 characters for the password".into(),
            ))
        }
        _ => return Err(AppError::Other("a password is needed".into())),
    };

    // Step 1: move the folder aside. If a file in it is open in another
    // program, this fails and nothing has happened.
    let closing = work_dir(root).join("closing").join(name);
    fs::create_dir_all(locked_dir(root))?;
    fs::create_dir_all(work_dir(root).join("closing"))?;
    fs::rename(&home, &closing).map_err(|e| {
        AppError::Other(format!(
            "{name} can't be locked while a file in it is open in another program ({e})"
        ))
    })?;

    // Step 2: write the new archive next to the old one and read it back.
    let tmp = locked_dir(root).join(format!(".{name}.tmp-{}", std::process::id()));
    let snaps = snapshot_dirs(&closing, data_dir, name);
    let sealed = seal(&closing, &snaps, &tmp, &key)
        // From here a crash leaves folder + marker, which means "unlocked".
        .and_then(|()| fs::write(&open, "").map_err(AppError::from))
        .and_then(|()| fs::rename(&tmp, &archive).map_err(AppError::from));
    if let Err(e) = sealed {
        let _ = fs::remove_file(&tmp);
        fs::rename(&closing, &home)?;
        return Err(e);
    }

    // Step 3: only now delete the plain files.
    let trash = work_dir(root).join("trash");
    fs::create_dir_all(&trash)?;
    let doomed = trash.join(format!("{name}-{}", unix_secs()));
    fs::rename(&closing, &doomed)?;
    fs::remove_file(&open)?;
    fs::remove_dir_all(&doomed)?;
    for (_, dir) in snaps {
        let _ = fs::remove_dir_all(dir);
    }
    // Notes of it that a phone sync had put in the trash are plain text too.
    for day in fs::read_dir(root.join(".tansu").join("trash"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let _ = fs::remove_dir_all(day.path().join(name));
    }
    keys.remove(&id);
    Ok(())
}

fn seal(dir: &Path, snaps: &[(String, PathBuf)], dest: &Path, key: &Unlocked) -> AppResult<()> {
    let files = collect(dir, snaps)?;
    let entries: Vec<Entry> = files
        .iter()
        .map(|(kind, name, source)| Entry {
            kind: *kind,
            name,
            source,
        })
        .collect();
    Ok(write_archive(dest, key, &entries)?)
}

/// Put the folder of a locked workspace back.
pub fn unlock(
    root: &Path,
    data_dir: &Path,
    keys: &mut Keys,
    name: &str,
    password: &str,
) -> AppResult<()> {
    check_workspace(name)?;
    let home = root.join(name);
    if home.exists() {
        let why = if marker(root, name).is_file() {
            "is already unlocked"
        } else {
            "can't be unlocked: another folder with that name is in the way"
        };
        return Err(AppError::Other(format!("{name} {why}")));
    }
    let archive = archive_path(root, name);
    let key = Unlocked::for_archive(password, &archive)?;

    let opening = work_dir(root).join("opening").join(name);
    let _ = fs::remove_dir_all(&opening);
    fs::create_dir_all(&opening)?;
    let snap_root = data_dir.join("snapshots");
    let result = read_archive(&archive, &key, |kind, name, mtime, data| {
        let base = if kind == Kind::Snapshot {
            &snap_root
        } else {
            &opening
        };
        let dest = resolve_in_vault(base, name).map_err(|e| io::Error::other(e.to_string()))?;
        if kind == Kind::Dir {
            fs::create_dir_all(dest)?;
            return Ok(true);
        }
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p)?;
        }
        let mut f = File::create(&dest)?;
        io::copy(data, &mut f)?;
        f.set_modified(mtime)?;
        f.sync_all()?;
        Ok(true)
    })
    .and_then(|()| fs::write(marker(root, name), ""))
    .and_then(|()| fs::rename(&opening, &home));
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&opening);
        return Err(e.into());
    }
    keys.insert((root.to_path_buf(), name.to_string()), key);
    Ok(())
}

/// Stop protecting an unlocked workspace: its encrypted copy is removed.
pub fn unprotect(root: &Path, keys: &mut Keys, name: &str, password: &str) -> AppResult<()> {
    check_workspace(name)?;
    if locked(root).iter().any(|n| n == name) {
        return Err(AppError::Other(format!("unlock {name} first")));
    }
    let archive = archive_path(root, name);
    Unlocked::for_archive(password, &archive)?;
    fs::remove_file(&archive)?;
    let _ = fs::remove_file(marker(root, name));
    keys.remove(&(root.to_path_buf(), name.to_string()));
    Ok(())
}

/// Autosave snapshots hold old text of the notebooks, so they are locked too.
/// Returns (folder name, path) for each notebook that has some.
fn snapshot_dirs(dir: &Path, data_dir: &Path, workspace: &str) -> Vec<(String, PathBuf)> {
    fn walk(base: &Path, dir: &Path, ws: &str, data: &Path, out: &mut Vec<(String, PathBuf)>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let rel = format!("{ws}/{}", to_rel(base, &p));
            let bundle = p.is_dir() && name.ends_with(NOTEBOOK_EXT);
            if bundle || name.to_lowercase().ends_with(".md") {
                let key = snapshots::key_for(bundle.then_some(p.as_path()), &rel);
                let d = snapshots::folder(data, &key);
                if let (true, Some(n)) = (d.is_dir(), d.file_name()) {
                    out.push((n.to_string_lossy().into_owned(), d));
                }
            } else if p.is_dir() {
                walk(base, &p, ws, data, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, workspace, data_dir, &mut out);
    out
}

type Listed = Vec<(Kind, String, PathBuf)>;

/// Everything that goes into the archive, folders before their contents.
fn collect(dir: &Path, snaps: &[(String, PathBuf)]) -> AppResult<Listed> {
    fn walk(base: &Path, dir: &Path, out: &mut Listed) -> AppResult<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let (path, t) = (e.path(), e.file_type()?);
            let name = path
                .strip_prefix(base)
                .ok()
                .and_then(Path::to_str)
                .map(|n| n.replace('\\', "/"))
                .ok_or_else(|| AppError::Other(format!("bad file name: {}", path.display())))?;
            if t.is_dir() {
                out.push((Kind::Dir, name, path.clone()));
                walk(base, &path, out)?;
            } else if t.is_file() {
                out.push((Kind::File, name, path));
            } else {
                return Err(AppError::Other(format!(
                    "{name} is a link to somewhere else; links can't be locked"
                )));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    for (key, d) in snaps {
        for e in fs::read_dir(d)?.flatten().filter(|e| e.path().is_file()) {
            let name = format!("{key}/{}", e.file_name().to_string_lossy());
            out.push((Kind::Snapshot, name, e.path()));
        }
    }
    Ok(out)
}
