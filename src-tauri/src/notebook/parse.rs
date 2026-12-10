//! Text → `Document`.

use super::model::{split_blank_edges, Cell, Document, RawFence};

/// An opening code fence: ```` ```python {#c-1 top=tb} ````.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fence {
    pub ch: char,
    pub len: usize,
    pub info: String,
}

/// The cell header inside a fence's info string.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Header {
    pub lang: String,
    pub id: String,
    pub attrs: Vec<(String, String)>,
}

/// Parse a full `notebook.md`.
pub fn parse_notebook(text: &str) -> Document {
    let (bom, crlf, text) = normalise(text);
    let (front_matter, body) = split_front_matter(&text);
    Document {
        bom,
        crlf,
        front_matter,
        cells: parse_cells(body),
    }
}

/// Parse a plain `.md` file: front matter (if any) + one text cell, never split.
pub fn parse_markdown_file(text: &str) -> Document {
    let (bom, crlf, text) = normalise(text);
    let (front_matter, body) = split_front_matter(&text);
    let mut cells = Vec::new();
    if !body.is_empty() || front_matter.is_none() {
        cells.push(text_cell(None, body));
    }
    Document {
        bom,
        crlf,
        front_matter,
        cells,
    }
}

/// Strip a BOM and turn CRLF into LF when the *whole* file uses CRLF.
fn normalise(text: &str) -> (bool, bool, String) {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let crlf = text.contains("\r\n") && !text.replace("\r\n", "").contains('\n');
    let text = if crlf {
        text.replace("\r\n", "\n")
    } else {
        text.to_string()
    };
    (bom, crlf, text)
}

fn split_front_matter(text: &str) -> (Option<String>, &str) {
    if !text.starts_with("---\n") {
        return (None, text);
    }
    let mut offset = 4;
    for line in text[4..].split_inclusive('\n') {
        offset += line.len();
        let t = line.trim_end();
        if t == "---" || t == "..." {
            return (Some(text[..offset].to_string()), &text[offset..]);
        }
    }
    (None, text) // never closed: treat it all as body
}

fn parse_cells(body: &str) -> Vec<Cell> {
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let mut cells = Vec::new();
    let mut seg = String::new();
    let mut pending_sep: Option<String> = None;
    let mut plain_fence: Option<Fence> = None; // inside an ordinary ``` block in text
    let mut i = 0;

    // Close the current text segment and push it as a cell, if it carries anything.
    let flush = |cells: &mut Vec<Cell>, seg: &mut String, sep: &mut Option<String>| {
        if !seg.is_empty() || sep.is_some() {
            cells.push(text_cell(sep.take(), seg));
        }
        seg.clear();
    };

    while i < lines.len() {
        let line = lines[i];

        if let Some(f) = &plain_fence {
            if closes(line, f) {
                plain_fence = None;
            }
            seg.push_str(line);
            i += 1;
            continue;
        }

        if let Some(fence) = open_fence(line) {
            // A cell must start at column 0 and carry an id.
            if let (false, Some(h)) = (line.starts_with(' '), parse_header(&fence.info)) {
                flush(&mut cells, &mut seg, &mut pending_sep);
                let mut body_text = String::new();
                let mut close = String::new();
                let mut j = i + 1;
                while j < lines.len() {
                    if closes(lines[j], &fence) {
                        close = lines[j].to_string();
                        break;
                    }
                    body_text.push_str(lines[j]);
                    j += 1;
                }
                let source = body_text
                    .strip_suffix('\n')
                    .unwrap_or(&body_text)
                    .to_string();
                cells.push(Cell::Code {
                    lang: h.lang,
                    id: h.id,
                    attrs: h.attrs,
                    source,
                    raw: Some(RawFence {
                        open: line.to_string(),
                        body: body_text,
                        close,
                    }),
                });
                i = j + 1;
                continue;
            }
            plain_fence = Some(fence);
            seg.push_str(line);
            i += 1;
            continue;
        }

        if line.trim_end() == "+++" {
            flush(&mut cells, &mut seg, &mut pending_sep);
            pending_sep = Some(line.to_string());
            i += 1;
            continue;
        }

        seg.push_str(line);
        i += 1;
    }
    flush(&mut cells, &mut seg, &mut pending_sep);
    cells
}

fn text_cell(sep: Option<String>, raw: &str) -> Cell {
    let (lead, source, trail) = split_blank_edges(raw);
    Cell::Text {
        sep,
        lead: Some(lead),
        source,
        trail: Some(trail),
    }
}

/// A fence opener with up to 3 spaces of indent (CommonMark rules).
pub(super) fn open_fence(line: &str) -> Option<Fence> {
    let t = line.trim_end_matches(['\n', '\r']);
    let indent = t.len() - t.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let t = &t[indent..];
    let ch = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = t.chars().take_while(|c| *c == ch).count();
    if len < 3 {
        return None;
    }
    let info = t[len..].trim().to_string();
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some(Fence { ch, len, info })
}

/// Does `line` close `fence`? Same character, at least as long, nothing after.
pub(super) fn closes(line: &str, fence: &Fence) -> bool {
    let t = line.trim_end();
    let indent = t.len() - t.trim_start_matches(' ').len();
    if indent > 3 {
        return false;
    }
    let t = &t[indent..];
    let run = t.chars().take_while(|c| *c == fence.ch).count();
    run >= fence.len && run * fence.ch.len_utf8() == t.len()
}

/// `python {#c-7f3a top=tb_counter args="-g2012"}` → Header. Needs a language and `#id`.
pub(super) fn parse_header(info: &str) -> Option<Header> {
    let brace = info.find('{')?;
    let lang = info[..brace].trim();
    if lang.is_empty() || lang.contains(char::is_whitespace) {
        return None;
    }
    let inner = info[brace + 1..].trim_end().strip_suffix('}')?;

    let mut id = None;
    let mut attrs = Vec::new();
    for token in tokens(inner) {
        if let Some(rest) = token.strip_prefix('#') {
            if id.is_none() && !rest.is_empty() {
                id = Some(rest.to_string());
                continue;
            }
        }
        match token.split_once('=') {
            Some((k, v)) => attrs.push((k.to_string(), unquote(v))),
            None => attrs.push((token, String::new())),
        }
    }
    Some(Header {
        lang: lang.to_string(),
        id: id?,
        attrs,
    })
}

/// Split on whitespace, keeping `"quoted strings"` together.
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(v: &str) -> String {
    v.strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(v)
        .to_string()
}
