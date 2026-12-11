//! A small BibTeX reader for the vault's `references.bib`: enough to show
//! `[@key]` citations and print a bibliography. Typst reads the same file
//! itself when exporting a PDF.

use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub key: String,
    /// `article`, `inproceedings`, `book` …
    pub kind: String,
    /// Lower-case field names → values with braces removed.
    pub fields: BTreeMap<String, String>,
}

/// Parse every `@type{key, field = {value}, …}` entry. Comments, `@string`
/// and broken entries are skipped.
pub fn parse(text: &str) -> Vec<Reference> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(at) = text[i..].find('@') {
        i += at + 1;
        let kind: String = text[i..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        i += kind.len();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || (b[i] != b'{' && b[i] != b'(') {
            continue;
        }
        let Some(end) = matching(b, i) else { break };
        let kind = kind.to_lowercase();
        if !matches!(kind.as_str(), "string" | "comment" | "preamble") {
            if let Some(r) = entry(&kind, &text[i + 1..end]) {
                out.push(r);
            }
        }
        i = end + 1;
    }
    out
}

/// Index of the bracket that closes the one at `open`.
fn matching(b: &[u8], open: usize) -> Option<usize> {
    let (o, c) = if b[open] == b'{' {
        (b'{', b'}')
    } else {
        (b'(', b')')
    };
    let mut depth = 0;
    let mut in_quote = false;
    for (j, &ch) in b.iter().enumerate().skip(open) {
        match ch {
            b'"' if depth == 1 => in_quote = !in_quote,
            x if x == o && !in_quote => depth += 1,
            x if x == c && !in_quote => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

fn entry(kind: &str, body: &str) -> Option<Reference> {
    let comma = body.find(',')?;
    let key = body[..comma].trim().to_string();
    if key.is_empty() {
        return None;
    }
    let mut fields = BTreeMap::new();
    let rest = &body[comma + 1..];
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let Some(eq) = rest[i..].find('=') else { break };
        let name = rest[i..i + eq]
            .trim()
            .trim_start_matches(',')
            .trim()
            .to_lowercase();
        i += eq + 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let (value, next) = match b[i] {
            b'{' => {
                let end = matching(b, i)?;
                (rest[i + 1..end].to_string(), end + 1)
            }
            b'"' => {
                let end = rest[i + 1..].find('"').map(|e| e + i + 1)?;
                (rest[i + 1..end].to_string(), end + 1)
            }
            _ => {
                let end = rest[i..].find(',').map(|e| e + i).unwrap_or(b.len());
                (rest[i..end].trim().to_string(), end)
            }
        };
        if !name.is_empty() {
            fields.insert(name, clean(&value));
        }
        i = next;
        while i < b.len() && (b[i] == b',' || b[i].is_ascii_whitespace()) {
            i += 1;
        }
    }
    Some(Reference {
        key,
        kind: kind.into(),
        fields,
    })
}

/// Drop braces, undo LaTeX escapes and squash whitespace:
/// `{CMOS} {VLSI}  Design \& Test` → `CMOS VLSI Design & Test`.
fn clean(v: &str) -> String {
    let mut s = v.replace(['{', '}'], "");
    for (from, to) in [
        ("\\&", "&"),
        ("\\%", "%"),
        ("\\_", "_"),
        ("\\$", "$"),
        ("\\#", "#"),
        ("---", "—"),
        ("--", "–"),
        ("~", " "),
    ] {
        s = s.replace(from, to);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_entries() {
        let text = r#"
% a comment
@string{ieee = "IEEE"}
@book{weste2010,
  author    = {Neil H. E. Weste and David Money Harris},
  title     = {{CMOS} {VLSI} Design: A Circuits and Systems Perspective},
  publisher = "Addison-Wesley",
  year      = 2010,
}
@article{ bhasker09 , title = {Static Timing \& Analysis -- Notes}, year = {2009}}
@misc{broken
"#;
        let r = parse(text);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].key, "weste2010");
        assert_eq!(r[0].kind, "book");
        assert_eq!(
            r[0].fields["title"],
            "CMOS VLSI Design: A Circuits and Systems Perspective"
        );
        assert_eq!(r[0].fields["publisher"], "Addison-Wesley");
        assert_eq!(r[1].fields["title"], "Static Timing & Analysis – Notes");
        assert_eq!(r[0].fields["year"], "2010");
        assert_eq!(r[1].key, "bhasker09");
        assert_eq!(r[1].fields["year"], "2009");
    }
}
