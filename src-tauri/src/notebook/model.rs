use serde::{Deserialize, Serialize};

/// A parsed `notebook.md` (or plain `.md` file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// File started with a UTF-8 byte-order mark.
    #[serde(default)]
    pub bom: bool,
    /// File used Windows line endings everywhere; cells use `\n` internally.
    #[serde(default)]
    pub crlf: bool,
    /// The raw front matter block, including both `---` lines.
    #[serde(default)]
    pub front_matter: Option<String>,
    pub cells: Vec<Cell>,
}

/// One cell. `#[serde(tag = "kind")]` gives JSON like `{ "kind": "text", ... }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Cell {
    /// Markdown between code cells.
    #[serde(rename_all = "camelCase")]
    Text {
        /// The raw `+++` line written before this cell, if any.
        #[serde(default)]
        sep: Option<String>,
        /// Blank lines before the content (kept so we never reformat).
        #[serde(default)]
        lead: Option<String>,
        /// What the user edits.
        source: String,
        /// Line ending and blank lines after the content.
        #[serde(default)]
        trail: Option<String>,
    },
    /// A fenced block with a language and an id: ```` ```python {#c-7f3a} ````.
    #[serde(rename_all = "camelCase")]
    Code {
        lang: String,
        id: String,
        /// Extra `key=value` attributes, in order. A bare word has an empty value.
        #[serde(default)]
        attrs: Vec<(String, String)>,
        source: String,
        /// The exact text this cell was parsed from.
        #[serde(default)]
        raw: Option<RawFence>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawFence {
    /// Opening fence line, with its line ending.
    pub open: String,
    /// Everything between the fences, exactly.
    pub body: String,
    /// Closing fence line with its line ending ("" if the file ended first).
    pub close: String,
}

/// Split a text segment into (blank lines before, content, line end + blank lines after).
/// `lead + source + trail == raw` always holds.
pub fn split_blank_edges(raw: &str) -> (String, String, String) {
    let lines: Vec<&str> = raw.split_inclusive('\n').collect();
    let is_blank = |l: &&str| l.trim().is_empty();

    let Some(first) = lines.iter().position(|l| !is_blank(l)) else {
        return (raw.to_string(), String::new(), String::new());
    };
    let last = lines.iter().rposition(|l| !is_blank(l)).unwrap_or(first);

    let lead: String = lines[..first].concat();
    let mut source: String = lines[first..=last].concat();
    let mut trail = String::new();
    if source.ends_with('\n') {
        source.pop();
        trail.push('\n');
    }
    trail.push_str(&lines[last + 1..].concat());
    (lead, source, trail)
}
