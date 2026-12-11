//! Reading data files next to a notebook (assets/ and outputs/) for viewers.

use std::path::PathBuf;

use tauri::State;

use super::notebook::locate;
use crate::error::{AppError, AppResult};
use crate::parsers::spice_raw::{self, RawPlot};
use crate::parsers::vcd::{self, Vcd};
use crate::state::AppState;
use crate::vault::paths::{resolve_in_vault, to_rel};

/// `rel` is relative to the notebook folder (e.g. `assets/run1.csv`).
pub(crate) fn file_of(state: &AppState, notebook: &str, rel: &str) -> AppResult<PathBuf> {
    let root = state.vault_root()?;
    let base = locate(&root, notebook)?.base;
    let base_rel = to_rel(&root, &base);
    let joined = if base_rel.is_empty() {
        rel.to_string()
    } else {
        format!("{base_rel}/{rel}")
    };
    // resolve_in_vault rejects `..` and absolute paths.
    let path = resolve_in_vault(&root, &joined)?;
    if !path.is_file() {
        return Err(AppError::Other(format!("file not found: {rel}")));
    }
    Ok(path)
}

#[tauri::command]
pub async fn read_vcd(app: tauri::AppHandle, notebook: String, rel: String) -> AppResult<Vcd> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let path = file_of(&state, &notebook, &rel)?;
        let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
        vcd::parse(&text).map_err(AppError::Other)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// A text file (CSV, logs…), at most `max_bytes` of it.
#[tauri::command]
pub fn read_asset_text(
    state: State<'_, AppState>,
    notebook: String,
    rel: String,
    max_bytes: Option<usize>,
) -> AppResult<String> {
    use std::io::Read;
    let path = file_of(&state, &notebook, &rel)?;
    let mut buf = Vec::new();
    let limit = max_bytes.unwrap_or(8 * 1024 * 1024) as u64;
    std::fs::File::open(path)?
        .take(limit)
        .read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// A SPICE `.raw` file: every plot in it (operating point, transient, AC…).
#[tauri::command]
pub async fn read_spice_raw(
    app: tauri::AppHandle,
    notebook: String,
    rel: String,
) -> AppResult<Vec<RawPlot>> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let path = file_of(&state, &notebook, &rel)?;
        spice_raw::parse(&std::fs::read(path)?).map_err(AppError::Other)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}
