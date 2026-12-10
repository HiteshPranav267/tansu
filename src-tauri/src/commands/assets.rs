//! Adding files to a notebook's `assets/` folder.

use std::path::PathBuf;

use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use super::notebook::locate;
use crate::assets::{self, percent_decode};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Save pasted bytes (e.g. a screenshot). The bytes arrive as the raw request
/// body; the notebook path and file name come in `x-notebook` / `x-filename`
/// headers, URI-encoded.
#[tauri::command]
pub fn save_asset_bytes(state: State<'_, AppState>, request: Request<'_>) -> AppResult<String> {
    let header = |name: &str| -> AppResult<String> {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(percent_decode)
            .ok_or_else(|| AppError::Other(format!("missing header {name}")))
    };
    let notebook = header("x-notebook")?;
    let filename = header("x-filename")?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Other("expected raw bytes".into()));
    };
    let root = state.vault_root()?;
    let loc = locate(&root, &notebook)?;
    assets::save_bytes(&loc.base.join("assets"), &filename, bytes)
}

/// Copy files dropped onto the window into the notebook's `assets/`.
#[tauri::command]
pub fn import_asset_files(
    state: State<'_, AppState>,
    notebook: String,
    files: Vec<PathBuf>,
) -> AppResult<Vec<String>> {
    let root = state.vault_root()?;
    let loc = locate(&root, &notebook)?;
    let dir = loc.base.join("assets");
    files.iter().map(|f| assets::copy_file(&dir, f)).collect()
}
