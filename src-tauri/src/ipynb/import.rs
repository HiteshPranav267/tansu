//! `.ipynb` → a `.tansu` bundle.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::{map_targets, text_of};
use crate::assets::{percent_decode, save_bytes};
use crate::base64::decode as base64_decode;
use crate::clock::now_iso;
use crate::engines::kernel_run::data_output;
use crate::engines::outputs::{self, CellResult, Output};
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::notebook::{meta, serialize, Cell, Document};

/// Fill `bundle` (a new, empty folder) from the notebook in `json`.
pub fn import(json: &str, bundle: &Path, name: &str, workspace: &str) -> AppResult<()> {
    let nb: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| AppError::Other(format!("not a Jupyter notebook: {e}")))?;
    if nb["nbformat"].as_u64() != Some(4) {
        return Err(AppError::Other(
            "only notebook format 4 can be read; open it in Jupyter and save it again".into(),
        ));
    }
    let cells = nb["cells"]
        .as_array()
        .ok_or_else(|| AppError::Other("the notebook has no cells".into()))?;
    let lang = language(&nb["metadata"]);

    let mut doc = Document {
        bom: false,
        crlf: false,
        front_matter: Some(format!(
            "---\ntitle: {}\ntags: []\nworkspace: {workspace}\n---\n",
            serde_json::to_string(name)?
        )),
        cells: Vec::new(),
    };
    let seed = u32::from_str_radix(&meta::new_id()[3..], 16).unwrap_or(0) as usize;
    for (i, cell) in cells.iter().enumerate() {
        let source = text_of(&cell["source"]).replace("\r\n", "\n");
        match cell["cell_type"].as_str() {
            Some("code") => {
                // `%%bash` on the first line is its own kind of cell here.
                let (lang, source) = match source.split_once('\n') {
                    Some(("%%bash" | "%%sh", rest)) => ("bash".to_string(), rest.to_string()),
                    _ => (lang.clone(), source),
                };
                let id = format!("c-{:04x}", (seed + i) & 0xffff);
                save_outputs(cell, bundle, &id, &lang)?;
                doc.cells.push(Cell::Code {
                    lang,
                    id,
                    attrs: Vec::new(),
                    source: source.trim_end_matches('\n').to_string(),
                    raw: None,
                });
            }
            kind => {
                let source = attachments(&source, &cell["attachments"], bundle)?;
                let source = source.trim_matches('\n');
                if source.trim().is_empty() {
                    continue;
                }
                let raw = kind == Some("raw");
                doc.cells.push(Cell::Text {
                    sep: None,
                    lead: None,
                    source: if raw {
                        format!("````text\n{source}\n````")
                    } else {
                        source.to_string()
                    },
                    trail: None,
                });
            }
        }
    }
    write_atomic(&bundle.join("notebook.md"), serialize(&doc).as_bytes())?;
    meta::touch(bundle, Some(name), false)?;
    Ok(())
}

fn language(metadata: &Value) -> String {
    let name = metadata["language_info"]["name"]
        .as_str()
        .or_else(|| metadata["kernelspec"]["language"].as_str())
        .unwrap_or("python")
        .to_lowercase();
    match name.as_str() {
        "c++" | "c++11" | "c++14" | "c++17" | "c++20" => "cpp".into(),
        "ipython" | "python3" => "python".into(),
        other => other.split_whitespace().next().unwrap_or("python").into(),
    }
}

/// Images pasted into a Markdown cell live inside the JSON; give them files.
fn attachments(source: &str, list: &Value, bundle: &Path) -> AppResult<String> {
    let Some(list) = list.as_object() else {
        return Ok(source.to_string());
    };
    let mut saved: HashMap<&str, String> = HashMap::new();
    for (name, by_mime) in list {
        let data = by_mime.as_object().and_then(|m| {
            m.iter().find_map(|(mime, v)| {
                let text = text_of(v);
                if mime == "image/svg+xml" && text.trim_start().starts_with('<') {
                    Some(text.into_bytes())
                } else {
                    base64_decode(&text)
                }
            })
        });
        if let Some(bytes) = data {
            saved.insert(name, save_bytes(&bundle.join("assets"), name, &bytes)?);
        }
    }
    Ok(map_targets(source, |t| {
        let name = percent_decode(t.strip_prefix("attachment:")?);
        Some(saved.get(name.as_str())?.replace(' ', "%20"))
    }))
}

fn save_outputs(cell: &Value, bundle: &Path, id: &str, lang: &str) -> AppResult<()> {
    let mut files = 0;
    let mut outs = Vec::new();
    for o in cell["outputs"].as_array().into_iter().flatten() {
        let out = match o["output_type"].as_str() {
            Some("stream") => Some(Output::Stream {
                name: o["name"].as_str().unwrap_or("stdout").into(),
                text: text_of(&o["text"]),
            }),
            Some("error") => Some(Output::Error {
                ename: o["ename"].as_str().unwrap_or("Error").into(),
                evalue: o["evalue"].as_str().unwrap_or_default().into(),
                traceback: o["traceback"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l.as_str().map(String::from))
                    .collect(),
            }),
            Some("display_data" | "execute_result") => {
                data_output(&o["data"], bundle, id, &mut files)
            }
            _ => None,
        };
        outs.extend(out);
    }
    if outs.is_empty() {
        return Ok(());
    }
    let failed = outs.iter().any(|o| matches!(o, Output::Error { .. }));
    let when = cell["metadata"]["execution"]["iopub.execute_input"]
        .as_str()
        .map_or_else(now_iso, String::from);
    outputs::write(
        bundle,
        &CellResult {
            cell_id: id.into(),
            engine: lang.into(),
            executed_at: when,
            duration_ms: 0,
            status: if failed { "error" } else { "ok" }.into(),
            execution_count: cell["execution_count"].as_u64(),
            commands: Vec::new(),
            outputs: outs,
        },
    )?;
    Ok(())
}
