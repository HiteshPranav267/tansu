//! The `.tansu` notebook format: `notebook.md` ⇄ a list of cells.
//!
//! Golden rule: parse → serialize gives back the *exact* same text. Every cell
//! keeps the raw text it came from, and only cells the user changed are re-written.

mod front;
pub mod meta;
mod model;
mod parse;
mod serialize;

#[cfg(test)]
mod tests;

pub use front::FrontInfo;
pub use model::{Cell, Document};
pub use parse::{parse_markdown_file, parse_notebook};
pub use serialize::serialize;
