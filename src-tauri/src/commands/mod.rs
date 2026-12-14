//! Typed commands: the only way the frontend can touch the disk.

pub mod analysis;
pub mod app;
pub mod assets;
pub mod engines;
#[cfg(feature = "desktop")]
pub mod export;
pub mod files;
pub mod guard;
#[cfg(feature = "desktop")]
pub mod ipynb;
pub mod lab;
pub mod notebook;
pub mod parsers;
pub mod review;
pub mod search;
#[cfg(feature = "desktop")]
pub mod serial;
pub mod sync;
pub mod vault;
pub mod work;
