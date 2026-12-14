use serde::Serialize;

use crate::error::AppResult;
use crate::host::State;
use crate::settings::{Side, Theme};
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: &'static str,
    pub is_dev: bool,
    pub vault_path: Option<String>,
    pub theme: Theme,
    pub toolbar_side: Side,
    pub toolbar_hidden: bool,
    pub quit_on_close: bool,
}

// `#[tauri::command]` turns a normal function into something the frontend can
// call with `invoke("get_app_info")`. `State<AppState>` is injected by Tauri.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    let inner = state.lock();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        is_dev: cfg!(debug_assertions),
        vault_path: inner.vault.as_ref().map(|p| p.display().to_string()),
        theme: inner.settings.theme,
        toolbar_side: inner.settings.toolbar_side,
        toolbar_hidden: inner.settings.toolbar_hidden,
        quit_on_close: inner.settings.quit_on_close,
    }
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn set_theme(state: State<'_, AppState>, theme: Theme) -> AppResult<()> {
    let mut inner = state.lock();
    inner.settings.theme = theme;
    inner.save_settings()
}

/// Where the notebook toolbar sits, and whether it is shown.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn set_toolbar(state: State<'_, AppState>, side: Side, hidden: bool) -> AppResult<()> {
    let mut inner = state.lock();
    inner.settings.toolbar_side = side;
    inner.settings.toolbar_hidden = hidden;
    inner.save_settings()
}
