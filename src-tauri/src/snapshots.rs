//! Autosave snapshots, kept in the app-data folder (not in the vault):
//! `<app-data>/snapshots/<notebook-key>/<unix-secs>.md`.
//!
//! Before a save overwrites a notebook, the old text is copied here, at most
//! once every few minutes, and only the newest `KEEP` copies are kept.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clock::{iso_utc, unix_secs};
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;

pub const KEEP: usize = 20;
pub const MIN_GAP_SECS: u64 = 5 * 60;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub id: String,
    pub at: String,
    pub bytes: u64,
}

pub struct Snapshots {
    dir: PathBuf,
}

/// Which snapshots belong to a notebook: its id, or for a plain `.md` file a
/// hash of its path.
pub fn key_for(bundle: Option<&Path>, rel: &str) -> String {
    use std::hash::{Hash, Hasher};
    bundle
        .and_then(crate::notebook::meta::load)
        .and_then(|m| m.get("id").and_then(|v| v.as_str()).map(str::to_string))
        .unwrap_or_else(|| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            rel.hash(&mut h);
            format!("md-{:016x}", h.finish())
        })
}

pub fn folder(data_dir: &Path, key: &str) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    data_dir.join("snapshots").join(safe)
}

impl Snapshots {
    pub fn new(data_dir: &Path, key: &str) -> Self {
        Self {
            dir: folder(data_dir, key),
        }
    }
    /// Keep `old_text` as a snapshot unless one was taken very recently.
    pub fn maybe_take(&self, old_text: &str, force: bool) -> AppResult<()> {
        let now = unix_secs();
        let newest = self.ids().into_iter().max();
        if !force && newest.is_some_and(|t| now.saturating_sub(t) < MIN_GAP_SECS) {
            return Ok(());
        }
        // Two snapshots in the same second: the later one wins, which is fine.
        write_atomic(&self.dir.join(format!("{now}.md")), old_text.as_bytes())?;
        self.prune()
    }

    pub fn list(&self) -> Vec<SnapshotInfo> {
        let mut ids = self.ids();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.into_iter()
            .map(|t| SnapshotInfo {
                id: t.to_string(),
                at: iso_utc(t),
                bytes: fs::metadata(self.dir.join(format!("{t}.md")))
                    .map(|m| m.len())
                    .unwrap_or(0),
            })
            .collect()
    }

    pub fn read(&self, id: &str) -> AppResult<String> {
        let t: u64 = id
            .parse()
            .map_err(|_| AppError::Other(format!("bad snapshot id: {id}")))?;
        Ok(fs::read_to_string(self.dir.join(format!("{t}.md")))?)
    }

    fn ids(&self) -> Vec<u64> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                e.file_name()
                    .to_string_lossy()
                    .strip_suffix(".md")?
                    .parse()
                    .ok()
            })
            .collect()
    }

    fn prune(&self) -> AppResult<()> {
        let mut ids = self.ids();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        for old in ids.into_iter().skip(KEEP) {
            // These are our own cache files, not user files.
            let _ = fs::remove_file(self.dir.join(format!("{old}.md")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    #[test]
    fn takes_lists_reads_and_throttles() {
        let data = scratch_dir("snap");
        let s = Snapshots::new(&data, "nb-1");
        assert!(s.list().is_empty());

        s.maybe_take("v1", false).unwrap();
        s.maybe_take("v2", false).unwrap(); // throttled: too soon
        let list = s.list();
        assert_eq!(list.len(), 1);
        assert_eq!(s.read(&list[0].id).unwrap(), "v1");
        assert!(s.read("../../etc").is_err());

        fs::remove_dir_all(&data).unwrap();
    }
}
