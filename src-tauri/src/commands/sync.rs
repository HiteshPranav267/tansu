//! Phone sync: the switch and the paired phones on the computer, pairing and
//! the Sync button on the phone.

use serde::Serialize;

use crate::crypto::Cost;
use crate::error::AppResult;
use crate::host::{background, AppHandle, Emitter, Manager};
use crate::state::AppState;

#[cfg(feature = "desktop")]
pub use computer::*;
#[cfg(not(feature = "desktop"))]
pub use phone::*;

#[cfg(feature = "desktop")]
mod computer {
    use super::*;
    use crate::host::{other, State};
    use crate::sync::server::{self, Server};
    use crate::sync::PORT;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct PhoneInfo {
        id: String,
        name: String,
        vault: String,
        paired: String,
        last_sync: Option<String>,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct PhoneSync {
        pub on: bool,
        /// What to type on the phone.
        pub address: Option<String>,
        pub phones: Vec<PhoneInfo>,
    }

    fn info(state: &AppState) -> PhoneSync {
        let server = state.sync.lock().unwrap_or_else(|e| e.into_inner());
        PhoneSync {
            on: server.is_some(),
            address: server.as_ref().and_then(|_| server::local_address()),
            // Without the keys: the frontend has no use for them.
            phones: server::devices(&state.data_dir())
                .into_iter()
                .map(|d| PhoneInfo {
                    id: d.id,
                    name: d.name,
                    vault: d.vault,
                    paired: d.paired,
                    last_sync: d.last_sync,
                })
                .collect(),
        }
    }

    /// Start listening for paired phones.
    pub fn listen(app: &AppHandle) -> AppResult<()> {
        let state = app.state::<AppState>();
        let (ask, tell) = (app.clone(), app.clone());
        // Automated checks stay on this machine, so Windows doesn't ask.
        let local = cfg!(debug_assertions) && std::env::var_os("TANSU_SYNC_LOCAL").is_some();
        let on = if local {
            std::net::Ipv4Addr::LOCALHOST
        } else {
            std::net::Ipv4Addr::UNSPECIFIED
        };
        let server = Server::start(
            (on, PORT),
            state.data_dir(),
            Cost::NORMAL,
            move || ask.state::<AppState>().lock().vault.clone(),
            move || {
                let _ = tell.emit("phone-sync", ());
            },
        )
        .map_err(|e| other(format!("phone sync can't start: {e}")))?;
        *state.sync.lock().unwrap_or_else(|e| e.into_inner()) = Some(server);
        Ok(())
    }

    #[tauri::command]
    pub async fn phone_sync(app: AppHandle) -> AppResult<PhoneSync> {
        background(move || Ok(info(&app.state::<AppState>()))).await
    }

    #[tauri::command]
    pub async fn set_phone_sync(app: AppHandle, on: bool) -> AppResult<PhoneSync> {
        background(move || {
            let state = app.state::<AppState>();
            let running = state
                .sync
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some();
            if on && !running {
                listen(&app)?;
            } else if !on {
                *state.sync.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            {
                let mut inner = state.lock();
                inner.settings.phone_sync = on;
                inner.save_settings()?;
            }
            Ok(info(&state))
        })
        .await
    }

    /// A code for pairing one phone in the next five minutes.
    #[tauri::command]
    pub fn pairing_code(state: State<'_, AppState>) -> AppResult<String> {
        state.vault_root()?;
        match &*state.sync.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(s) => Ok(s.new_code()?),
            None => Err(other("turn phone sync on first")),
        }
    }

    #[tauri::command]
    pub async fn forget_phone(app: AppHandle, id: String) -> AppResult<PhoneSync> {
        background(move || {
            let state = app.state::<AppState>();
            server::forget(&state.data_dir(), &id)?;
            Ok(info(&state))
        })
        .await
    }
}

#[cfg(not(feature = "desktop"))]
mod phone {
    use std::sync::Mutex;

    use super::*;
    use crate::host::other;
    use crate::services;
    use crate::sync::client::{self, Report};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SyncStatus {
        /// Name and address; `None` until a computer is paired.
        computer: Option<(String, String)>,
        last_sync: Option<String>,
        /// Files changed here since then.
        unsynced: usize,
    }

    #[derive(Serialize, Clone)]
    struct Progress {
        done: usize,
        all: usize,
    }

    fn status(state: &AppState) -> AppResult<SyncStatus> {
        let data = state.data_dir();
        let c = client::computer(&data);
        Ok(SyncStatus {
            unsynced: match c {
                Some(_) => client::unsynced(&state.vault_root()?, &data)?,
                None => 0,
            },
            last_sync: c.as_ref().and_then(|c| c.last_sync.clone()),
            computer: c.map(|c| (c.name, c.address)),
        })
    }

    pub async fn sync_status(app: AppHandle) -> AppResult<SyncStatus> {
        background(move || status(&app.state::<AppState>())).await
    }

    pub async fn pair_computer(
        app: AppHandle,
        address: String,
        code: String,
        phone: String,
    ) -> AppResult<SyncStatus> {
        background(move || {
            let state = app.state::<AppState>();
            client::pair(&state.data_dir(), &address, &code, &phone, Cost::NORMAL)?;
            status(&state)
        })
        .await
    }

    pub async fn set_computer_address(app: AppHandle, address: String) -> AppResult<SyncStatus> {
        background(move || {
            let state = app.state::<AppState>();
            client::set_address(&state.data_dir(), &address)?;
            status(&state)
        })
        .await
    }

    pub async fn unpair_computer(app: AppHandle) -> AppResult<SyncStatus> {
        background(move || {
            let state = app.state::<AppState>();
            client::unpair(&state.data_dir())?;
            status(&state)
        })
        .await
    }

    /// `sure`: go ahead even if most of one side will be deleted.
    pub async fn sync_now(app: AppHandle, sure: bool) -> AppResult<Report> {
        static ONE: Mutex<()> = Mutex::new(());
        background(move || {
            let Ok(_guard) = ONE.try_lock() else {
                return Err(other("already syncing"));
            };
            let state = app.state::<AppState>();
            let (root, data) = (state.vault_root()?, state.data_dir());
            let mut touched = Vec::new();
            let result = client::sync(&root, &data, sure, &mut touched, &|done, all| {
                let _ = app.emit("sync-progress", Progress { done, all });
            });
            // Also after a broken connection: some files did arrive.
            let notes = touched
                .iter()
                .filter_map(|p| services::notebook_of(&root, &root.join(p)))
                .collect();
            if !touched.is_empty() {
                services::changed(&app, notes, true);
            }
            result
        })
        .await
    }
}
