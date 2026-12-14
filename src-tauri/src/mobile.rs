//! The phone app: the same commands as the computer app, called by name with
//! JSON from a small native shell (`mobile/ios`, `mobile/android`) that shows
//! the pages in the system's web view.

use std::collections::BTreeSet;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::commands::{
    analysis, app, assets, engines, files, guard, lab, notebook, parsers, review, search, sync,
    vault, work,
};
use crate::error::{AppError, AppResult};
use crate::host::{AppHandle, Manager};
use crate::locking;
use crate::state::AppState;
use crate::vault::resolve_in_vault;
use crate::{protocol, services};

include!(concat!(env!("OUT_DIR"), "/pages.rs"));

/// How the page reaches the native shell around it.
#[cfg(target_os = "ios")]
const HOST: &[u8] = include_bytes!("../../mobile/host/ios.js");
#[cfg(target_os = "android")]
const HOST: &[u8] = include_bytes!("../../mobile/host/android.js");
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const HOST: &[u8] = include_bytes!("../../mobile/host/browser.js");

/// What a page may load: only the app's own files. The computer app has the
/// same rule in `tauri.conf.json`.
const PAGE_POLICY: &str = "default-src 'self'; img-src 'self' data: blob:; \
    style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self'";
/// Notes are never code: an SVG or HTML file in the vault can't run scripts.
const VAULT_POLICY: &str = "script-src 'none'; object-src 'none'";

pub struct Phone {
    app: AppHandle,
}

/// What the web view gets for an address.
pub struct File {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// `Content-Security-Policy`
    pub policy: &'static str,
}

/// One argument of a command. Rust finds out which type is wanted from the
/// command's own signature; a missing argument counts as `null`.
fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> AppResult<T> {
    // `cell_id` in Rust is `cellId` in the frontend.
    let mut camel = String::new();
    let mut up = false;
    for c in name.chars() {
        match c {
            '_' => up = true,
            c if up => {
                camel.extend(c.to_uppercase());
                up = false;
            }
            c => camel.push(c),
        }
    }
    let v = args.get(&camel).cloned().unwrap_or(Value::Null);
    serde_json::from_value(v).map_err(|e| AppError::Other(format!("{camel}: {e}")))
}

fn reply<T: Serialize>(v: T) -> AppResult<Value> {
    Ok(serde_json::to_value(v)?)
}

/// `async` commands only wait for `host::background`, which on the phone is
/// done as soon as it is asked: one poll is enough.
fn finish<F: Future>(f: F) -> F::Output {
    match pin!(f).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => unreachable!("phone commands never wait"),
    }
}

/// Calls the listed commands by name. Each line is `module::command(inputs)`:
/// `state` and `app` are handed over, anything else is read from the JSON.
macro_rules! commands {
    ($cmd:expr, $app:expr, $args:expr;
     plain { $($pm:ident :: $pc:ident ( $($pa:ident),* ))* }
     fallible { $($fm:ident :: $fc:ident ( $($fa:ident),* ))* }
     waiting { $($wm:ident :: $wc:ident ( $($wa:ident),* ))* }
    ) => {
        match $cmd {
            $(stringify!($pc) => reply($pm::$pc($(commands!(@ $pa $app, $args)),*)),)*
            $(stringify!($fc) => reply($fm::$fc($(commands!(@ $fa $app, $args)),*)?),)*
            $(stringify!($wc) => reply(finish($wm::$wc($(commands!(@ $wa $app, $args)),*))?),)*
            other => Err(AppError::Other(format!("{other} isn't part of the phone app"))),
        }
    };
    (@ state $app:expr, $args:expr) => { $app.state::<AppState>() };
    (@ app $app:expr, $args:expr) => { $app.clone() };
    (@ $name:ident $app:expr, $args:expr) => { arg($args, stringify!($name))? };
}

impl Phone {
    /// `data` holds settings, snapshots and caches; `vault` the notes.
    pub fn start(data: PathBuf, vault: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&data)?;
        std::fs::create_dir_all(&vault)?;
        let state = AppState::new(data);
        // Never saved: iOS moves the app's folder with every update.
        state.lock().vault = Some(vault);
        let app = AppHandle::new(state);
        services::start(&app);
        Ok(Self { app })
    }

    /// `{"ok": result}` or `{"err": "what went wrong"}`.
    pub fn call(&self, cmd: &str, args: &str) -> String {
        let result = serde_json::from_str(args)
            .map_err(AppError::from)
            .and_then(|args| self.run(cmd, &args));
        match result {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "err": e }),
        }
        .to_string()
    }

    fn run(&self, cmd: &str, args: &Value) -> AppResult<Value> {
        if cmd == "next_events" {
            return reply(self.app.next_events(Duration::from_secs(25)));
        }
        // Giving a workspace its first password (or taking it away) changes
        // the files on the computer too; that is done there.
        if cmd == "lock_workspace" {
            let root = self.app.state::<AppState>().vault_root()?;
            let name: String = arg(args, "name")?;
            if !locking::protected(&root).contains(&name) {
                return Err(AppError::Other(
                    "set the first password on the computer; it will lock this copy too".into(),
                ));
            }
        }
        let app = &self.app;
        let result = commands!(cmd, app, args;
            plain {
                app::get_app_info(state)
                analysis::calc_eval(state, source, params)
                analysis::get_library(state)
                engines::interrupt_cell(state, path, cell_id, engine)
                engines::notebook_kernels(state, path)
                search::rebuild_index(app)
            }
            fallible {
                app::set_theme(state, theme)
                app::set_toolbar(state, side, hidden)
                vault::get_vault_tree(state)
                notebook::open_notebook(state, path)
                notebook::save_notebook(state, path, doc, expected_hash, bump_revision, force_snapshot)
                notebook::list_versions(state, path)
                notebook::read_version(state, path, id, at)
                notebook::restore_version(state, path, id, at)
                assets::save_asset_bytes(state, notebook, filename, data)
                assets::save_generated(state, notebook, filename, text)
                search::search(state, query, tag, limit)
                search::list_notes(state)
                search::backlinks(state, path)
                search::resolve_link(state, target, from)
                search::list_tags(state)
                search::link_graph(state)
                files::create_notebook(state, folder, name)
                files::create_folder(state, parent, name)
                files::rename_item(state, path, new_name)
                files::move_item(state, path, dest_folder)
                files::list_folders(state)
                files::trash_item(state, path)
                files::list_trash(state)
                files::restore_item(state, id)
                engines::load_outputs(state, path)
                engines::clear_output(state, path, cell_id)
                parsers::read_asset_text(state, notebook, rel, max_bytes)
                analysis::set_params(state, path, values)
                work::list_tasks(state)
                work::set_task_done(state, path, line, done)
                work::list_templates(state, workspace, today)
                work::create_from_template(state, folder, name, template, today)
                work::compile_week(state, workspace, day, folder)
                work::get_references(state)
                work::part_card(state, name)
                review::review_overview(state, today)
                review::grade_card(state, path, key, grade, today)
                review::tag_mistake(state, path, key, kind, today)
            }
            waiting {
                engines::list_engines(app, refresh)
                engines::engine_for(app, lang)
                guard::history_info(state)
                guard::lock_workspace(app, state, name, password)
                guard::unlock_workspace(app, state, name, password)
                sync::sync_status(app)
                sync::pair_computer(app, address, code, phone)
                sync::set_computer_address(app, address)
                sync::unpair_computer(app)
                sync::sync_now(app, sure)
                parsers::read_vcd(app, notebook, rel)
                parsers::read_spice_raw(app, notebook, rel)
                lab::read_touchstone(app, notebook, rel)
                lab::read_pcap(app, notebook, rel)
                lab::read_pcap_packet(app, notebook, rel, n)
                lab::read_asset_bytes(app, notebook, rel)
                lab::convert_asset(app, notebook, rel, engine, run)
            }
        )?;
        self.after(cmd, args, &result);
        Ok(result)
    }

    /// No file watcher here, and no other program edits these files: every
    /// change comes from a command, so the index is told directly.
    fn after(&self, cmd: &str, args: &Value, result: &Value) {
        let path = |v: &Value| v.as_str().map(str::to_string);
        let (paths, tree): (Vec<Option<String>>, bool) = match cmd {
            "save_notebook" | "restore_version" | "set_params" | "set_task_done" => {
                (vec![path(&args["path"])], false)
            }
            "create_notebook" | "create_from_template" => (vec![path(result)], true),
            "compile_week" => (vec![path(&result["path"])], true),
            "create_folder" | "rename_item" | "move_item" | "trash_item" | "restore_item" => {
                (vec![], true)
            }
            "lock_workspace" | "unlock_workspace" => (vec![], true),
            _ => return,
        };
        let paths: BTreeSet<String> = paths.into_iter().flatten().collect();
        services::changed(&self.app, paths, tree);
    }

    /// A page of the app, or a vault file under `vault/`. `path` is already
    /// percent-decoded and has no leading `/`.
    pub fn file(&self, path: &str) -> Option<File> {
        if let Some(rel) = path.strip_prefix("vault/") {
            let (bytes, mime) = protocol::read(&self.app.state::<AppState>(), rel).ok()?;
            return Some(File {
                bytes,
                mime,
                policy: VAULT_POLICY,
            });
        }
        let path = if path.is_empty() { "index.html" } else { path };
        let bytes = if path == "host.js" {
            HOST.to_vec()
        } else {
            let i = PAGES.binary_search_by(|(p, _)| (*p).cmp(path)).ok()?;
            PAGES[i].1.to_vec()
        };
        let bytes = if path == "index.html" {
            // First in the page, so `window.__host` is there before the app runs.
            String::from_utf8_lossy(&bytes)
                .replacen("<head>", r#"<head><script src="/host.js"></script>"#, 1)
                .into_bytes()
        } else {
            bytes
        };
        Some(File {
            bytes,
            mime: page_mime(path),
            policy: PAGE_POLICY,
        })
    }

    /// Where a vault file is on the device, to open it in another app.
    pub fn path(&self, rel: &str) -> Option<PathBuf> {
        let root = self.app.state::<AppState>().vault_root().ok()?;
        resolve_in_vault(&root, rel).ok().filter(|p| p.is_file())
    }
}

fn page_mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        _ => protocol::mime_for(path),
    }
}
