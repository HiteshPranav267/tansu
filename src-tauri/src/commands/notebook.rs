//! Phase 0: read a notebook's raw text for the read-only preview.
//! Parsing into cells arrives in Phase 1.

use std::fs;

use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::vault::{resolve_in_vault, NOTEBOOK_EXT};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotebookSource {
    pub path: String,
    /// Raw `notebook.md` (or the `.md` file itself).
    pub source: String,
    /// Parsed `meta.json`, if the notebook has one.
    pub meta: Option<serde_json::Value>,
}

#[tauri::command]
pub fn read_notebook_source(state: State<'_, AppState>, path: String) -> AppResult<NotebookSource> {
    let root = state.vault_root()?;
    let full = resolve_in_vault(&root, &path)?;

    let (source, meta) = if full.is_dir() && path.ends_with(NOTEBOOK_EXT) {
        let source = fs::read_to_string(full.join("notebook.md"))?;
        let meta = fs::read_to_string(full.join("meta.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        (source, meta)
    } else if full.is_file() && path.to_lowercase().ends_with(".md") {
        (fs::read_to_string(&full)?, None)
    } else {
        return Err(AppError::Other(format!("not a notebook: {path}")));
    };

    Ok(NotebookSource { path, source, meta })
}
