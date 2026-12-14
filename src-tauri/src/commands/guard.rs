//! Looking after the notes: version history and password-locked workspaces.

use crate::crypto::Cost;
use crate::error::AppResult;
use crate::history::{self, HistoryInfo};
use crate::host::{background, AppHandle, Manager, State};
use crate::locking;
use crate::services;
use crate::state::AppState;

#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn history_info(state: State<'_, AppState>) -> AppResult<HistoryInfo> {
    let root = state.vault_root()?;
    background(move || Ok(history::info(&root))).await
}

#[cfg_attr(feature = "desktop", tauri::command)]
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
#[cfg_attr(feature = "desktop", tauri::command)]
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
#[cfg_attr(feature = "desktop", tauri::command)]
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

#[cfg_attr(feature = "desktop", tauri::command)]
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
#[cfg_attr(feature = "desktop", tauri::command)]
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
