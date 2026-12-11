//! Formula & constants library (SPEC "Engineering knowledge").
//!
//! Built-in physical constants and a few everyday formulas, plus the vault's
//! own `<vault>/.tansu/library.toml`, which can add entries or replace
//! built-in ones with the same key:
//!
//! ```toml
//! [constants.V_dd]
//! value = "1.8 V"
//! name  = "Core supply"
//!
//! [formulas.f_c]
//! args = ["R", "C"]
//! expr = "1 / (2 pi R C)"
//! name = "RC cut-off frequency"
//! ```

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::calc::{self, Formula, Quantity};

const BUILTIN: &str = r#"
[constants.q]
value = "1.602176634e-19 C"
name = "Elementary charge"
[constants.k_B]
value = "1.380649e-23 J/K"
name = "Boltzmann constant"
[constants.eps0]
value = "8.8541878128e-12 F/m"
name = "Vacuum permittivity"
[constants.mu0]
value = "1.25663706212e-6 H/m"
name = "Vacuum permeability"
[constants.c0]
value = "299792458 m/s"
name = "Speed of light in vacuum"
[constants.h_P]
value = "6.62607015e-34 J s"
name = "Planck constant"
[constants.N_A]
value = "6.02214076e23 / mol"
name = "Avogadro constant"
[constants.g_n]
value = "9.80665 m/s^2"
name = "Standard gravity"
[constants.T0]
value = "300 K"
name = "Room temperature (device physics convention)"
[constants.V_T]
value = "k_B * T0 / q"
name = "Thermal voltage at T0"
[constants.eps_si]
value = "11.7 eps0"
name = "Permittivity of silicon"
[constants.eps_ox]
value = "3.9 eps0"
name = "Permittivity of SiO2"

[formulas.f_c]
args = ["R", "C"]
expr = "1 / (2 pi R C)"
name = "RC cut-off frequency"
[formulas.f_res]
args = ["L", "C"]
expr = "1 / (2 pi sqrt(L C))"
name = "LC resonant frequency"
[formulas.v_div]
args = ["V_in", "R1", "R2"]
expr = "V_in R2 / (R1 + R2)"
name = "Voltage divider output"
[formulas.X_C]
args = ["f", "C"]
expr = "1 / (2 pi f C)"
name = "Capacitive reactance"
[formulas.X_L]
args = ["f", "L"]
expr = "2 pi f L"
name = "Inductive reactance"
[formulas.P_dyn]
args = ["alpha", "C", "V", "f"]
expr = "alpha C V^2 f"
name = "CMOS dynamic power"
"#;

#[derive(Debug, Deserialize, Default)]
struct File {
    #[serde(default)]
    constants: BTreeMap<String, RawConst>,
    #[serde(default)]
    formulas: BTreeMap<String, RawFormula>,
}

#[derive(Debug, Deserialize)]
struct RawConst {
    value: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawFormula {
    #[serde(default)]
    args: Vec<String>,
    expr: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

/// One entry, as the frontend shows it in hover cards.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub key: String,
    /// "constant" or "formula".
    pub kind: &'static str,
    pub name: Option<String>,
    pub description: Option<String>,
    /// What was written: `1.602e-19 C`, `1 / (2 pi R C)`.
    pub source_text: String,
    /// Constants: the evaluated value, e.g. `25.85 mV`.
    pub value: Option<String>,
    pub args: Vec<String>,
    pub error: Option<String>,
    pub origin: &'static str,
}

#[derive(Default)]
pub struct Library {
    pub consts: HashMap<String, Quantity>,
    pub formulas: HashMap<String, Formula>,
    pub entries: Vec<Entry>,
    pub problems: Vec<String>,
}

pub fn load(vault: Option<&Path>) -> Library {
    let mut lib = Library::default();
    let mut consts: BTreeMap<String, (RawConst, &'static str)> = BTreeMap::new();
    let mut formulas: BTreeMap<String, (RawFormula, &'static str)> = BTreeMap::new();
    let mut add = |file: File, origin: &'static str| {
        consts.extend(file.constants.into_iter().map(|(k, v)| (k, (v, origin))));
        formulas.extend(file.formulas.into_iter().map(|(k, v)| (k, (v, origin))));
    };
    add(toml::from_str(BUILTIN).unwrap_or_default(), "builtin");
    if let Some(p) = vault.map(|v| v.join(".tansu").join("library.toml")) {
        if let Ok(text) = std::fs::read_to_string(&p) {
            match toml::from_str::<File>(&text) {
                Ok(f) => add(f, "vault"),
                Err(e) => lib.problems.push(format!("library.toml: {e}")),
            }
        }
    }

    for (key, (f, origin)) in formulas {
        lib.formulas.insert(
            key.clone(),
            Formula {
                args: f.args.clone(),
                expr: f.expr.clone(),
            },
        );
        lib.entries.push(Entry {
            key,
            kind: "formula",
            name: f.name,
            description: f.description,
            source_text: f.expr,
            value: None,
            args: f.args,
            error: None,
            origin,
        });
    }

    // Constants may use each other (`V_T = k_B T0 / q`): keep evaluating
    // until nothing new resolves.
    let mut pending: Vec<(String, RawConst, &'static str)> =
        consts.into_iter().map(|(k, (c, o))| (k, c, o)).collect();
    loop {
        let before = pending.len();
        let mut rest = Vec::new();
        for (key, c, origin) in pending {
            match calc::quantity_with(&c.value, &lib.consts, &lib.formulas) {
                Ok(q) => {
                    lib.consts.insert(key.clone(), q);
                    let shown = calc::format::show(q);
                    lib.entries.push(entry(key, c, origin, Some(shown), None));
                }
                Err(_) => rest.push((key, c, origin)),
            }
        }
        pending = rest;
        if pending.is_empty() || pending.len() == before {
            break;
        }
    }
    for (key, c, origin) in pending {
        let err = calc::quantity_with(&c.value, &lib.consts, &lib.formulas).err();
        lib.entries.push(entry(key, c, origin, None, err));
    }
    lib.entries.sort_by_key(|e| e.key.to_lowercase());
    lib
}

fn entry(
    key: String,
    c: RawConst,
    origin: &'static str,
    value: Option<String>,
    error: Option<String>,
) -> Entry {
    Entry {
        key,
        kind: "constant",
        name: c.name,
        description: c.description,
        source_text: c.value,
        value,
        args: vec![],
        error,
        origin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_library_loads_and_vault_overrides() {
        let lib = load(None);
        assert!(lib.problems.is_empty());
        assert!(
            lib.entries.iter().all(|e| e.error.is_none()),
            "{:?}",
            lib.entries
        );
        let vt = lib.entries.iter().find(|e| e.key == "V_T").unwrap();
        assert_eq!(vt.value.as_deref(), Some("25.85 mV"));

        let dir = std::env::temp_dir().join(format!("tansu-lib-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".tansu")).unwrap();
        std::fs::write(
            dir.join(".tansu/library.toml"),
            "[constants.T0]\nvalue = \"350 K\"\n[constants.bad]\nvalue = \"1 V + 1 A\"\n",
        )
        .unwrap();
        let lib = load(Some(&dir));
        let vt = lib.entries.iter().find(|e| e.key == "V_T").unwrap();
        assert_eq!(vt.value.as_deref(), Some("30.16 mV"));
        assert!(lib
            .entries
            .iter()
            .any(|e| e.key == "bad" && e.error.is_some()));
        let _ = std::fs::remove_dir_all(dir);
    }
}
