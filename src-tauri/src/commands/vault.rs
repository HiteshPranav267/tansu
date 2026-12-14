#[cfg(feature = "desktop")]
use crate::error::AppError;
use crate::error::AppResult;
use crate::host::State;
use crate::state::AppState;
use crate::vault::{scan_vault, VaultTree};

/// The tree of the vault that is open right now.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn get_vault_tree(state: State<'_, AppState>) -> AppResult<VaultTree> {
    let root = state.vault_root()?;
    scan_vault(&root)
}

/// Show the OS folder picker and open the chosen folder as the vault.
/// Returns `None` if the user cancels.
///
/// This is `async` so it runs off the main thread; the blocking dialog would
/// otherwise freeze the window.
#[cfg(feature = "desktop")]
#[tauri::command]
pub async fn pick_vault(
    app: crate::host::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<VaultTree>> {
    use tauri_plugin_dialog::DialogExt;
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Open vault")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let root = picked
        .into_path()
        .map_err(|e| AppError::Other(e.to_string()))?;

    // Keep the last changes of the vault that is being left.
    crate::services::commit_history(&app);
    let tree = scan_vault(&root)?;
    {
        let mut inner = state.lock();
        inner.vault = Some(root.clone());
        inner.settings.vault_path = Some(root.display().to_string());
        inner.save_settings()?;
    } // lock released here, before the services take it again
    crate::services::start(&app);
    Ok(Some(tree))
}

/// Close the vault for this session and forget it in settings.
#[cfg(feature = "desktop")]
#[tauri::command]
pub fn close_vault(app: crate::host::AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    crate::services::commit_history(&app);
    crate::services::stop(&app);
    let mut inner = state.lock();
    inner.vault = None;
    inner.settings.vault_path = None;
    inner.save_settings()
}
