//! The `calc` cell: a unit-aware calculator written in Rust.
//!
//! ```text
//! tau = 10kΩ * 4.7µF          → 47 ms
//! f_c = 1 / (2 pi tau)        → 3.386 Hz
//! R_eq = 10k || 22k           → 6.875 kΩ
//! I = 5 V / 2.2 kΩ -> mA      → 2.273 mA
//! ```
//! Names come from earlier lines, notebook parameters, and the vault's
//! formula & constants library.

mod bench;
mod eval;
pub mod format;
mod funcs;
mod lexer;
#[cfg(test)]
mod tests;
pub mod units;

use std::collections::HashMap;

use serde::Serialize;

use eval::{Parser, Scope};
use lexer::Tok;
pub use units::Quantity;

/// A named formula from the library, e.g. `f_c(R, C) = 1/(2 pi R C)`.
#[derive(Debug, Clone)]
pub struct Formula {
    pub args: Vec<String>,
    pub expr: String,
}

/// The result of one source line.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    /// 0-based line number in the cell.
    pub line: usize,
    pub name: Option<String>,
    pub value: Option<String>,
    pub error: Option<String>,
}

/// Evaluate a quantity written as text (`1.602e-19 C`, `10kΩ`).
pub fn quantity(text: &str) -> Result<Quantity, String> {
    quantity_with(text, &HashMap::new(), &HashMap::new())
}

/// Like [`quantity`], but library constants and formulas may be used.
pub fn quantity_with(
    text: &str,
    consts: &HashMap<String, Quantity>,
    formulas: &HashMap<String, Formula>,
) -> Result<Quantity, String> {
    let scope = Scope {
        vars: HashMap::new(),
        consts,
        formulas,
        depth: 0,
    };
    let mut p = Parser::new(lexer::lex(text)?, &scope);
    let q = p.expr()?;
    if !p.done() {
        return Err(format!("extra text in `{text}`"));
    }
    Ok(q)
}

/// Strip a `#` or `//` comment.
fn code_part(line: &str) -> &str {
    let cut = [line.find('#'), line.find("//")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(line.len());
    line[..cut].trim()
}

pub fn evaluate(
    source: &str,
    params: &[(String, Quantity)],
    consts: &HashMap<String, Quantity>,
    formulas: &HashMap<String, Formula>,
) -> Vec<Line> {
    let mut scope = Scope {
        vars: params.iter().cloned().collect(),
        consts,
        formulas,
        depth: 0,
    };
    let mut out = Vec::new();
    for (n, raw) in source.lines().enumerate() {
        let code = code_part(raw);
        if code.is_empty() {
            continue;
        }
        let mut line = Line {
            line: n,
            name: None,
            value: None,
            error: None,
        };
        match one_line(code, &scope) {
            Ok((name, q, shown)) => {
                line.value = Some(shown);
                if let Some(name) = name {
                    scope.vars.insert(name.clone(), q);
                    line.name = Some(name);
                }
            }
            Err(e) => line.error = Some(e),
        }
        out.push(line);
    }
    out
}

type LineResult = Result<(Option<String>, Quantity, String), String>;

fn one_line(code: &str, scope: &Scope) -> LineResult {
    let mut toks = lexer::lex(code)?;
    let name = match (toks.first(), toks.get(1)) {
        (Some(Tok::Name(n)), Some(Tok::Op("="))) => {
            let n = n.clone();
            toks.drain(..2);
            Some(n)
        }
        _ => None,
    };
    // `expr -> unit` shows the result in that unit.
    let arrow = toks.iter().position(|t| *t == Tok::Op("->"));
    let target = arrow.map(|i| toks.split_off(i)[1..].to_vec());
    let mut p = Parser::new(toks, scope);
    let q = p.expr()?;
    if !p.done() {
        return Err("didn't understand the end of the line".into());
    }
    let shown = match target {
        None => format::show(q),
        Some(t) => {
            let text = code.rsplit("->").next().unwrap_or_default().trim();
            let mut tp = Parser::new(t, scope);
            let u = tp.expr()?;
            if !tp.done() || u.v == 0.0 {
                return Err(format!("can't show the result in `{text}`"));
            }
            if u.dim != q.dim {
                return Err(format!(
                    "can't convert {} to {text}",
                    format::dim_text(q.dim)
                ));
            }
            format!("{} {text}", format::sig(q.v / u.v))
        }
    };
    Ok((name, q, shown))
}
