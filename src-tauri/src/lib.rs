//! Tansu backend. `main.rs` just calls `run()`.

mod commands;
mod error;
mod fsutil;
mod settings;
mod state;
mod vault;

use tauri::Manager;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Settings live in the OS app-data folder, e.g. %APPDATA%\dev.tansu.notebook
            let data_dir = app.path().app_data_dir()?;
            let state = AppState::new(data_dir.join(settings::settings_file_name()));
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_info,
            commands::app::set_theme,
            commands::vault::get_vault_tree,
            commands::vault::pick_vault,
            commands::vault::close_vault,
            commands::notebook::read_notebook_source,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tansu");
}
