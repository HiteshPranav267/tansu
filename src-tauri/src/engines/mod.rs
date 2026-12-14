//! Engine plugin system (SPEC 4a). Every runnable cell goes through here:
//! the fence language picks a manifest, the manifest picks a runner.

pub mod detect;
pub mod jupyter;
pub mod kernel_run;
pub mod manifest;
pub mod outputs;
pub mod process;
pub mod subprocess;
pub mod tool_path;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;

use detect::Detection;
use jupyter::Kernel;
use manifest::{Kind, Manifest};
use outputs::{CellResult, Output};
use subprocess::RunControl;

/// Live state: what's installed, what's running, which kernels are up.
#[derive(Default)]
pub struct Engines {
    detections: Mutex<HashMap<String, Detection>>,
    runs: Mutex<HashMap<String, Arc<RunControl>>>,
    kernels: Mutex<HashMap<String, Arc<Kernel>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the frontend needs to know about the engine for one fence.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub found: bool,
    pub install_hint: Option<String>,
    /// The command lines that will run (placeholders not filled in).
    pub commands: Vec<String>,
    /// Other engines that could handle this fence if installed.
    pub alternatives: Vec<String>,
    /// Show this engine's text output in the log viewer.
    pub log: bool,
    /// The engine whose kernel runs this one (`python` for sympy cells).
    pub kernel_id: String,
    /// Only runs on a click, never because a parameter changed.
    pub manual: bool,
}

#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub bundle: &'a Path,
    pub notebook: &'a str,
    pub cell_id: &'a str,
    pub source: &'a str,
    pub attrs: &'a [(String, String)],
    /// Notebook parameters as (name, value written for the tool).
    pub params: &'a [(String, String)],
    pub data_dir: &'a Path,
}

/// Events sent to the frontend while a cell runs.
pub enum Event {
    Output(Output),
    Clear,
    Kernel {
        key: String,
        state: &'static str,
        label: String,
    },
}

pub fn kernel_key(notebook: &str, engine: &str) -> String {
    format!("{notebook}|{engine}")
}

impl Engines {
    pub fn detection(&self, m: &Manifest, refresh: bool) -> Detection {
        if !refresh {
            if let Some(d) = lock(&self.detections).get(&m.id) {
                return d.clone();
            }
        }
        let d = detect::detect(m);
        lock(&self.detections).insert(m.id.clone(), d.clone());
        d
    }

    /// The best installed engine for `lang`, or the best one to install.
    pub fn choose(&self, all: &[Manifest], lang: &str) -> Option<(Manifest, Choice)> {
        let lang = lang.to_lowercase();
        let mut candidates: Vec<&Manifest> = all
            .iter()
            .filter(|m| m.fences.iter().any(|f| f.eq_ignore_ascii_case(&lang)))
            .collect();
        // Vault manifests first, then by priority.
        candidates.sort_by_key(|m| (m.source != "vault", -m.priority));
        let first = (*candidates.first()?).clone();
        let picked = candidates
            .iter()
            .find(|m| self.detection(m, false).found)
            .map(|m| (*m).clone());
        let (m, found) = match picked {
            Some(m) => (m, true),
            None => (first, false),
        };
        let choice = Choice {
            id: m.id.clone(),
            name: m.name.clone(),
            kind: m.kind,
            found,
            install_hint: m.install_hint.clone(),
            commands: match m.kind {
                Kind::Jupyter => vec![format!(
                    "Jupyter kernel `{}`",
                    m.kernel.as_deref().unwrap_or("?")
                )],
                _ => m.lines(),
            },
            alternatives: candidates
                .iter()
                .filter(|c| c.id != m.id)
                .map(|c| c.name.clone())
                .collect(),
            log: m
                .outputs
                .iter()
                .any(|o| o.kind == "log" && o.glob.is_none()),
            kernel_id: m.share.clone().unwrap_or_else(|| m.id.clone()),
            manual: m.manual,
        };
        Some((m, choice))
    }

    pub fn run(&self, m: &Manifest, req: &Request, emit: &(dyn Fn(Event) + Sync)) -> CellResult {
        let started = Instant::now();
        let executed_at = crate::clock::now_iso();
        let mut result = CellResult {
            cell_id: req.cell_id.to_string(),
            engine: m.id.clone(),
            executed_at,
            duration_ms: 0,
            status: "ok".into(),
            execution_count: None,
            commands: vec![],
            outputs: vec![],
        };
        if let Err(e) = outputs::begin(req.bundle, req.cell_id) {
            result.status = "error".into();
            result.outputs.push(err_output(
                "EngineError",
                &format!("could not prepare outputs/: {e}"),
            ));
            return result;
        }
        let source = m.prepare(req.source, req.params);
        let req = &Request {
            source: &source,
            ..*req
        };
        match m.kind {
            Kind::Jupyter => self.run_kernel(m, req, emit, &mut result),
            Kind::Subprocess => self.run_subprocess(m, req, emit, &mut result),
            Kind::Builtin => result.outputs.push(err_output(
                "EngineError",
                "built-in engines render in the app",
            )),
        }
        result.duration_ms = started.elapsed().as_millis() as u64;
        result
    }

    fn run_subprocess(
        &self,
        m: &Manifest,
        req: &Request,
        emit: &(dyn Fn(Event) + Sync),
        result: &mut CellResult,
    ) {
        let control = Arc::new(RunControl::default());
        let run_key = format!("{}#{}", req.notebook, req.cell_id);
        lock(&self.runs).insert(run_key.clone(), control.clone());
        let scratch = scratch_dir(req.data_dir, req.notebook, req.cell_id);
        let forward = |o: Output| emit(Event::Output(o));
        let ctx = subprocess::RunCtx {
            bundle: req.bundle,
            cell_id: req.cell_id,
            source: req.source,
            attrs: req.attrs,
            params: req.params,
            scratch,
            control,
            emit: &forward,
        };
        let outcome = subprocess::run(m, &ctx);
        lock(&self.runs).remove(&run_key);
        result.status = outcome.status;
        result.commands = outcome.commands;
        result.outputs = outcome.outputs;
    }

    /// Stop a running cell: kill its process, or interrupt its kernel.
    pub fn interrupt(&self, notebook: &str, cell_id: &str, engine: Option<&str>) {
        if let Some(c) = lock(&self.runs).get(&format!("{notebook}#{cell_id}")) {
            c.interrupt();
        }
        if let Some(engine) = engine {
            if let Some(k) = lock(&self.kernels).get(&kernel_key(notebook, engine)) {
                let _ = k.interrupt();
            }
        }
    }

    /// Shut down one kernel (restart = shut down; the next run starts a fresh one).
    pub fn shutdown_kernel(&self, key: &str) -> bool {
        let k = lock(&self.kernels).remove(key);
        if let Some(k) = &k {
            k.shutdown();
        }
        k.is_some()
    }

    /// Shut down kernels of a notebook, or of every notebook inside a folder.
    pub fn shutdown_under(&self, path: &str) {
        let folder = format!("{path}/");
        let keys: Vec<String> = lock(&self.kernels)
            .keys()
            .filter(|k| {
                let nb = k.split('|').next().unwrap_or_default();
                nb == path || nb.starts_with(&folder)
            })
            .cloned()
            .collect();
        for k in keys {
            self.shutdown_kernel(&k);
        }
    }

    pub fn shutdown_all(&self) {
        let all: Vec<_> = lock(&self.kernels).drain().map(|(_, k)| k).collect();
        for k in all {
            k.shutdown();
        }
        for c in lock(&self.runs).values() {
            c.interrupt();
        }
    }

    /// Kernels running for one notebook: (engine id, label).
    pub fn kernels_of(&self, notebook: &str) -> Vec<(String, String)> {
        let prefix = format!("{notebook}|");
        lock(&self.kernels)
            .iter()
            .filter(|(k, v)| k.starts_with(&prefix) && v.alive())
            .map(|(k, v)| (k[prefix.len()..].to_string(), v.label.clone()))
            .collect()
    }
}

pub fn err_output(ename: &str, evalue: &str) -> Output {
    Output::Error {
        ename: ename.into(),
        evalue: evalue.into(),
        traceback: vec![],
    }
}

/// `<app data>/run/<hash of notebook>/<cell>`: temp files for subprocess runs.
pub fn scratch_dir(data_dir: &Path, notebook: &str, cell_id: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    notebook.hash(&mut h);
    data_dir
        .join("run")
        .join(format!("{:012x}", h.finish() & 0xffff_ffff_ffff))
        .join(outputs::safe_id(cell_id))
}
