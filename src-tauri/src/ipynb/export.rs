//! A notebook → `.ipynb` (format 4.5).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::map_targets;
use crate::assets::percent_decode;
use crate::commands::export::base64;
use crate::engines::outputs::{load_all, safe_id, CellResult, Output};
use crate::notebook::{Cell, Document};
use crate::protocol::mime_for;
use crate::vault::resolve_in_vault;

/// `base` is the folder that holds `assets/` and `outputs/`.
pub fn export(doc: &Document, base: &Path) -> Value {
    let results = load_all(base);
    let mut ids = HashSet::new();
    let mut cells = Vec::new();
    for (i, cell) in doc.cells.iter().enumerate() {
        match cell {
            Cell::Text { source, .. } => {
                let (text, files) = attach(source, base);
                cells.push(markdown(unique(&mut ids, &format!("t-{i}")), &text, files));
            }
            Cell::Code {
                lang, id, source, ..
            } => {
                let result = results.get(id);
                let id = unique(&mut ids, &safe_id(id));
                match lang.as_str() {
                    "python" => cells.push(code(id, source, result, base)),
                    "bash" => cells.push(code(id, &format!("%%bash\n{source}"), result, base)),
                    // Jupyter can't run the others here: keep them readable.
                    _ => {
                        let fence = "`".repeat(longest_fence(source).max(2) + 1);
                        let mut text = format!("{fence}{lang}\n{source}\n{fence}");
                        let files = saved_as_markdown(result, base, &mut text);
                        cells.push(markdown(id, &text, files));
                    }
                }
            }
        }
    }
    json!({
        "cells": cells,
        "metadata": {
            "kernelspec": { "display_name": "Python 3", "language": "python", "name": "python3" },
            "language_info": { "name": "python" }
        },
        "nbformat": 4,
        "nbformat_minor": 5
    })
}

/// Cell ids must be unique and not empty in format 4.5.
fn unique(seen: &mut HashSet<String>, want: &str) -> String {
    let base = if want.is_empty() { "cell" } else { want };
    let mut id = base.to_string();
    let mut n = 1;
    while !seen.insert(id.clone()) {
        n += 1;
        id = format!("{base}-{n}");
    }
    id
}

fn longest_fence(source: &str) -> usize {
    source
        .lines()
        .map(|l| l.trim_start().chars().take_while(|c| *c == '`').count())
        .max()
        .unwrap_or(0)
}

/// Jupyter's own files store text as a list of lines, which diffs better.
fn lines(text: &str) -> Value {
    json!(text.split_inclusive('\n').collect::<Vec<_>>())
}

fn markdown(id: String, text: &str, files: Map<String, Value>) -> Value {
    let mut c = json!({ "cell_type": "markdown", "id": id, "metadata": {}, "source": lines(text) });
    if !files.is_empty() {
        c["attachments"] = Value::Object(files);
    }
    c
}

fn code(id: String, source: &str, result: Option<&CellResult>, base: &Path) -> Value {
    let count = result.and_then(|r| r.execution_count);
    let outs: Vec<Value> = result
        .iter()
        .flat_map(|r| &r.outputs)
        .filter_map(|o| output(o, count, base))
        .collect();
    json!({
        "cell_type": "code", "id": id, "metadata": {}, "execution_count": count,
        "source": lines(source), "outputs": outs
    })
}

fn output(o: &Output, count: Option<u64>, base: &Path) -> Option<Value> {
    let shown =
        |data: Value| json!({ "output_type": "display_data", "metadata": {}, "data": data });
    Some(match o {
        Output::Stream { name, text } => {
            let name = if name == "stderr" { "stderr" } else { "stdout" };
            json!({ "output_type": "stream", "name": name, "text": lines(text) })
        }
        Output::Text { text } => json!({
            "output_type": "execute_result", "metadata": {}, "execution_count": count,
            "data": { "text/plain": lines(text) }
        }),
        Output::Image { path, mime } => shown(Value::Object(image(base, path, mime)?)),
        Output::File { kind, path } if kind == "schematic" => {
            shown(Value::Object(image(base, path, "image/svg+xml")?))
        }
        Output::Html { html } => shown(json!({ "text/html": lines(html) })),
        Output::Latex { latex } => shown(json!({ "text/latex": lines(latex) })),
        Output::Error {
            ename,
            evalue,
            traceback,
        } => json!({
            "output_type": "error", "ename": ename, "evalue": evalue, "traceback": traceback
        }),
        Output::File { path, .. } => shown(json!({ "text/plain": [format!("[file: {path}]")] })),
    })
}

/// `{ "image/png": "<base64>" }`; SVG stays as text, as Jupyter does it.
fn image(base: &Path, rel: &str, mime: &str) -> Option<Map<String, Value>> {
    let bytes = fs::read(resolve_in_vault(base, rel).ok()?).ok()?;
    let value = if mime == "image/svg+xml" {
        lines(std::str::from_utf8(&bytes).ok()?)
    } else {
        json!(base64(&bytes))
    };
    Some(Map::from_iter([(mime.to_string(), value)]))
}

fn add_attachment(files: &mut Map<String, Value>, rel: &str, base: &Path) -> Option<String> {
    let mime = mime_for(rel);
    if !mime.starts_with("image/") {
        return None;
    }
    // Attachments are always base64, SVG included.
    let bytes = fs::read(resolve_in_vault(base, rel).ok()?).ok()?;
    let name = rel.rsplit('/').next()?.to_string();
    files.insert(name.clone(), json!({ mime: base64(&bytes) }));
    Some(format!("attachment:{}", name.replace(' ', "%20")))
}

fn attach(source: &str, base: &Path) -> (String, Map<String, Value>) {
    let mut files = Map::new();
    let text = map_targets(source, |t| {
        let rel = percent_decode(t.trim_start_matches("./"));
        rel.starts_with("assets/")
            .then(|| add_attachment(&mut files, &rel, base))?
    });
    (text, files)
}

/// Saved output of a cell Jupyter can't run, written under its source.
fn saved_as_markdown(
    result: Option<&CellResult>,
    base: &Path,
    text: &mut String,
) -> Map<String, Value> {
    let mut files = Map::new();
    for o in result.iter().flat_map(|r| &r.outputs) {
        let add = match o {
            Output::Stream { text: t, .. } | Output::Text { text: t } if !t.trim().is_empty() => {
                let fence = "`".repeat(longest_fence(t).max(2) + 1);
                format!("{fence}text\n{}\n{fence}", t.trim_end())
            }
            Output::Image { path, .. } => match add_attachment(&mut files, path, base) {
                Some(target) => format!("![output]({target})"),
                None => continue,
            },
            Output::File { kind, path } if kind == "schematic" => {
                match add_attachment(&mut files, path, base) {
                    Some(target) => format!("![output]({target})"),
                    None => continue,
                }
            }
            Output::Latex { latex } => latex.clone(),
            Output::Html { html } => html.clone(),
            Output::Error { ename, evalue, .. } => format!("**{ename}**: {evalue}"),
            Output::File { path, .. } => format!("*Output file: {path}*"),
            _ => continue,
        };
        text.push_str("\n\n");
        text.push_str(&add);
    }
    files
}
