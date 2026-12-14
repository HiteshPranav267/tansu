//! Jupyter notebooks (`.ipynb`, format 4) in and out.
//!
//! Importing keeps cells, saved outputs and pasted images. Exporting is best
//! effort: cells only Tansu understands become a fenced block in Markdown.

mod export;
mod import;

#[cfg(test)]
mod tests;

pub use export::export;
pub use import::import;

use serde_json::Value;

/// nbformat writes long text as either one string or a list of lines.
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// Replace the target of every Markdown link or image, `](target)`.
/// `f` returns the new target, or `None` to leave it alone.
fn map_targets(text: &str, mut f: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        let (before, after) = rest.split_at(i + 2);
        out.push_str(before);
        let Some(end) = after.find([')', '\n']) else {
            rest = after;
            break;
        };
        match f(&after[..end]) {
            Some(new) => out.push_str(&new),
            None => out.push_str(&after[..end]),
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}
