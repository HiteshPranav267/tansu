//! Background work tied to the open vault: building the index, and watching
//! the folder so outside edits (git pull, another editor) show up live.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::Serialize;

use crate::history;
use crate::host::{AppHandle, Emitter, Manager};
use crate::index::cards::fnv;
use crate::index::VaultIndex;
use crate::locking;
use crate::review::ReviewStore;
use crate::state::AppState;
use crate::vault::NOTEBOOK_EXT;

/// Sent to the frontend as the `vault-changed` event.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultChanged {
    /// Notebooks whose files changed (vault-relative).
    pub paths: Vec<String>,
    /// Files or folders were added, removed or renamed: reload the tree.
    pub tree: bool,
}

fn index_dir(data_dir: &Path, root: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.to_string_lossy().to_lowercase().hash(&mut h);
    data_dir.join("index").join(format!("{:016x}", h.finish()))
}

fn open_reviews(data_dir: &Path, root: &Path) -> Option<ReviewStore> {
    let name = fnv(&root.to_string_lossy().to_lowercase());
    let db = data_dir.join("review").join(format!("{name}.db"));
    ReviewStore::open(ReviewStore::log_path(root), &db)
        .inspect_err(|e| eprintln!("review history unavailable: {e}"))
        .ok()
}

/// Start (or restart) indexing and watching for the current vault.
pub fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (root, data_dir) = {
        let inner = state.lock();
        (inner.vault.clone(), inner.data_dir.clone())
    };
    *state.index.lock().unwrap_or_else(|e| e.into_inner()) = None;
    stop_watching(&state);
    // Close the old one first, so its database file is free to be reopened.
    let mut reviews = state.reviews.lock().unwrap_or_else(|e| e.into_inner());
    *reviews = None;
    let Some(root) = root else { return };
    locking::recover(&root);
    state.dirty.store(true, Ordering::Relaxed);
    *reviews = open_reviews(&data_dir, &root);
    drop(reviews);

    // Build the index off the main thread; the UI works without it meanwhile.
    let handle = app.clone();
    let build_root = root.clone();
    std::thread::spawn(move || {
        let st = handle.state::<AppState>();
        match VaultIndex::build(&build_root, &index_dir(&data_dir, &build_root)) {
            Ok(idx) => {
                // Only keep it if the user hasn't switched vaults meanwhile.
                if st.lock().vault.as_deref() == Some(build_root.as_path()) {
                    *st.index.lock().unwrap_or_else(|e| e.into_inner()) = Some(idx);
                    let _ = handle.emit("index-ready", ());
                }
            }
            Err(e) => {
                let _ = handle.emit("index-error", e.to_string());
            }
        }
    });

    #[cfg(feature = "desktop")]
    match watch(app.clone(), root) {
        Ok(w) => *state.watcher.lock().unwrap_or_else(|e| e.into_inner()) = Some(w),
        Err(e) => eprintln!("file watcher unavailable: {e}"),
    }
}

pub fn stop(app: &AppHandle) {
    let state = app.state::<AppState>();
    stop_watching(&state);
    *state.index.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *state.reviews.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Forget the index on disk too: after locking a workspace it would still
/// hold words from its notes.
pub fn rebuild_from_scratch(app: &AppHandle) {
    let state = app.state::<AppState>();
    let data_dir = state.data_dir();
    stop(app);
    if let Ok(root) = state.vault_root() {
        let _ = std::fs::remove_dir_all(index_dir(&data_dir, &root));
    }
    // The last export may hold a copy as well; it is our own scratch folder.
    let _ = std::fs::remove_dir_all(data_dir.join("export"));
    start(app);
}

/// Commit the vault if its history is on and something changed.
pub fn commit_history(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(root) = state.vault_root() else { return };
    if !state.dirty.load(Ordering::Relaxed) || !history::is_on(&root) {
        return;
    }
    state.dirty.store(false, Ordering::Relaxed);
    if let Err(e) = history::commit(&root) {
        state.dirty.store(true, Ordering::Relaxed);
        eprintln!("history: {e}");
    }
}

/// Runs for as long as the app does: one commit every ten minutes at most.
pub fn keep_history(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(600));
        commit_history(&app);
    });
}

fn stop_watching(_state: &AppState) {
    #[cfg(feature = "desktop")]
    {
        *_state.watcher.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Bring the index up to date and tell the frontend. `tree`: files or folders
/// were added, removed or renamed.
pub fn changed(app: &AppHandle, paths: BTreeSet<String>, tree: bool) {
    let st = app.state::<AppState>();
    st.dirty.store(true, Ordering::Relaxed);
    if let Some(idx) = st.index.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        for p in &paths {
            let _ = idx.refresh(p);
        }
        if tree {
            let _ = idx.sync_with_disk();
        }
    }
    let _ = app.emit(
        "vault-changed",
        VaultChanged {
            paths: paths.into_iter().collect(),
            tree,
        },
    );
}

#[cfg(feature = "desktop")]
fn watch(app: AppHandle, root: PathBuf) -> notify::Result<notify::RecommendedWatcher> {
    use notify::event::ModifyKind;
    use notify::{EventKind, RecursiveMode, Watcher};

    let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(tx)?;
    watcher.watch(&root, RecursiveMode::Recursive)?;

    std::thread::spawn(move || {
        // Collect events until things go quiet for a moment, then handle them together.
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(ev) = rx.recv_timeout(Duration::from_millis(350)) {
                batch.push(ev);
            }
            let mut paths = BTreeSet::new();
            let mut tree = false;
            for ev in batch.into_iter().flatten() {
                tree |= matches!(
                    ev.kind,
                    EventKind::Create(_)
                        | EventKind::Remove(_)
                        | EventKind::Modify(ModifyKind::Name(_))
                );
                paths.extend(ev.paths.iter().filter_map(|p| notebook_of(&root, p)));
            }
            if !paths.is_empty() || tree {
                changed(&app, paths, tree);
            }
        }
        // The channel closes when the watcher is dropped: the thread ends.
    });
    Ok(watcher)
}

/// The notebook a changed file belongs to, as a vault-relative path.
/// Hidden files and folders (temp files, `.tansu/` config) are ignored.
pub fn notebook_of(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    let mut bundle: Option<String> = None;
    for c in rel.components() {
        let Component::Normal(p) = c else { return None };
        let s = p.to_string_lossy().into_owned();
        if s.starts_with('.') {
            return None; // hidden anywhere on the path: temp file or config
        }
        if bundle.is_none() {
            parts.push(s.clone());
            if s.ends_with(NOTEBOOK_EXT) {
                bundle = Some(parts.join("/"));
            }
        }
    }
    if bundle.is_some() {
        return bundle;
    }
    let joined = parts.join("/");
    joined.to_lowercase().ends_with(".md").then_some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_files_to_notebooks() {
        let root = Path::new("V");
        let f = |p: &str| notebook_of(root, &root.join(p));
        assert_eq!(f("MSc/A.tansu/notebook.md").as_deref(), Some("MSc/A.tansu"));
        assert_eq!(
            f("MSc/A.tansu/assets/x.png").as_deref(),
            Some("MSc/A.tansu")
        );
        assert_eq!(f("MSc/A.tansu").as_deref(), Some("MSc/A.tansu"));
        assert_eq!(f("Personal/list.md").as_deref(), Some("Personal/list.md"));
        assert_eq!(f("MSc/A.tansu/.notebook.md.tmp-1"), None);
        assert_eq!(f(".tansu/config.json"), None);
        assert_eq!(f("MSc/photo.jpg"), None);
    }
}
