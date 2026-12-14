//! Engine commands: list/test engines, run cells, interrupt, restart, outputs.
//!
//! Running is slow, so these are `async` commands that hand the real work to
//! `spawn_blocking` (a thread meant for blocking work), keeping the UI responsive.

use std::collections::HashMap;

use super::notebook::locate;
use crate::engines::detect::Detection;
use crate::engines::manifest::{self, Manifest};
use crate::engines::outputs::{self, CellResult, Output};
use crate::engines::{kernel_key, tool_path, Choice, Event, Request};
use crate::error::{AppError, AppResult};
use crate::host::{background, AppHandle, Emitter, Manager, State};
use crate::state::AppState;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    #[serde(flatten)]
    pub manifest: Manifest,
    pub detection: Option<Detection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineList {
    pub engines: Vec<EngineInfo>,
    /// Manifests that failed to load, with the reason.
    pub problems: Vec<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CellEvent {
    path: String,
    cell_id: String,
    /// `None` means "clear the output so far".
    output: Option<Output>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct KernelStatus {
    pub path: String,
    pub engine: String,
    pub state: String,
    pub label: String,
}

pub(super) fn manifests(state: &AppState) -> (Vec<Manifest>, Vec<String>) {
    let vault = state.lock().vault.clone();
    manifest::load_all(vault.as_deref())
}

/// Every engine, detecting all of them in parallel. The answers are kept;
/// `refresh` looks again, after installing something.
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn list_engines(app: AppHandle, refresh: bool) -> AppResult<EngineList> {
    background(move || {
        if refresh {
            tool_path::refresh();
        }
        let state = app.state::<AppState>();
        let (all, problems) = manifests(&state);
        let engines = std::thread::scope(|s| {
            let handles: Vec<_> = all
                .into_iter()
                .map(|m| {
                    let st = &state;
                    s.spawn(move || {
                        let d = st.engines.detection(&m, refresh);
                        EngineInfo {
                            manifest: m,
                            detection: Some(d),
                        }
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        Ok(EngineList { engines, problems })
    })
    .await
}

/// Re-check one engine ("Test" button).
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn test_engine(app: AppHandle, id: String) -> AppResult<Detection> {
    background(move || {
        tool_path::refresh();
        let state = app.state::<AppState>();
        let (all, _) = manifests(&state);
        let m = all
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| AppError::Other(format!("no engine {id}")))?;
        Ok(state.engines.detection(&m, true))
    })
    .await
}

/// Which engine would run a fence, and is it installed? `None`: not runnable.
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn engine_for(app: AppHandle, lang: String) -> AppResult<Option<Choice>> {
    background(move || {
        let state = app.state::<AppState>();
        let (all, _) = manifests(&state);
        Ok(state.engines.choose(&all, &lang).map(|(_, c)| c))
    })
    .await
}

/// Run one cell. Output streams arrive as `cell-output` events; the full
/// result is returned and saved to `outputs/<cell-id>.json`.
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn run_cell(
    app: AppHandle,
    path: String,
    cell_id: String,
    lang: String,
    source: String,
    attrs: Vec<(String, String)>,
    params: Option<Vec<Param>>,
) -> AppResult<CellResult> {
    background(move || {
        let state = app.state::<AppState>();
        let root = state.vault_root()?;
        let loc = locate(&root, &path)?;
        let bundle = loc
            .bundle
            .ok_or_else(|| AppError::Other("code cells run in .tansu notebooks only".into()))?;
        let data_dir = state.data_dir();
        let (all, _) = manifests(&state);
        let Some((m, choice)) = state.engines.choose(&all, &lang) else {
            return Err(AppError::Other(format!("no engine runs `{lang}` cells")));
        };
        if !choice.found {
            return Ok(missing(&cell_id, &choice.id));
        }
        // sympy / plot / schemdraw cells run in the python engine's kernel.
        let m = match m
            .share
            .as_deref()
            .and_then(|id| all.iter().find(|x| x.id == id))
        {
            Some(base) => Manifest {
                wrap: m.wrap.clone(),
                ..base.clone()
            },
            None => m,
        };
        let params: Vec<(String, String)> = params
            .unwrap_or_default()
            .iter()
            .filter_map(Param::rendered)
            .collect();
        let emit = |ev: Event| match ev {
            Event::Output(o) => {
                let _ = app.emit(
                    "cell-output",
                    CellEvent {
                        path: path.clone(),
                        cell_id: cell_id.clone(),
                        output: Some(o),
                    },
                );
            }
            Event::Clear => {
                let _ = app.emit(
                    "cell-output",
                    CellEvent {
                        path: path.clone(),
                        cell_id: cell_id.clone(),
                        output: None,
                    },
                );
            }
            Event::Kernel { key, state, label } => {
                let engine = key.rsplit('|').next().unwrap_or_default().to_string();
                let _ = app.emit(
                    "kernel-status",
                    KernelStatus {
                        path: path.clone(),
                        engine,
                        state: state.into(),
                        label,
                    },
                );
            }
        };
        let req = Request {
            bundle: &bundle,
            notebook: &path,
            cell_id: &cell_id,
            source: &source,
            attrs: &attrs,
            params: &params,
            data_dir: &data_dir,
        };
        let result = state.engines.run(&m, &req, &emit);
        outputs::write(&bundle, &result)?;
        Ok(result)
    })
    .await
}

/// A notebook parameter as the frontend sends it.
#[derive(serde::Deserialize, Debug, Clone)]
pub struct Param {
    pub name: String,
    pub value: serde_json::Value,
    #[serde(default)]
    pub unit: Option<String>,
}

impl Param {
    /// Written for tools: numbers as `22000.0` / `1e-7`, text quoted.
    fn rendered(&self) -> Option<(String, String)> {
        let ok_name = !self.name.is_empty()
            && self.name.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !self.name.starts_with(|c: char| c.is_ascii_digit());
        if !ok_name {
            return None;
        }
        let v = match &self.value {
            serde_json::Value::Number(n) => format!("{:?}", n.as_f64()?),
            serde_json::Value::String(t) => serde_json::to_string(t).ok()?,
            serde_json::Value::Bool(b) => if *b { "1" } else { "0" }.to_string(),
            _ => return None,
        };
        Some((self.name.clone(), v))
    }

    /// The value as a calc quantity (unit included).
    pub fn quantity(&self) -> Option<crate::calc::Quantity> {
        let v = self.value.as_f64()?;
        let mut q = crate::calc::Quantity::num(v);
        if let Some(u) = self.unit.as_deref().filter(|u| !u.trim().is_empty()) {
            let unit = crate::calc::quantity(&format!("1 {u}")).ok()?;
            q = crate::calc::Quantity {
                v: v * unit.v,
                dim: unit.dim,
            };
        }
        Some(q)
    }
}

pub(super) fn missing(cell_id: &str, engine: &str) -> CellResult {
    CellResult {
        cell_id: cell_id.into(),
        engine: engine.into(),
        executed_at: crate::clock::now_iso(),
        duration_ms: 0,
        status: "missing".into(),
        execution_count: None,
        commands: vec![],
        outputs: vec![],
    }
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn interrupt_cell(
    state: State<'_, AppState>,
    path: String,
    cell_id: String,
    engine: Option<String>,
) {
    state.engines.interrupt(&path, &cell_id, engine.as_deref());
}

/// Shut a kernel down; the next run starts a fresh one.
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn restart_kernel(app: AppHandle, path: String, engine: String) -> AppResult<bool> {
    background(move || {
        let state = app.state::<AppState>();
        let stopped = state.engines.shutdown_kernel(&kernel_key(&path, &engine));
        let _ = app.emit(
            "kernel-status",
            KernelStatus {
                path,
                engine,
                state: "off".into(),
                label: String::new(),
            },
        );
        Ok(stopped)
    })
    .await
}

/// Kernels currently running for a notebook.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn notebook_kernels(state: State<'_, AppState>, path: String) -> Vec<KernelStatus> {
    state
        .engines
        .kernels_of(&path)
        .into_iter()
        .map(|(engine, label)| KernelStatus {
            path: path.clone(),
            engine,
            state: "idle".into(),
            label,
        })
        .collect()
}

/// Saved outputs of a notebook, keyed by cell id (empty for plain `.md`).
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn load_outputs(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<HashMap<String, CellResult>> {
    let root = state.vault_root()?;
    let loc = locate(&root, &path)?;
    Ok(loc
        .bundle
        .map(|b| outputs::load_all(&b))
        .unwrap_or_default())
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn clear_output(state: State<'_, AppState>, path: String, cell_id: String) -> AppResult<()> {
    let root = state.vault_root()?;
    if let Some(b) = locate(&root, &path)?.bundle {
        outputs::clear(&b, &cell_id)?;
    }
    Ok(())
}
