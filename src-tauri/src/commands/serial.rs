//! Serial ports for the monitor cell. Computers only.

use serde::Serialize;

use crate::error::AppResult;
use crate::host::{background, other, AppHandle, Emitter, Manager, State};
use crate::serial::{Event, Line, PortInfo};
use crate::state::AppState;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SerialEvent {
    path: String,
    cell_id: String,
    lines: Vec<Line>,
    closed: bool,
    error: Option<String>,
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn serial_ports() -> AppResult<Vec<PortInfo>> {
    background(|| crate::serial::ports().map_err(other)).await
}

/// Open a port for a cell. Data arrives as `serial-data` events.
#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn serial_open(
    app: AppHandle,
    path: String,
    cell_id: String,
    port: String,
    baud: u32,
) -> AppResult<()> {
    background(move || {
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
        app.state::<AppState>()
            .serial
            .open(&key, &port, baud, emit)
            .map_err(other)
    })
    .await
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub async fn serial_close(app: AppHandle, path: String, cell_id: String) -> AppResult<()> {
    background(move || {
        app.state::<AppState>()
            .serial
            .close(&format!("{path}#{cell_id}"));
        Ok(())
    })
    .await
}

#[cfg_attr(feature = "desktop", tauri::command)]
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
