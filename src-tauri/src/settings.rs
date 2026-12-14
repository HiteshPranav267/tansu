//! App settings, stored as JSON in the OS app-data folder (never in the vault).
//!
//! Dev builds use a separate file, so `npm run tauri dev` never picks up the
//! vault that the installed app uses.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::fsutil::write_atomic;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// "Washi": the default light theme.
    #[default]
    Light,
    /// "Blueprint": the night theme.
    Dark,
}

/// The edge of the notebook that the toolbar sits on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

// `#[serde(default)]` means a missing field falls back to `Default`, so older
// settings files keep loading after we add new fields.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub vault_path: Option<String>,
    pub theme: Theme,
    /// Listen for paired phones on the local network.
    pub phone_sync: bool,
    pub toolbar_side: Side,
    pub toolbar_hidden: bool,
    /// The close button ends the app instead of hiding the window.
    pub quit_on_close: bool,
}

pub fn settings_file_name() -> &'static str {
    if cfg!(debug_assertions) {
        "settings.dev.json"
    } else {
        "settings.json"
    }
}

/// Load settings; a missing or unreadable file gives the defaults.
pub fn load(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> AppResult<()> {
    let json = serde_json::to_string_pretty(settings)?;
    write_atomic(path, json.as_bytes())?;
    Ok(())
}

/// The sample vault shipped in the repo. Only used by dev builds.
pub fn sample_vault_path() -> PathBuf {
    // `env!` reads a value at compile time: here, the folder holding Cargo.toml.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).join("sample-vault")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;

    #[test]
    fn round_trips_and_tolerates_missing_fields() {
        let dir = scratch_dir("settings");
        let file = dir.join("settings.json");

        // Missing file → defaults.
        let s = load(&file);
        assert_eq!(s.vault_path, None);
        assert_eq!(s.theme, Theme::Light);
        assert!(!s.phone_sync);

        let s = Settings {
            vault_path: Some("D:/Vault".into()),
            theme: Theme::Dark,
            phone_sync: true,
            toolbar_side: Side::Left,
            toolbar_hidden: true,
            quit_on_close: true,
        };
        save(&file, &s).unwrap();
        let back = load(&file);
        assert_eq!(back.vault_path.as_deref(), Some("D:/Vault"));
        assert_eq!(back.theme, Theme::Dark);
        assert!(back.phone_sync);
        assert_eq!(back.toolbar_side, Side::Left);
        assert!(back.toolbar_hidden && back.quit_on_close);

        // A file from an older version with fewer fields still loads.
        fs::write(&file, r#"{"vaultPath":"E:/V"}"#).unwrap();
        assert_eq!(load(&file).theme, Theme::Light);
        assert_eq!(load(&file).toolbar_side, Side::Top);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sample_vault_is_in_the_repo() {
        assert!(sample_vault_path().ends_with("sample-vault"));
    }
}
