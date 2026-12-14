use serde::Serialize;

use crate::error::AppResult;
use crate::host::State;
use crate::settings::Theme;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: &'static str,
    pub is_dev: bool,
    pub vault_path: Option<String>,
    pub theme: Theme,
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
    }
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn set_theme(state: State<'_, AppState>, theme: Theme) -> AppResult<()> {
    let mut inner = state.lock();
    inner.settings.theme = theme;
    inner.save_settings()
}
