//! Tansu backend. `main.rs` just calls `run()`.

mod assets;
mod clock;
mod commands;
mod error;
mod fsutil;
mod notebook;
mod protocol;
mod settings;
mod snapshots;
mod state;
mod vault;

use tauri::Manager;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // `vault://` serves files from the open vault only (images, PDFs…).
        .register_uri_scheme_protocol("vault", protocol::handle)
        .setup(|app| {
            // Settings and snapshots live in the OS app-data folder,
            // e.g. %APPDATA%\dev.tansu.notebook
            let data_dir = app.path().app_data_dir()?;
            app.manage(AppState::new(data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_info,
            commands::app::set_theme,
            commands::vault::get_vault_tree,
            commands::vault::pick_vault,
            commands::vault::close_vault,
            commands::notebook::open_notebook,
            commands::notebook::save_notebook,
            commands::notebook::list_snapshots,
            commands::notebook::read_snapshot,
            commands::notebook::restore_snapshot,
            commands::assets::save_asset_bytes,
            commands::assets::import_asset_files,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tansu");
}
