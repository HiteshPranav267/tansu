//! Engine manifests: small TOML files that describe how to run a tool.
//! Built-in ones are compiled into the app; a vault can add or override
//! them in `<vault>/.tansu/engines/*.toml` (same `id` wins).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Subprocess,
    Jupyter,
    Builtin,
}

/// Where a subprocess runs: the notebook folder (so `assets/` resolves) or
/// the scratch output folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Cwd {
    #[default]
    Notebook,
    Out,
}

/// Where parameter lines go in a subprocess cell's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ParamAt {
    #[default]
    Top,
    /// SPICE: the first line of a netlist is its title.
    AfterFirstLine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputSpec {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub glob: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub fences: Vec<String>,
    pub kind: Kind,
    /// One command line. Use `steps` instead for compile-then-run.
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub steps: Vec<String>,
    /// Jupyter kernel name, e.g. `python3`.
    #[serde(default)]
    pub kernel: Option<String>,
    /// Jupyter only: code the kernel runs silently when it starts.
    #[serde(default)]
    pub startup: Option<String>,
    /// The Python that runs the Jupyter bridge.
    #[serde(default)]
    pub python: Option<String>,
    #[serde(default = "default_ext", alias = "file_ext")]
    pub file_ext: String,
    #[serde(default)]
    pub cwd: Cwd,
    #[serde(default)]
    pub detect: Option<String>,
    #[serde(default, alias = "install_hint")]
    pub install_hint: Option<String>,
    /// Seconds; 0 means no limit (kernels).
    #[serde(default = "default_timeout", alias = "timeout_s")]
    pub timeout_s: u64,
    #[serde(default)]
    pub outputs: Vec<OutputSpec>,
    #[serde(default)]
    pub attrs: Vec<String>,
    /// Wrap the cell before running: `{cell}` is the source as written,
    /// `{cell.json}` the source as a quoted string (valid Python too).
    #[serde(default)]
    pub wrap: Option<String>,
    /// Skip `wrap` when the cell already contains this text (e.g. `\documentclass`).
    #[serde(default, alias = "wrap_unless")]
    pub wrap_unless: Option<String>,
    /// Jupyter: run in another engine's kernel (sympy/plot cells share
    /// variables with python cells).
    #[serde(default)]
    pub share: Option<String>,
    /// How a notebook parameter is written for this tool, e.g.
    /// `{name} = {value}` (Python) or `.param {name}={value}` (SPICE).
    #[serde(default, alias = "param_line")]
    pub param_line: Option<String>,
    #[serde(default, alias = "param_at")]
    pub param_at: ParamAt,
    /// Never re-run because a parameter changed: the tool acts on hardware or
    /// the file system (flashing, a power supply, a shell).
    #[serde(default)]
    pub manual: bool,
    /// When several engines claim a fence, the highest installed one runs.
    #[serde(default)]
    pub priority: i32,
    /// "builtin" or "vault"; filled in by the loader.
    #[serde(default, skip_deserializing)]
    pub source: String,
}

fn default_ext() -> String {
    ".txt".into()
}
fn default_timeout() -> u64 {
    120
}

impl Manifest {
    /// The cell text with parameters added and the manifest's wrapper applied.
    pub fn prepare(&self, source: &str, params: &[(String, String)]) -> String {
        let mut src = source.to_string();
        if self.kind == Kind::Subprocess {
            if let Some(tpl) = &self.param_line {
                let lines: String = params
                    .iter()
                    .map(|(n, v)| tpl.replace("{name}", n).replace("{value}", v) + "\n")
                    .collect();
                src = match self.param_at {
                    ParamAt::Top => lines + &src,
                    ParamAt::AfterFirstLine => match src.split_once('\n') {
                        Some((first, rest)) => format!("{first}\n{lines}{rest}"),
                        None => format!("{src}\n{lines}"),
                    },
                };
            }
        }
        let skip = self
            .wrap_unless
            .as_deref()
            .is_some_and(|w| !w.is_empty() && src.contains(w));
        match &self.wrap {
            Some(w) if !skip => {
                let json = serde_json::to_string(&src).unwrap_or_default();
                w.replace("{cell.json}", &json).replace("{cell}", &src)
            }
            _ => src,
        }
    }

    /// Code that sets the parameters, for kernels (run silently before a cell).
    pub fn param_code(&self, params: &[(String, String)]) -> Option<String> {
        let tpl = self.param_line.as_deref()?;
        if params.is_empty() {
            return None;
        }
        Some(
            params
                .iter()
                .map(|(n, v)| tpl.replace("{name}", n).replace("{value}", v))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// The command lines to run, in order.
    pub fn lines(&self) -> Vec<String> {
        if self.steps.is_empty() {
            self.command.iter().cloned().collect()
        } else {
            self.steps.clone()
        }
    }
}

/// The manifests shipped inside the app binary.
const BUILTIN: &[(&str, &str)] = &[
    ("python", include_str!("../../engines/python.toml")),
    (
        "python-script",
        include_str!("../../engines/python-script.toml"),
    ),
    ("bash", include_str!("../../engines/bash.toml")),
    ("powershell", include_str!("../../engines/powershell.toml")),
    ("tclsh", include_str!("../../engines/tclsh.toml")),
    ("octave", include_str!("../../engines/octave.toml")),
    ("octave-cli", include_str!("../../engines/octave-cli.toml")),
    ("cpp", include_str!("../../engines/cpp.toml")),
    ("rust", include_str!("../../engines/rust.toml")),
    ("iverilog", include_str!("../../engines/iverilog.toml")),
    ("verilator", include_str!("../../engines/verilator.toml")),
    ("ngspice", include_str!("../../engines/ngspice.toml")),
    ("yosys", include_str!("../../engines/yosys.toml")),
    ("make", include_str!("../../engines/make.toml")),
    (
        "vivado-batch",
        include_str!("../../engines/vivado-batch.toml"),
    ),
    ("platformio", include_str!("../../engines/platformio.toml")),
    ("arm-gcc", include_str!("../../engines/arm-gcc.toml")),
    ("typst", include_str!("../../engines/typst.toml")),
    ("tectonic", include_str!("../../engines/tectonic.toml")),
    ("kicad-cli", include_str!("../../engines/kicad-cli.toml")),
    ("kicad-pcb", include_str!("../../engines/kicad-pcb.toml")),
    ("gmsh", include_str!("../../engines/gmsh.toml")),
    ("serial", include_str!("../../engines/serial.toml")),
    ("tshark", include_str!("../../engines/tshark.toml")),
    ("mermaid", include_str!("../../engines/mermaid.toml")),
    ("wavedrom", include_str!("../../engines/wavedrom.toml")),
    ("table", include_str!("../../engines/table.toml")),
    ("sympy", include_str!("../../engines/sympy.toml")),
    ("plot", include_str!("../../engines/plot.toml")),
    ("schemdraw", include_str!("../../engines/schemdraw.toml")),
    ("calc", include_str!("../../engines/calc.toml")),
    ("param", include_str!("../../engines/param.toml")),
    ("log", include_str!("../../engines/log.toml")),
    ("tools", include_str!("../../engines/tools.toml")),
    ("phasor", include_str!("../../engines/phasor.toml")),
    ("numfmt", include_str!("../../engines/numfmt.toml")),
    ("regmap", include_str!("../../engines/regmap.toml")),
    ("fsm", include_str!("../../engines/fsm.toml")),
    ("netlist", include_str!("../../engines/netlist.toml")),
    (
        "netlist-gates",
        include_str!("../../engines/netlist-gates.toml"),
    ),
    ("loadflow", include_str!("../../engines/loadflow.toml")),
    ("scpi", include_str!("../../engines/scpi.toml")),
    ("flow-tcl", include_str!("../../engines/flow-tcl.toml")),
    (
        "flow-vivado",
        include_str!("../../engines/flow-vivado.toml"),
    ),
    ("pdflatex", include_str!("../../engines/pdflatex.toml")),
];

pub fn parse(text: &str) -> Result<Manifest, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

/// Every manifest: built-in, then the vault's, which replace built-ins with
/// the same id. Broken user manifests are reported, not fatal.
pub fn load_all(vault: Option<&Path>) -> (Vec<Manifest>, Vec<String>) {
    let mut by_id: HashMap<String, Manifest> = HashMap::new();
    let mut problems = Vec::new();
    for (name, text) in BUILTIN {
        match parse(text) {
            Ok(mut m) => {
                m.source = "builtin".into();
                by_id.insert(m.id.clone(), m);
            }
            Err(e) => problems.push(format!("built-in {name}: {e}")),
        }
    }
    if let Some(dir) = vault.map(|v| v.join(".tansu").join("engines")) {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("toml") {
                    continue;
                }
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                match std::fs::read_to_string(&p)
                    .map_err(|e| e.to_string())
                    .and_then(|t| parse(&t))
                {
                    Ok(mut m) => {
                        m.source = "vault".into();
                        by_id.insert(m.id.clone(), m);
                    }
                    Err(e) => problems.push(format!("{name}: {e}")),
                }
            }
        }
    }
    let mut all: Vec<Manifest> = by_id.into_values().collect();
    all.sort_by_key(|m| m.name.to_lowercase());
    (all, problems)
}

/// Split a command line into arguments. Quotes group words; nothing is
/// passed to a shell, so cell text can never become a command.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for ch in line.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true;
            }
            None if ch.is_whitespace() => {
                if started || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            None => cur.push(ch),
        }
    }
    if started || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Replace `{name}` placeholders. Unknown names stay as they are (a tool may
/// use braces itself). An argument that is exactly a placeholder with an empty
/// value is dropped, and a `[ ... ]` group of arguments is dropped whole when
/// any placeholder inside it is empty: `[ -s {attr.top} ]` disappears without `top`.
pub fn expand(args: &[String], vars: &HashMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "[" {
            let close = args[i..]
                .iter()
                .position(|a| a == "]")
                .map(|p| p + i)
                .unwrap_or(args.len());
            let group = &args[i + 1..close];
            if !group.iter().any(|a| uses_empty(a, vars)) {
                out.extend(group.iter().map(|a| fill(a, vars)));
            }
            i = close + 1;
            continue;
        }
        let a = &args[i];
        i += 1;
        if let Some(name) = a.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if let Some(v) = vars.get(name) {
                if !v.is_empty() {
                    out.push(v.clone());
                }
                continue;
            }
        }
        out.push(fill(a, vars));
    }
    out
}

fn uses_empty(arg: &str, vars: &HashMap<String, String>) -> bool {
    vars.iter()
        .any(|(k, v)| v.is_empty() && arg.contains(&format!("{{{k}}}")))
}

fn fill(a: &str, vars: &HashMap<String, String>) -> String {
    let mut s = String::new();
    let mut rest = a;
    while let Some(start) = rest.find('{') {
        s.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('}') {
            Some(end) if vars.contains_key(&tail[..end]) => {
                s.push_str(&vars[&tail[..end]]);
                rest = &tail[end + 1..];
            }
            _ => {
                s.push('{');
                rest = tail;
            }
        }
    }
    s.push_str(rest);
    s
}
