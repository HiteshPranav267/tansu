//! One error type for every Tauri command.
//!
//! Commands return `Result<T, AppError>`. Tauri needs the error to be
//! serialisable so it can reach the frontend, where it arrives as a plain string.

use serde::{Serialize, Serializer};

// `thiserror` writes the `Display` impl for us from the `#[error(...)]` lines.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Json(#[from] serde_json::Error),

    #[error("no vault is open")]
    NoVault,

    #[error("not a folder: {0}")]
    NotAFolder(String),

    #[error("path is outside the vault: {0}")]
    OutsideVault(String),

    #[error("changed on disk: {0}")]
    Conflict(String),

    #[error("{0}")]
    Other(String),
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// Shorthand used across the crate.
pub type AppResult<T> = Result<T, AppError>;
