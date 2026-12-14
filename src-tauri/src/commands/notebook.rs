//! Opening, saving and restoring notebooks.

use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::host::State;
use serde::Serialize;

use crate::clock::{now_iso, Date};
use crate::error::{AppError, AppResult};
use crate::history;
use crate::notebook::{self, meta, Document, FrontInfo};
use crate::snapshots::{SnapshotInfo, Snapshots};
use crate::state::AppState;
use crate::vault::{paths::to_rel, resolve_in_vault, NOTEBOOK_EXT};

/// Where a notebook's pieces live on disk.
pub struct Located {
    /// `notebook.md` or the `.md` file itself.
    pub content: PathBuf,
    /// The `.tansu` folder, for bundles.
    pub bundle: Option<PathBuf>,
    /// Folder that holds `assets/`.
    pub base: PathBuf,
}

pub fn locate(root: &Path, rel: &str) -> AppResult<Located> {
    let full = resolve_in_vault(root, rel)?;
    if rel.ends_with(NOTEBOOK_EXT) && full.is_dir() {
        Ok(Located {
            content: full.join("notebook.md"),
            bundle: Some(full.clone()),
            base: full,
        })
    } else if rel.to_lowercase().ends_with(".md") && full.is_file() {
        Ok(Located {
            base: full.parent().map(Path::to_path_buf).unwrap_or_default(),
            content: full,
            bundle: None,
        })
    } else {
        Err(AppError::Other(format!("not a notebook: {rel}")))
    }
}

fn hash_text(text: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn parse(loc: &Located, text: &str) -> Document {
    if loc.bundle.is_some() {
        notebook::parse_notebook(text)
    } else {
        notebook::parse_markdown_file(text)
    }
}

pub(crate) fn snapshots_for(state: &AppState, loc: &Located, rel: &str) -> Snapshots {
    let key = crate::snapshots::key_for(loc.bundle.as_deref(), rel);
    Snapshots::new(&state.data_dir(), &key)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedNotebook {
    pub path: String,
    pub format: &'static str,
    pub doc: Document,
    pub front: FrontInfo,
    pub meta: Option<serde_json::Value>,
    /// Hash of the file as read; sent back on save to detect outside edits.
    pub hash: String,
}

/// For "not opened in two weeks" on the review bench. Never worth failing over.
fn note_opened(state: &AppState, path: &str, meta: Option<&serde_json::Value>) {
    let id = meta.and_then(|m| m.get("id")).and_then(|v| v.as_str());
    let reviews = state.reviews.lock().unwrap_or_else(|e| e.into_inner());
    if let (Some(r), Some(today)) = (reviews.as_ref(), Date::parse(&now_iso())) {
        let _ = r.opened(&super::review::note_key(id, path), today);
    }
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn open_notebook(state: State<'_, AppState>, path: String) -> AppResult<OpenedNotebook> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    let text = fs::read_to_string(&loc.content).or_else(|e| {
        // A bundle without notebook.md yet is just an empty notebook.
        if loc.bundle.is_some() && e.kind() == std::io::ErrorKind::NotFound {
            Ok(String::new())
        } else {
            Err(e)
        }
    })?;
    let doc = parse(&loc, &text);
    let meta = loc.bundle.as_deref().and_then(meta::load);
    note_opened(&state, &path, meta.as_ref());
    Ok(OpenedNotebook {
        front: FrontInfo::from_raw(doc.front_matter.as_deref()),
        meta,
        format: if loc.bundle.is_some() {
            "tansu"
        } else {
            "markdown"
        },
        hash: hash_text(&text),
        doc,
        path,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub hash: String,
    pub meta: Option<serde_json::Value>,
    pub front: FrontInfo,
    /// False when the text was already identical, so nothing was written.
    pub written: bool,
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn save_notebook(
    state: State<'_, AppState>,
    path: String,
    doc: Document,
    expected_hash: String,
    bump_revision: bool,
    force_snapshot: bool,
) -> AppResult<Saved> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    let current = fs::read_to_string(&loc.content).unwrap_or_default();
    if hash_text(&current) != expected_hash {
        return Err(AppError::Conflict(path));
    }

    let text = notebook::serialize(&doc);
    let front = FrontInfo::from_raw(doc.front_matter.as_deref());
    if text == current {
        return Ok(Saved {
            hash: expected_hash,
            meta: loc.bundle.as_deref().and_then(meta::load),
            front,
            written: false,
        });
    }

    if !current.is_empty() {
        snapshots_for(&state, &loc, &path).maybe_take(&current, force_snapshot)?;
    }
    crate::fsutil::write_atomic(&loc.content, text.as_bytes())?;
    let meta = match &loc.bundle {
        Some(b) => Some(meta::touch(b, front.title.as_deref(), bump_revision)?),
        None => None,
    };
    Ok(Saved {
        hash: hash_text(&text),
        meta,
        front,
        written: true,
    })
}

/// Earlier text of a notebook: autosave snapshots and, when the vault keeps a
/// history, its commits.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    pub snapshots: Vec<SnapshotInfo>,
    pub commits: Vec<history::Version>,
}

#[cfg_attr(feature = "desktop", tauri::command(async))]
pub fn list_versions(state: State<'_, AppState>, path: String) -> AppResult<Versions> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    Ok(Versions {
        snapshots: snapshots_for(&state, &loc, &path).list(),
        commits: history::versions(&root, &to_rel(&root, &loc.content))?,
    })
}

/// One earlier version. `at` is the file's path in a commit, and missing for
/// a snapshot. The id `now` gives the file as it is.
#[cfg_attr(feature = "desktop", tauri::command(async))]
pub fn read_version(
    state: State<'_, AppState>,
    path: String,
    id: String,
    at: Option<String>,
) -> AppResult<String> {
    let root = state.vault_root()?;
    if id == "now" {
        return Ok(fs::read_to_string(locate(&root, &path)?.content)?);
    }
    match at {
        Some(file) => history::read(&root, &id, &file),
        None => snapshots_for(&state, &locate(&root, &path)?, &path).read(&id),
    }
}

/// Put an earlier version back. The current text is snapshotted first, so this
/// can be undone.
#[cfg_attr(feature = "desktop", tauri::command(async))]
pub fn restore_version(
    state: State<'_, AppState>,
    path: String,
    id: String,
    at: Option<String>,
) -> AppResult<OpenedNotebook> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    let snaps = snapshots_for(&state, &loc, &path);
    let old = match at {
        Some(file) => history::read(&root, &id, &file)?,
        None => snaps.read(&id)?,
    };
    let current = fs::read_to_string(&loc.content).unwrap_or_default();
    snaps.maybe_take(&current, true)?;
    crate::fsutil::write_atomic(&loc.content, old.as_bytes())?;
    if let Some(b) = &loc.bundle {
        meta::touch(b, None, true)?;
    }
    open_notebook(state, path)
}
