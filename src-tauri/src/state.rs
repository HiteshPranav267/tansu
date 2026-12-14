//! Shared app state, handed to every command by Tauri.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};

use crate::engines::Engines;
use crate::error::{AppError, AppResult};
use crate::index::VaultIndex;
use crate::locking::Keys;
use crate::review::ReviewStore;
#[cfg(feature = "desktop")]
use crate::serial::SerialHub;
use crate::settings::{self, Settings};

pub struct AppState {
    // A `Mutex` lets several commands share this safely: only one can hold
    // the lock at a time. Never hold it across an `.await`.
    inner: Mutex<Inner>,
    /// Titles, links and the search index. `None` while it is being built.
    pub index: Mutex<Option<VaultIndex>>,
    /// Flashcard history. Lock `index` first when both are needed.
    pub reviews: Mutex<Option<ReviewStore>>,
    /// Watches the vault folder; dropping it stops watching.
    #[cfg(feature = "desktop")]
    pub watcher: Mutex<Option<notify::RecommendedWatcher>>,
    /// Engine detection cache, running cells and Jupyter kernels.
    pub engines: Engines,
    /// Open serial ports.
    #[cfg(feature = "desktop")]
    pub serial: SerialHub,
    /// Listens for phones while phone sync is on.
    #[cfg(feature = "desktop")]
    pub sync: Mutex<Option<crate::sync::server::Server>>,
    /// Keys of workspaces unlocked since the app started.
    pub keys: Mutex<Keys>,
    /// Something in the vault changed since the last history commit.
    pub dirty: AtomicBool,
}

pub struct Inner {
    pub settings: Settings,
    pub settings_path: PathBuf,
    /// The app-data folder (settings, snapshots, caches).
    pub data_dir: PathBuf,
    /// The vault currently shown, if any.
    pub vault: Option<PathBuf>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        let settings_path = data_dir.join(settings::settings_file_name());
        let settings = settings::load(&settings_path);

        // Use the saved vault if it still exists; dev builds fall back to sample-vault/.
        let saved = settings
            .vault_path
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        let vault = saved.or_else(|| {
            let dev = settings::sample_vault_path();
            (cfg!(debug_assertions) && dev.is_dir()).then_some(dev)
        });

        Self {
            index: Mutex::new(None),
            reviews: Mutex::new(None),
            #[cfg(feature = "desktop")]
            watcher: Mutex::new(None),
            engines: Engines::default(),
            #[cfg(feature = "desktop")]
            serial: SerialHub::default(),
            #[cfg(feature = "desktop")]
            sync: Mutex::default(),
            keys: Mutex::default(),
            dirty: AtomicBool::new(true),
            inner: Mutex::new(Inner {
                settings,
                settings_path,
                data_dir,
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

    pub fn data_dir(&self) -> PathBuf {
        self.lock().data_dir.clone()
    }
}

impl Inner {
    pub fn save_settings(&self) -> AppResult<()> {
        settings::save(&self.settings_path, &self.settings)
    }
}
