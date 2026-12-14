//! Tansu backend. `main.rs` just calls `run()`.

mod assets;
mod bib;
mod calc;
mod clock;
mod commands;
mod crypto;
mod engines;
mod error;
mod fsutil;
mod history;
mod index;
mod ipynb;
mod library;
mod locking;
mod notebook;
mod parsers;
mod protocol;
mod review;
mod serial;
mod services;
mod settings;
mod snapshots;
mod state;
mod templates;
mod vault;
mod weekly;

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
            services::start(app.handle());
            services::keep_history(app.handle().clone());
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
            commands::notebook::list_versions,
            commands::notebook::read_version,
            commands::notebook::restore_version,
            commands::guard::history_info,
            commands::guard::set_history,
            commands::guard::commit_history,
            commands::guard::lock_workspace,
            commands::guard::unlock_workspace,
            commands::guard::unprotect_workspace,
            commands::assets::save_asset_bytes,
            commands::assets::import_asset_files,
            commands::assets::save_generated,
            commands::search::search,
            commands::search::list_notes,
            commands::search::backlinks,
            commands::search::resolve_link,
            commands::search::list_tags,
            commands::search::link_graph,
            commands::search::rebuild_index,
            commands::ipynb::import_ipynb,
            commands::ipynb::export_ipynb,
            commands::files::create_notebook,
            commands::files::create_folder,
            commands::files::rename_item,
            commands::files::move_item,
            commands::files::list_folders,
            commands::engines::list_engines,
            commands::engines::test_engine,
            commands::engines::engine_for,
            commands::engines::run_cell,
            commands::engines::interrupt_cell,
            commands::engines::restart_kernel,
            commands::engines::notebook_kernels,
            commands::engines::load_outputs,
            commands::engines::clear_output,
            commands::parsers::read_vcd,
            commands::parsers::read_asset_text,
            commands::parsers::read_spice_raw,
            commands::lab::serial_ports,
            commands::lab::serial_open,
            commands::lab::serial_close,
            commands::lab::serial_write,
            commands::lab::read_touchstone,
            commands::lab::read_pcap,
            commands::lab::read_pcap_packet,
            commands::lab::read_asset_bytes,
            commands::lab::convert_asset,
            commands::analysis::calc_eval,
            commands::analysis::get_library,
            commands::analysis::set_params,
            commands::work::list_tasks,
            commands::work::set_task_done,
            commands::work::list_templates,
            commands::work::create_from_template,
            commands::work::compile_week,
            commands::work::get_references,
            commands::work::part_card,
            commands::review::review_overview,
            commands::review::grade_card,
            commands::review::tag_mistake,
            commands::export::export_tools,
            commands::export::export_build,
            commands::export::export_bytes,
            commands::export::export_save,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Tansu")
        .run(|app, event| {
            // Stop kernels and running cells when the app quits.
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().engines.shutdown_all();
                app.state::<AppState>().serial.close_all();
                services::commit_history(app);
            }
        });
}
