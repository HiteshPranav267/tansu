//! Shared app state, handed to every command by Tauri.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::error::{AppError, AppResult};
use crate::settings::{self, Settings};

pub struct AppState {
    // A `Mutex` lets several commands share this safely: only one can hold
    // the lock at a time. Never hold it across an `.await`.
    inner: Mutex<Inner>,
}

pub struct Inner {
    pub settings: Settings,
    pub settings_path: PathBuf,
    /// The vault currently shown, if any.
    pub vault: Option<PathBuf>,
}

impl AppState {
    pub fn new(settings_path: PathBuf) -> Self {
        let settings = settings::load(&settings_path);

        // Use the saved vault if it still exists; dev builds fall back to dev-vault/.
        let saved = settings
            .vault_path
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        let vault = saved.or_else(|| {
            let dev = settings::dev_vault_path();
            (cfg!(debug_assertions) && dev.is_dir()).then_some(dev)
        });

        Self {
            inner: Mutex::new(Inner {
                settings,
                settings_path,
                vault,
            }),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        // A poisoned lock only means another command panicked; the data is still usable.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn vault_root(&self) -> AppResult<PathBuf> {
        self.lock().vault.clone().ok_or(AppError::NoVault)
    }
}

impl Inner {
    pub fn save_settings(&self) -> AppResult<()> {
        settings::save(&self.settings_path, &self.settings)
    }
}
