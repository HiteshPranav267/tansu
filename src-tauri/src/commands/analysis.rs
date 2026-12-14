//! Analysis cells: the unit calculator, the formula & constants library,
//! and notebook parameters saved in `meta.json`.

use crate::host::State;
use serde::Serialize;
use serde_json::Value;

use super::engines::Param;
use super::notebook::locate;
use crate::calc::{self, Line};
use crate::error::{AppError, AppResult};
use crate::library::{self, Entry};
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryInfo {
    pub entries: Vec<Entry>,
    /// Problems reading `library.toml`.
    pub problems: Vec<String>,
}

/// Evaluate a `calc` cell. Parameters and library entries are available by name.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn calc_eval(
    state: State<'_, AppState>,
    source: String,
    params: Option<Vec<Param>>,
) -> Vec<Line> {
    let vault = state.lock().vault.clone();
    let lib = library::load(vault.as_deref());
    let params: Vec<(String, calc::Quantity)> = params
        .unwrap_or_default()
        .iter()
        .filter_map(|p| Some((p.name.clone(), p.quantity()?)))
        .collect();
    calc::evaluate(&source, &params, &lib.consts, &lib.formulas)
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn get_library(state: State<'_, AppState>) -> LibraryInfo {
    let vault = state.lock().vault.clone();
    let lib = library::load(vault.as_deref());
    LibraryInfo {
        entries: lib.entries,
        problems: lib.problems,
    }
}

/// Save the notebook's parameter values (`{"R": 22000}`) into `meta.json`.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn set_params(state: State<'_, AppState>, path: String, values: Value) -> AppResult<Value> {
    let root = state.vault_root()?;
    let bundle = locate(&root, &path)?
        .bundle
        .ok_or_else(|| AppError::Other("parameters are saved in .tansu notebooks only".into()))?;
    let empty = values.as_object().is_some_and(|m| m.is_empty());
    crate::notebook::meta::set_key(&bundle, "params", if empty { Value::Null } else { values })
}
