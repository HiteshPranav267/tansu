//! Keeping the phone's copy of the vault and the computer's the same, over
//! the local network (SPEC "Phone and sync").
//!
//! The computer listens (only while the user has turned it on) and the phone
//! asks. Both list their files with a hash of each; the phone compares the
//! two lists with the one from the last sync, so it can tell who changed what
//! (`plan.rs`), and then copies files either way (`client.rs`). A notebook
//! edited on both sides is kept twice, never merged by guessing.

// Each build uses one end; both are always compiled so the tests can run them
// against each other.
#![allow(dead_code)]

pub mod client;
mod files;
mod plan;
pub mod server;
#[cfg(test)]
mod tests;
mod wire;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const PORT: u16 = 47826;

/// Vault path → SHA-256 of the file, as hex.
pub type Manifest = BTreeMap<String, String>;

/// What the phone asks. File contents travel next to the message as raw bytes.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
enum Request {
    /// Sent once, over a connection opened with the code on the screen.
    Pair {
        name: String,
    },
    List,
    Get {
        path: String,
        offset: u64,
    },
    /// A piece of a file. With the last one the file is put in place, if what
    /// is there still has the hash `expected` (`None`: nothing there).
    Put {
        path: String,
        offset: u64,
        last: bool,
        hash: String,
        expected: Option<String>,
    },
    Delete {
        path: String,
        expected: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "re", rename_all = "camelCase")]
enum Reply {
    Paired {
        /// Hex.
        device: String,
        key: String,
        computer: String,
    },
    Files(Listing),
    Chunk {
        size: u64,
    },
    Done,
    Refused {
        why: String,
    },
}

/// One side's files.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Listing {
    pub files: Manifest,
    /// Workspaces with a password.
    pub protected: Vec<String>,
    /// Those that are unlocked at the moment.
    pub open: Vec<String>,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn from_hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let mut out = [0; N];
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}
