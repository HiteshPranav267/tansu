//! Looking after the notes: version history and password-locked workspaces.

use tauri::{AppHandle, Manager, State};

use crate::crypto::Cost;
use crate::error::{AppError, AppResult};
use crate::history::{self, HistoryInfo};
use crate::locking;
use crate::services;
use crate::state::AppState;

/// Run slow work off the main thread, so the window keeps responding.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

#[tauri::command]
pub async fn history_info(state: State<'_, AppState>) -> AppResult<HistoryInfo> {
    let root = state.vault_root()?;
    background(move || Ok(history::info(&root))).await
}

#[tauri::command]
pub async fn set_history(state: State<'_, AppState>, on: bool) -> AppResult<HistoryInfo> {
    let root = state.vault_root()?;
    background(move || {
        if on {
            history::enable(&root)?;
        } else {
            history::disable(&root)?;
        }
        Ok(history::info(&root))
    })
    .await
}

/// Commit now instead of at the next ten-minute mark.
#[tauri::command]
pub async fn commit_history(state: State<'_, AppState>) -> AppResult<HistoryInfo> {
    let root = state.vault_root()?;
    background(move || {
        history::commit(&root)?;
        Ok(history::info(&root))
    })
    .await
}

/// Encrypt a workspace. `password` may be left out when it was unlocked since
/// the app started.
#[tauri::command]
pub async fn lock_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: Option<String>,
) -> AppResult<()> {
    let (root, data) = (state.vault_root()?, state.data_dir());
    // Kernels work inside the notebook folders; Windows won't move those.
    state.engines.shutdown_under(&name);
    background(move || {
        let state = app.state::<AppState>();
        let mut keys = state.keys.lock().unwrap_or_else(|e| e.into_inner());
        locking::lock(
            &root,
            &data,
            &mut keys,
            &name,
            password.as_deref(),
            Cost::NORMAL,
        )?;
        services::rebuild_from_scratch(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn unlock_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: String,
) -> AppResult<()> {
    let (root, data) = (state.vault_root()?, state.data_dir());
    background(move || {
        let state = app.state::<AppState>();
        let mut keys = state.keys.lock().unwrap_or_else(|e| e.into_inner());
        locking::unlock(&root, &data, &mut keys, &name, &password)
    })
    .await
}

/// Remove the password from an unlocked workspace.
#[tauri::command]
pub async fn unprotect_workspace(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: String,
) -> AppResult<()> {
    let root = state.vault_root()?;
    background(move || {
        let state = app.state::<AppState>();
        let mut keys = state.keys.lock().unwrap_or_else(|e| e.into_inner());
        locking::unprotect(&root, &mut keys, &name, &password)
    })
    .await
}
