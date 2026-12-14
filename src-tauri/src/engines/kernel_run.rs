//! Running a cell on a Jupyter kernel: start the kernel on first use, then
//! turn bridge events into outputs (images are saved as files).

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::jupyter::{self, Kernel};
use super::manifest::Manifest;
use super::outputs::{self, CellResult, Output};
use super::{err_output, kernel_key, lock, Engines, Event, Request};

/// Python helpers for sympy / plot / schemdraw cells (`import tansu_helpers`).
const HELPERS: &str = include_str!("tansu_helpers.py");

impl Engines {
    fn kernel_for(
        &self,
        m: &Manifest,
        req: &Request,
        emit: &(dyn Fn(Event) + Sync),
    ) -> Result<Arc<Kernel>, String> {
        let key = kernel_key(req.notebook, &m.id);
        if let Some(k) = lock(&self.kernels).get(&key) {
            if k.alive() {
                return Ok(k.clone());
            }
        }
        emit(Event::Kernel {
            key: key.clone(),
            state: "starting",
            label: m.name.clone(),
        });
        let bridge = req.data_dir.join("engines").join("tansu_bridge.py");
        std::fs::create_dir_all(bridge.parent().unwrap_or(req.data_dir))
            .map_err(|e| e.to_string())?;
        crate::fsutil::write_atomic(&bridge, jupyter::BRIDGE.as_bytes())
            .map_err(|e| e.to_string())?;
        crate::fsutil::write_atomic(
            &bridge.with_file_name("tansu_helpers.py"),
            HELPERS.as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        match Kernel::start(m, &bridge, req.bundle) {
            Ok(k) => {
                let k = Arc::new(k);
                lock(&self.kernels).insert(key, k.clone());
                Ok(k)
            }
            Err(e) => {
                emit(Event::Kernel {
                    key,
                    state: "dead",
                    label: m.name.clone(),
                });
                Err(e)
            }
        }
    }

    pub(super) fn run_kernel(
        &self,
        m: &Manifest,
        req: &Request,
        emit: &(dyn Fn(Event) + Sync),
        result: &mut CellResult,
    ) {
        let key = kernel_key(req.notebook, &m.id);
        result.commands = vec![format!(
            "Jupyter kernel `{}`",
            m.kernel.as_deref().unwrap_or("?")
        )];
        let kernel = match self.kernel_for(m, req, emit) {
            Ok(k) => k,
            Err(e) => {
                result.status = "error".into();
                result.outputs.push(err_output("KernelError", &e));
                return;
            }
        };
        emit(Event::Kernel {
            key: key.clone(),
            state: "busy",
            label: kernel.label.clone(),
        });
        let mut n_files = 0;
        let mut outs: Vec<Output> = Vec::new();
        // Notebook parameters first, silently: `R = 22000.0`.
        if let Some(code) = m.param_code(req.params) {
            let set = kernel.execute_opts(&code, true, |v| {
                if v["ev"] == "error" {
                    outs.push(err_output(
                        "ParameterError",
                        v["evalue"].as_str().unwrap_or_default(),
                    ));
                }
            });
            if let Err(e) = set {
                outs.push(err_output("KernelDied", &e));
            }
        }
        let run = kernel.execute(req.source, |v| match v["ev"].as_str().unwrap_or_default() {
            "count" => result.execution_count = v["count"].as_u64(),
            "clear" => {
                outs.clear();
                emit(Event::Clear);
            }
            "error" => {
                result.status = "error".into();
                let o = Output::Error {
                    ename: v["ename"].as_str().unwrap_or_default().into(),
                    evalue: v["evalue"].as_str().unwrap_or_default().into(),
                    traceback: v["traceback"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                emit(Event::Output(o.clone()));
                outs.push(o);
            }
            "stream" => {
                let o = Output::Stream {
                    name: v["name"].as_str().unwrap_or("stdout").into(),
                    text: v["text"].as_str().unwrap_or_default().into(),
                };
                emit(Event::Output(o.clone()));
                push_merged(&mut outs, o);
            }
            "data" => {
                if let Some(o) = data_output(&v["data"], req.bundle, req.cell_id, &mut n_files) {
                    emit(Event::Output(o.clone()));
                    outs.push(o);
                }
            }
            _ => {}
        });
        if let Err(e) = run {
            result.status = "error".into();
            outs.push(err_output("KernelDied", &e));
            lock(&self.kernels).remove(&key);
            emit(Event::Kernel {
                key,
                state: "dead",
                label: kernel.label.clone(),
            });
        } else {
            emit(Event::Kernel {
                key,
                state: "idle",
                label: kernel.label.clone(),
            });
        }
        result.outputs = outs;
    }
}

fn push_merged(outs: &mut Vec<Output>, o: Output) {
    if let (Some(Output::Stream { name: n, text: t }), Output::Stream { name, text }) =
        (outs.last_mut(), &o)
    {
        if n == name {
            t.push_str(text);
            return;
        }
    }
    outs.push(o);
}

/// Pick the richest MIME type a kernel sent; images become files.
pub fn data_output(data: &Value, bundle: &Path, cell_id: &str, n: &mut usize) -> Option<Output> {
    let s = |k: &str| {
        data.get(k)
            .and_then(|v| v.as_str().map(String::from).or_else(|| join_lines(v)))
    };
    // Schematics: SVG drawn in the ink colour, recoloured by the theme.
    if let Some(svg) = s("application/vnd.tansu.schematic+svg") {
        *n += 1;
        let path = outputs::save_file(bundle, cell_id, *n, "svg", svg.as_bytes()).ok()?;
        return Some(Output::File {
            kind: "schematic".into(),
            path,
        });
    }
    // A data file the helper saved in `assets/` (a captured waveform): show it
    // with the viewer for its kind.
    if let Some(f) = data.get("application/vnd.tansu.file+json") {
        let f: Value = match f {
            Value::String(t) => serde_json::from_str(t).ok()?,
            v => v.clone(),
        };
        let (kind, path) = (f["kind"].as_str()?, f["path"].as_str()?);
        let name = path.strip_prefix("assets/")?;
        if name.contains(['/', '\\', ':']) || !bundle.join("assets").join(name).is_file() {
            return None;
        }
        return Some(Output::File {
            kind: kind.into(),
            path: path.into(),
        });
    }
    if let Some(b64) = s("image/png") {
        let bytes = jupyter::base64_decode(&b64)?;
        *n += 1;
        let path = outputs::save_file(bundle, cell_id, *n, "png", &bytes).ok()?;
        return Some(Output::Image {
            path,
            mime: "image/png".into(),
        });
    }
    // Kernels rarely send JPEG, but imported notebooks contain it.
    if let Some(b64) = s("image/jpeg") {
        let bytes = jupyter::base64_decode(&b64)?;
        *n += 1;
        let path = outputs::save_file(bundle, cell_id, *n, "jpg", &bytes).ok()?;
        return Some(Output::Image {
            path,
            mime: "image/jpeg".into(),
        });
    }
    if let Some(svg) = s("image/svg+xml") {
        *n += 1;
        let path = outputs::save_file(bundle, cell_id, *n, "svg", svg.as_bytes()).ok()?;
        return Some(Output::Image {
            path,
            mime: "image/svg+xml".into(),
        });
    }
    if let Some(html) = s("text/html") {
        return Some(Output::Html { html });
    }
    if let Some(latex) = s("text/latex") {
        return Some(Output::Latex { latex });
    }
    s("text/plain").map(|text| Output::Text { text })
}

/// Some kernels send multi-line values as a list of strings.
fn join_lines(v: &Value) -> Option<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
}
