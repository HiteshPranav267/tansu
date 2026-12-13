//! Lab and hardware: serial ports, captures, and files converted by a tool
//! (KiCad drawings, STEP models).

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::engines::{manifests, missing};
use super::notebook::locate;
use super::parsers::file_of;
use crate::engines::outputs::{self, CellResult};
use crate::engines::Request;
use crate::error::{AppError, AppResult};
use crate::parsers::pcap::{self, Capture};
use crate::parsers::touchstone::{self, Touchstone};
use crate::serial::{Event, Line, PortInfo};
use crate::state::AppState;

fn other(e: impl std::fmt::Display) -> AppError {
    AppError::Other(e.to_string())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SerialEvent {
    path: String,
    cell_id: String,
    lines: Vec<Line>,
    closed: bool,
    error: Option<String>,
}

#[tauri::command]
pub async fn serial_ports() -> AppResult<Vec<PortInfo>> {
    tauri::async_runtime::spawn_blocking(crate::serial::ports)
        .await
        .map_err(other)?
        .map_err(other)
}

/// Open a port for a cell. Data arrives as `serial-data` events.
#[tauri::command]
pub async fn serial_open(
    app: AppHandle,
    path: String,
    cell_id: String,
    port: String,
    baud: u32,
) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let key = format!("{path}#{cell_id}");
        let handle = app.clone();
        let emit = move |e: Event| {
            let (lines, closed, error) = match e {
                Event::Lines(l) => (l, false, None),
                Event::Closed(reason) => (Vec::new(), true, reason),
            };
            let event = SerialEvent {
                path: path.clone(),
                cell_id: cell_id.clone(),
                lines,
                closed,
                error,
            };
            let _ = handle.emit("serial-data", event);
        };
        app.state::<AppState>().serial.open(&key, &port, baud, emit)
    })
    .await
    .map_err(other)?
    .map_err(other)
}

#[tauri::command]
pub async fn serial_close(app: AppHandle, path: String, cell_id: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .serial
            .close(&format!("{path}#{cell_id}"));
    })
    .await
    .map_err(other)
}

#[tauri::command]
pub fn serial_write(
    state: State<'_, AppState>,
    path: String,
    cell_id: String,
    text: String,
) -> AppResult<()> {
    state
        .serial
        .write(&format!("{path}#{cell_id}"), &text)
        .map_err(other)
}

/// Read and parse a file of the notebook away from the UI thread.
async fn parse_file<T: Send + 'static>(
    app: AppHandle,
    notebook: String,
    rel: String,
    parse: impl FnOnce(&[u8], &str) -> Result<T, String> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = file_of(&app.state::<AppState>(), &notebook, &rel)?;
        parse(&std::fs::read(path)?, &rel).map_err(AppError::Other)
    })
    .await
    .map_err(other)?
}

#[tauri::command]
pub async fn read_touchstone(
    app: AppHandle,
    notebook: String,
    rel: String,
) -> AppResult<Touchstone> {
    parse_file(app, notebook, rel, |b, name| {
        touchstone::parse(&String::from_utf8_lossy(b), name)
    })
    .await
}

#[tauri::command]
pub async fn read_pcap(app: AppHandle, notebook: String, rel: String) -> AppResult<Capture> {
    parse_file(app, notebook, rel, |b, _| pcap::parse(b)).await
}

#[tauri::command]
pub async fn read_pcap_packet(
    app: AppHandle,
    notebook: String,
    rel: String,
    n: usize,
) -> AppResult<Vec<u8>> {
    parse_file(app, notebook, rel, move |b, _| pcap::packet_bytes(b, n)).await
}

/// The raw bytes of a file (3D models, logic captures).
#[tauri::command]
pub async fn read_asset_bytes(
    app: AppHandle,
    notebook: String,
    rel: String,
) -> AppResult<tauri::ipc::Response> {
    parse_file(app, notebook, rel, |b, _| Ok(b.to_vec()))
        .await
        .map(tauri::ipc::Response::new)
}

/// A file drawn by an outside tool: `kicad-cli` for boards, `gmsh` for STEP.
/// With `run` false this only returns the last saved result, so opening a
/// notebook never starts a program.
#[tauri::command]
pub async fn convert_asset(
    app: AppHandle,
    notebook: String,
    rel: String,
    engine: String,
    run: bool,
) -> AppResult<Option<CellResult>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        file_of(&state, &notebook, &rel)?;
        let bundle = locate(&state.vault_root()?, &notebook)?
            .bundle
            .ok_or_else(|| other("drawings are saved in .tansu notebooks only"))?;
        let id = asset_id(&rel, &engine);
        if !run {
            return Ok(outputs::load_all(&bundle).remove(&id));
        }
        let (all, _) = manifests(&state);
        let m = all
            .iter()
            .find(|m| m.id == engine)
            .ok_or_else(|| other(format!("no engine {engine}")))?;
        if !state.engines.detection(m, false).found {
            return Ok(Some(missing(&id, &m.id)));
        }
        let attrs = [("file".to_string(), rel)];
        let data_dir = state.data_dir();
        let req = Request {
            bundle: &bundle,
            notebook: &notebook,
            cell_id: &id,
            source: "",
            attrs: &attrs,
            params: &[],
            data_dir: &data_dir,
        };
        let result = state.engines.run(m, &req, &|_| {});
        outputs::write(&bundle, &result)?;
        Ok(Some(result))
    })
    .await
    .map_err(other)?
}

/// A stable output id for a converted file, e.g. `a-board-kicad_pcb-kicad-pcb`.
fn asset_id(rel: &str, engine: &str) -> String {
    let name: String = rel
        .trim_start_matches("assets/")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(36)
        .collect();
    outputs::safe_id(&format!("a-{name}-{engine}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn asset_ids_are_file_names() {
        assert_eq!(
            super::asset_id("assets/my board.kicad_pcb", "kicad-pcb"),
            "a-my-board-kicad_pcb-kicad-pcb"
        );
    }
}
