//! `Document` → text. Unchanged cells are written from their raw text, so a
//! file that was only opened comes back byte-for-byte identical.

use super::model::{Cell, Document, RawFence};
use super::parse::{closes, open_fence, parse_header, Fence, Header};

pub fn serialize(doc: &Document) -> String {
    let mut out = String::new();
    if let Some(fm) = &doc.front_matter {
        out.push_str(fm);
    }

    let mut prev_is_text = false;
    for (i, cell) in doc.cells.iter().enumerate() {
        let is_last = i + 1 == doc.cells.len();
        match cell {
            Cell::Text {
                sep,
                lead,
                source,
                trail,
            } => {
                match sep {
                    Some(sep) => {
                        start_line(&mut out);
                        out.push_str(sep);
                    }
                    None if prev_is_text => {
                        start_line(&mut out);
                        out.push_str("+++\n");
                    }
                    None => {}
                }
                let lead = lead
                    .clone()
                    .unwrap_or_else(|| if out.is_empty() { "" } else { "\n" }.into());
                let trail = trail
                    .clone()
                    .unwrap_or_else(|| if is_last { "\n" } else { "\n\n" }.into());
                out.push_str(&lead);
                out.push_str(source);
                out.push_str(&trail);
                prev_is_text = true;
            }
            Cell::Code {
                lang,
                id,
                attrs,
                source,
                raw,
            } => {
                start_line(&mut out);
                write_code(&mut out, lang, id, attrs, source, raw.as_ref());
                prev_is_text = false;
            }
        }
    }

    let out = if doc.crlf {
        out.replace('\n', "\r\n")
    } else {
        out
    };
    if doc.bom {
        format!("\u{feff}{out}")
    } else {
        out
    }
}

/// Make sure the next thing starts on a fresh line.
fn start_line(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

fn write_code(
    out: &mut String,
    lang: &str,
    id: &str,
    attrs: &[(String, String)],
    source: &str,
    raw: Option<&RawFence>,
) {
    let wanted = Header {
        lang: lang.to_string(),
        id: id.to_string(),
        attrs: attrs.to_vec(),
    };

    // Re-use the original opening line if it still says the same thing and
    // nothing in the (possibly edited) body would close it early.
    let raw_fence = raw.and_then(|r| {
        let fence = open_fence(&r.open)?;
        let same = parse_header(&fence.info).as_ref() == Some(&wanted);
        let safe = !source.split('\n').any(|l| closes(l, &fence));
        (same && safe).then_some((r, fence))
    });

    match raw_fence {
        Some((r, fence)) => {
            out.push_str(&r.open);
            let body_same = r.body.strip_suffix('\n').unwrap_or(&r.body) == source;
            if body_same {
                out.push_str(&r.body);
                out.push_str(&r.close);
            } else {
                push_body(out, source);
                if r.close.is_empty() {
                    push_close(out, &fence);
                } else {
                    out.push_str(&r.close);
                }
            }
        }
        None => {
            let fence = Fence {
                ch: '`',
                len: fence_len(source),
                info: String::new(),
            };
            out.push_str(&"`".repeat(fence.len));
            out.push_str(&header_text(&wanted));
            out.push('\n');
            push_body(out, source);
            push_close(out, &fence);
        }
    }
}

fn push_body(out: &mut String, source: &str) {
    if !source.is_empty() {
        out.push_str(source);
        out.push('\n');
    }
}

fn push_close(out: &mut String, fence: &Fence) {
    out.push_str(&fence.ch.to_string().repeat(fence.len));
    out.push('\n');
}

/// One more backtick than the longest run that starts a line in the body.
fn fence_len(source: &str) -> usize {
    let longest = source
        .lines()
        .map(|l| l.trim_start().chars().take_while(|c| *c == '`').count())
        .max()
        .unwrap_or(0);
    (longest + 1).max(3)
}

fn header_text(h: &Header) -> String {
    let mut s = format!("{} {{#{}", h.lang, h.id);
    for (k, v) in &h.attrs {
        s.push(' ');
        s.push_str(k);
        if !v.is_empty() {
            s.push('=');
            if v.contains(char::is_whitespace) || v.contains('}') {
                s.push_str(&format!("\"{v}\""));
            } else {
                s.push_str(v);
            }
        }
    }
    s.push('}');
    s
}
