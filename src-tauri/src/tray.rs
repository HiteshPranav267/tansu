//! The icon among Windows' hidden icons, and closing the window to it.
//!
//! Closing always goes through the page first (`App.svelte`), which saves what
//! is open and then calls `close_window`.

use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::AppResult;
use crate::state::AppState;

const ID: &str = "tansu";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Tansu", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Tansu")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false) // left click opens, right click shows the menu
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show(app),
            "quit" => quit_soon(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    let on = !app.state::<AppState>().lock().settings.quit_on_close;
    tray.build(app)?.set_visible(on)
}

/// Bring the window back, also when it is minimised or behind others.
pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Let the page save first; it answers with `quit`. If it can't, quit anyway.
fn quit_soon(app: &AppHandle) {
    let _ = app.emit("quit", ());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        app.exit(0);
    });
}

/// The close button, after the page has saved: hide, or quit if the user prefers that.
#[tauri::command]
pub fn close_window(app: AppHandle, state: State<'_, AppState>) {
    let quit = state.lock().settings.quit_on_close;
    match app.get_webview_window("main") {
        Some(w) if !quit => {
            let _ = w.hide();
        }
        _ => app.exit(0),
    }
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn set_quit_on_close(app: AppHandle, state: State<'_, AppState>, on: bool) -> AppResult<()> {
    {
        let mut inner = state.lock();
        inner.settings.quit_on_close = on;
        inner.save_settings()?;
    }
    if let Some(tray) = app.tray_by_id(ID) {
        tray.set_visible(!on).map_err(crate::host::other)?;
    }
    Ok(())
}
