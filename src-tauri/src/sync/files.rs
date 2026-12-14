//! Listing, storing and removing vault files for the sync. Used by both ends.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use super::{hex, Listing, Manifest};
use crate::clock::now_iso;
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::locking;
use crate::snapshots::{self, Snapshots};
use crate::vault::{resolve_in_vault, NOTEBOOK_EXT};

/// Does this vault path take part in the sync? Hidden files (temporary ones,
/// a git repository) stay where they are, and so does our own scratch space.
pub fn syncable(rel: &str) -> bool {
    let mut parts = rel.split('/');
    let first = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    if first == ".tansu" {
        let private = matches!(
            rest.first().copied(),
            None | Some("sync" | "trash" | "lock-work")
        );
        if private || rel.ends_with(".open") {
            return false;
        }
    } else if hidden(first) {
        return false;
    }
    !rest.iter().any(|p| hidden(p))
}

fn hidden(name: &str) -> bool {
    name.is_empty() || name.starts_with('.') || name.eq_ignore_ascii_case("thumbs.db")
}

/// A path from the other side, as a place in this vault. It must be one we
/// would have listed ourselves, with a name Windows can store.
pub fn place(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let refuse = || AppError::Other(format!("{rel}: this name can't be used here"));
    let odd = rel.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        || rel.chars().any(char::is_control)
        || rel.split('/').any(|p| p.ends_with(['.', ' ']));
    if odd || !syncable(rel) {
        return Err(refuse());
    }
    let path = resolve_in_vault(root, rel)?;
    // A folder that is really a link would lead outside the vault.
    let mut at = root.to_path_buf();
    for c in Path::new(rel).components() {
        let Component::Normal(p) = c else {
            return Err(refuse());
        };
        at.push(p);
        if fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(refuse());
        }
    }
    Ok(path)
}

pub fn hash_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        match f.read(&mut buf)? {
            0 => return Ok(hex(&h.finalize())),
            n => h.update(&buf[..n]),
        }
    }
}

/// Hashes from last time, for files whose size and time haven't changed.
type Cache = HashMap<String, (u64, u64, String)>;

/// List the vault. `data_dir` keeps the hash cache.
pub fn list(root: &Path, data_dir: &Path) -> AppResult<Listing> {
    let cache_file = data_dir.join("sync").join(format!(
        "hashes-{}.json",
        crate::index::cards::fnv(&root.to_string_lossy().to_lowercase())
    ));
    let old: Cache = fs::read(&cache_file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut new = Cache::new();
    let mut files = Manifest::new();
    walk(root, "", &old, &mut new, &mut files)?;
    if new != old {
        write_atomic(&cache_file, &serde_json::to_vec(&new)?)?;
    }
    let protected = locking::protected(root);
    let locked = locking::locked(root);
    Ok(Listing {
        files,
        open: protected
            .iter()
            .filter(|n| !locked.contains(n))
            .cloned()
            .collect(),
        protected,
    })
}

fn walk(dir: &Path, rel: &str, old: &Cache, new: &mut Cache, out: &mut Manifest) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        // `file_type` doesn't follow links, so links are left alone.
        let t = e.file_type()?;
        if t.is_dir() && (path == ".tansu" || syncable(&path)) {
            walk(&e.path(), &path, old, new, out)?;
        } else if t.is_file() && syncable(&path) {
            let m = e.metadata()?;
            let time = m
                .modified()?
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            let hash = match old.get(&path) {
                Some((size, t, h)) if *size == m.len() && *t == time => h.clone(),
                _ => match hash_file(&e.path()) {
                    Ok(h) => h,
                    // Deleted or replaced while we were looking.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                },
            };
            new.insert(path.clone(), (m.len(), time, hash.clone()));
            out.insert(path, hash);
        }
    }
    Ok(())
}

/// Text notes get a snapshot before another version replaces them, so the
/// old one is still in the notebook's history.
fn keep_version(root: &Path, data_dir: &Path, rel: &str) {
    let bundle = rel.strip_suffix("/notebook.md");
    if bundle.is_none() && !rel.to_lowercase().ends_with(".md") {
        return;
    }
    let Ok(text) = fs::read_to_string(root.join(rel)) else {
        return;
    };
    let folder = bundle.map(|b| root.join(b));
    let key = snapshots::key_for(folder.as_deref(), bundle.unwrap_or(rel));
    let _ = Snapshots::new(data_dir, &key).maybe_take(&text, true);
}

/// The file must still be what the plan was made from.
fn check(path: &Path, rel: &str, expected: Option<&str>) -> AppResult<()> {
    let now = match path.is_file() {
        true => Some(hash_file(path)?),
        false if path.exists() => {
            return Err(AppError::Other(format!("{rel}: a folder is in the way")))
        }
        false => None,
    };
    if now.as_deref() == expected {
        Ok(())
    } else {
        Err(AppError::Conflict(format!("{rel} while syncing")))
    }
}

/// Notes must not appear next to their own locked copy, and the other way
/// round; unlocking would refuse both.
fn check_locks(root: &Path, rel: &str) -> AppResult<()> {
    let name = rel
        .strip_prefix(".tansu/locked/")
        .and_then(|n| n.strip_suffix(".tlock"));
    if let Some(name) = name {
        return match root.join(name).exists() {
            true => Err(AppError::Other(format!(
                "{name} is locked on one side only; unlock it or remove its password first"
            ))),
            false => Ok(()),
        };
    }
    let ws = rel.split('/').next().unwrap_or_default();
    if locking::protected(root).iter().any(|n| n == ws) {
        return Err(AppError::Other(format!(
            "{ws} has a password on one side only"
        )));
    }
    Ok(())
}

/// A received file waiting to be put in place.
pub fn staging(root: &Path) -> AppResult<PathBuf> {
    let dir = root.join(".tansu").join("sync");
    fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("{}.part", hex(&crate::crypto::random::<8>()?))))
}

/// Put a received file in place, all at once.
pub fn store(
    root: &Path,
    data_dir: &Path,
    rel: &str,
    staged: &Path,
    hash: &str,
    expected: Option<&str>,
) -> AppResult<()> {
    let path = place(root, rel)?;
    check_locks(root, rel)?;
    if hash_file(staged)? != hash {
        return Err(AppError::Other(format!("{rel} arrived incomplete")));
    }
    check(&path, rel, expected)?;
    if expected.is_some() {
        keep_version(root, data_dir, rel);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    File::options().append(true).open(staged)?.sync_all()?;
    fs::rename(staged, &path)?;
    Ok(())
}

/// Move a file that was deleted on the other side to `.tansu/trash/<day>/`.
pub fn discard(root: &Path, rel: &str, expected: &str) -> AppResult<()> {
    let path = place(root, rel)?;
    check(&path, rel, Some(expected))?;
    let dest = free_trash(root, rel)?;
    fs::rename(&path, dest)?;
    // Folders left empty go too, up to the workspace.
    let mut dir = path.parent();
    while let Some(d) = dir.filter(|d| d.parent().is_some_and(|p| p != root) && *d != root) {
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
    Ok(())
}

/// Keep a copy of a file that is about to lose against the other side's.
pub fn copy_to_trash(root: &Path, rel: &str) -> AppResult<()> {
    fs::copy(place(root, rel)?, free_trash(root, rel)?)?;
    Ok(())
}

fn free_trash(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let day = now_iso()[..10].to_string();
    let wanted = root.join(".tansu").join("trash").join(day).join(rel);
    let dir = wanted.parent().unwrap_or(root).to_path_buf();
    fs::create_dir_all(&dir)?;
    let name = wanted
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(crate::assets::unique_path(&dir, &name))
}

/// The bundle a file is in, or the file itself.
pub fn unit_of(rel: &str) -> &str {
    let mut end = 0;
    for part in rel.split('/') {
        end += part.len();
        if part.len() > NOTEBOOK_EXT.len() && part.ends_with(NOTEBOOK_EXT) {
            return &rel[..end];
        }
        end += 1;
    }
    rel
}

/// Put the phone's version of a notebook or file next to the original as
/// `<name> (phone <day>)`, as a notebook of its own. Returns the new path.
pub fn keep_both(root: &Path, unit: &str) -> AppResult<String> {
    let from = place(root, unit)?;
    let (dir, name) = unit.rsplit_once('/').unwrap_or(("", unit));
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    let day = now_iso()[..10].to_string();
    let mut n = 1;
    let (to, rel) = loop {
        let more = if n > 1 {
            format!(" {n}")
        } else {
            String::new()
        };
        let name = format!("{stem} (phone {day}{more}){ext}");
        let rel = if dir.is_empty() {
            name
        } else {
            format!("{dir}/{name}")
        };
        let to = root.join(&rel);
        if !to.exists() {
            break (to, rel);
        }
        n += 1;
    };
    if from.is_dir() {
        copy_dir(&from, &to)?;
        // Its own id: otherwise both would share flashcards and history.
        crate::notebook::meta::set_key(
            &to,
            "id",
            serde_json::Value::String(crate::notebook::meta::new_id()),
        )?;
    } else {
        fs::copy(&from, &to)?;
    }
    Ok(rel)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        let t = e.file_type()?;
        if t.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else if t.is_file() {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}
