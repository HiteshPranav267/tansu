//! Creating, renaming, moving and deleting notebooks and folders inside the
//! vault. Deleting only moves them to the vault's trash.

use std::fs;
use std::path::Path;

use crate::host::State;

use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::locking;
use crate::notebook::meta;
use crate::state::AppState;
use crate::trash::{self, TrashItem};
use crate::vault::paths::to_rel;
use crate::vault::{resolve_in_vault, NOTEBOOK_EXT};

/// A name that is safe as a file name on Windows, macOS and Linux.
pub fn check_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    let bad = |why: &str| Err(AppError::Other(format!("\"{n}\": {why}")));
    if n.is_empty() {
        return bad("name is empty");
    }
    if n.len() > 120 {
        return bad("name is too long");
    }
    if n.starts_with('.') || n.ends_with('.') {
        return bad("name can't start or end with a dot");
    }
    if let Some(c) = n
        .chars()
        .find(|c| r#"/\:*?"<>|"#.contains(*c) || c.is_control())
    {
        return bad(&format!("name can't contain {c:?}"));
    }
    const RESERVED: &[&str] = &[
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "lpt1", "lpt2", "lpt3",
    ];
    if RESERVED.contains(&n.to_lowercase().as_str()) {
        return bad("that name is reserved by Windows");
    }
    Ok(n.to_string())
}

pub fn ensure_free(path: &Path) -> AppResult<()> {
    if path.exists() {
        return Err(AppError::Other(format!(
            "something called \"{}\" is already there",
            path.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    Ok(())
}

/// New empty notebook `<folder>/<name>.tansu`. Returns its vault path.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn create_notebook(
    state: State<'_, AppState>,
    folder: String,
    name: String,
) -> AppResult<String> {
    let root = state.vault_root()?;
    let name = check_name(&name)?;
    let dir = resolve_in_vault(&root, &folder)?;
    if folder.is_empty() || !dir.is_dir() {
        return Err(AppError::Other("pick a workspace or folder first".into()));
    }
    let bundle = dir.join(format!("{name}{NOTEBOOK_EXT}"));
    ensure_free(&bundle)?;
    fs::create_dir_all(&bundle)?;
    let workspace = folder.split('/').next().unwrap_or_default();
    let text =
        format!("---\ntitle: \"{name}\"\ntags: []\nworkspace: {workspace}\n---\n\n# {name}\n\n");
    write_atomic(&bundle.join("notebook.md"), text.as_bytes())?;
    meta::touch(&bundle, Some(&name), false)?;
    Ok(to_rel(&root, &bundle))
}

/// New folder (or workspace, when `parent` is empty).
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn create_folder(
    state: State<'_, AppState>,
    parent: String,
    name: String,
) -> AppResult<String> {
    let root = state.vault_root()?;
    let name = check_name(&name)?;
    let dir = resolve_in_vault(&root, &parent)?.join(&name);
    locking::check_free(&root, &to_rel(&root, &dir))?;
    ensure_free(&dir)?;
    fs::create_dir_all(&dir)?;
    Ok(to_rel(&root, &dir))
}

/// Rename a notebook or folder in place. Keeps the `.tansu` / `.md` ending.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn rename_item(
    state: State<'_, AppState>,
    path: String,
    new_name: String,
) -> AppResult<String> {
    let root = state.vault_root()?;
    // A kernel's working folder is inside the notebook; Windows won't rename it.
    state.engines.shutdown_under(&path);
    let name = check_name(&new_name)?;
    let from = resolve_in_vault(&root, &path)?;
    if path.is_empty() || !from.exists() {
        return Err(AppError::Other(format!("not found: {path}")));
    }
    let ext = if path.ends_with(NOTEBOOK_EXT) {
        NOTEBOOK_EXT
    } else if path.to_lowercase().ends_with(".md") {
        ".md"
    } else {
        ""
    };
    let parent = from.parent().unwrap_or(&root).to_path_buf();
    let to = parent.join(format!("{name}{ext}"));
    locking::check_movable(&root, &path)?;
    locking::check_free(&root, &to_rel(&root, &to))?;
    rename_path(&from, &to)?;
    Ok(to_rel(&root, &to))
}

/// Move a notebook or folder into another folder.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn move_item(
    state: State<'_, AppState>,
    path: String,
    dest_folder: String,
) -> AppResult<String> {
    let root = state.vault_root()?;
    state.engines.shutdown_under(&path);
    let from = resolve_in_vault(&root, &path)?;
    let dest = resolve_in_vault(&root, &dest_folder)?;
    if path.is_empty() || !from.exists() {
        return Err(AppError::Other(format!("not found: {path}")));
    }
    if !dest.is_dir() || dest_folder.ends_with(NOTEBOOK_EXT) {
        return Err(AppError::Other(format!("not a folder: {dest_folder}")));
    }
    locking::check_movable(&root, &path)?;
    if dest.starts_with(&from) {
        return Err(AppError::Other("can't move a folder into itself".into()));
    }
    let to = dest.join(from.file_name().unwrap_or_default());
    if to == from {
        return Ok(path);
    }
    rename_path(&from, &to)?;
    Ok(to_rel(&root, &to))
}

/// Rename, allowing a change of letter case only (Windows sees those as the same name).
fn rename_path(from: &Path, to: &Path) -> AppResult<()> {
    let case_only = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
    if case_only {
        if from == to {
            return Ok(());
        }
        let tmp = to.with_file_name(format!(".rename-{}", std::process::id()));
        fs::rename(from, &tmp)?;
        fs::rename(&tmp, to)?;
        return Ok(());
    }
    ensure_free(to)?;
    fs::rename(from, to)?;
    Ok(())
}

/// Every folder in the vault (workspaces included), for the "Move to…" picker.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_folders(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    let root = state.vault_root()?;
    let mut out = Vec::new();
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type()?.is_dir() && !name.starts_with('.') && !name.ends_with(NOTEBOOK_EXT) {
                out.push(to_rel(root, &e.path()));
                walk(root, &e.path(), out)?;
            }
        }
        Ok(())
    }
    walk(&root, &root, &mut out)?;
    out.sort_by_key(|s| s.to_lowercase());
    Ok(out)
}

/// Move a notebook or folder to the vault's trash.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn trash_item(state: State<'_, AppState>, path: String) -> AppResult<TrashItem> {
    let root = state.vault_root()?;
    state.engines.shutdown_under(&path);
    trash::discard(&root, &path)
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn list_trash(state: State<'_, AppState>) -> AppResult<Vec<TrashItem>> {
    Ok(trash::list(&state.vault_root()?))
}

/// Put something from the trash back. Returns its vault path.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn restore_item(state: State<'_, AppState>, id: String) -> AppResult<String> {
    trash::restore(&state.vault_root()?, &id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_names() {
        assert_eq!(check_name("  Week 04 Report ").unwrap(), "Week 04 Report");
        assert!(check_name("").is_err());
        assert!(check_name("a/b").is_err());
        assert!(check_name("what?").is_err());
        assert!(check_name(".hidden").is_err());
        assert!(check_name("CON").is_err());
        assert!(check_name("C++ notes #2").is_ok());
    }
}
