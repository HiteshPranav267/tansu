//! Everything about the vault folder: finding notebooks, building the tree,
//! and keeping every path the frontend sends us inside the vault.

pub mod paths;
pub mod tree;

pub use paths::resolve_in_vault;
pub use tree::{scan_vault, VaultTree};

/// Folder suffix that marks a notebook bundle.
pub const NOTEBOOK_EXT: &str = ".tansu";
