//! Recursive-descent evaluator: it parses and computes in one pass.
//!
//! ```text
//! expr   := sum ('||' sum)*            parallel: R1 || R2
//! sum    := term (('+'|'-') term)*
//! term   := unary (('*'|'/') unary | implicit unary)*
//! unary  := '-' unary | power
//! power  := atom ('^' unary)?
//! atom   := number [unit ['^' n]] | name | name '(' args ')' | '(' expr ')'
//! ```

use std::collections::HashMap;

use super::lexer::Tok;
use super::units::{self, Dim, Quantity};
use super::Formula;

pub struct Scope<'a> {
    pub vars: HashMap<String, Quantity>,
    pub consts: &'a HashMap<String, Quantity>,
    pub formulas: &'a HashMap<String, Formula>,
    pub depth: u8,
}

impl Scope<'_> {
    fn lookup(&self, name: &str) -> Option<Quantity> {
        if let Some(q) = self.vars.get(name).or_else(|| self.consts.get(name)) {
            return Some(*q);
        }
        match name {
            "pi" | "π" => Some(Quantity::num(std::f64::consts::PI)),
            "e" => Some(Quantity::num(std::f64::consts::E)),
            _ => units::unit(name),
        }
    }

    fn is_variable(&self, name: &str) -> bool {
        self.vars.contains_key(name) || self.consts.contains_key(name)
    }
}

pub struct Parser<'s, 'a> {
    toks: Vec<Tok>,
    pos: usize,
    scope: &'s Scope<'a>,
}

type R = Result<Quantity, String>;

impl<'s, 'a> Parser<'s, 'a> {
    pub fn new(toks: Vec<Tok>, scope: &'s Scope<'a>) -> Self {
        Parser {
            toks,
            pos: 0,
            scope,
        }
    }

    pub fn done(&self) -> bool {
        self.pos >= self.toks.len()
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self, op: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(o)) if *o == op) {
            self.pos += 1;
            return true;
        }
        false
    }

    pub fn expr(&mut self) -> R {
        let mut a = self.sum()?;
        while self.eat("||") {
            let b = self.sum()?;
            same_dim(&a, &b, "||")?;
            a.v = a.v * b.v / (a.v + b.v);
        }
        Ok(a)
    }

    fn sum(&mut self) -> R {
        let mut a = self.term()?;
        loop {
            let sign = if self.eat("+") {
                1.0
            } else if self.eat("-") {
                -1.0
            } else {
                return Ok(a);
            };
            let b = self.term()?;
            same_dim(&a, &b, if sign > 0.0 { "+" } else { "-" })?;
            a.v += sign * b.v;
        }
    }

    fn term(&mut self) -> R {
        let mut a = self.unary()?;
        loop {
            if self.eat("*") {
                a = mul(a, self.unary()?);
            } else if self.eat("/") {
                a = div(a, self.unary()?);
            } else if matches!(self.peek(), Some(Tok::Name(_)) | Some(Tok::Op("("))) {
                // Implicit multiplication: `2 pi`, `2(R + 1k)`.
                a = mul(a, self.unary()?);
            } else {
                return Ok(a);
            }
        }
    }

    fn unary(&mut self) -> R {
        if self.eat("-") {
            let mut q = self.unary()?;
            q.v = -q.v;
            return Ok(q);
        }
        if self.eat("+") {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> R {
        let base = self.atom()?;
        if self.eat("^") {
            let exp = self.unary()?;
            return pow(base, exp);
        }
        Ok(base)
    }

    fn atom(&mut self) -> R {
        let Some(tok) = self.peek().cloned() else {
            return Err("expression ends too early".into());
        };
        self.pos += 1;
        match tok {
            Tok::Num(v, suffix) => {
                let mut unit = if suffix.is_empty() {
                    // A unit written after a space: `4.7 µF`.
                    match self.peek() {
                        Some(Tok::Name(n)) if !self.scope.is_variable(n) => match units::unit(n) {
                            Some(u) => {
                                self.pos += 1;
                                u
                            }
                            None => Quantity::num(1.0),
                        },
                        _ => Quantity::num(1.0),
                    }
                } else {
                    attached(&suffix)?
                };
                if !unit.dim.is_none() && self.eat("^") {
                    unit = pow(unit, self.unary()?)?;
                }
                Ok(Quantity {
                    v: v * unit.v,
                    dim: unit.dim,
                })
            }
            Tok::Name(name) => {
                if self.eat("(") {
                    return self.call(&name);
                }
                self.scope
                    .lookup(&name)
                    .ok_or_else(|| format!("unknown name `{name}`"))
            }
            Tok::Op("(") => {
                let q = self.expr()?;
                if !self.eat(")") {
                    return Err("missing `)`".into());
                }
                Ok(q)
            }
            Tok::Op(o) => Err(format!("unexpected `{o}`")),
        }
    }

    /// Arguments of a call; `name = value` pairs are kept by name.
    fn call(&mut self, name: &str) -> R {
        let mut pos = Vec::new();
        let mut named = Vec::new();
        if !self.eat(")") {
            loop {
                let is_named = matches!(
                    (self.toks.get(self.pos), self.toks.get(self.pos + 1)),
                    (Some(Tok::Name(_)), Some(Tok::Op("=")))
                );
                if is_named {
                    let Some(Tok::Name(n)) = self.peek().cloned() else {
                        unreachable!()
                    };
                    self.pos += 2;
                    named.push((n, self.expr()?));
                } else {
                    pos.push(self.expr()?);
                }
                if self.eat(")") {
                    break;
                }
                if !self.eat(",") {
                    return Err(format!("expected `,` or `)` in {name}(…)"));
                }
            }
        }
        if let Some(f) = self.scope.formulas.get(name) {
            return formula(self.scope, name, f, &pos, &named);
        }
        if !named.is_empty() {
            return Err(format!("{name}() takes no named arguments"));
        }
        super::funcs::call(name, &pos)
    }
}

/// Letters glued to a number: a unit (`kΩ`, `ms`) or a bare multiplier (`k`, `meg`).
fn attached(s: &str) -> R {
    if let Some(u) = units::unit(s) {
        return Ok(u);
    }
    if let Some(f) = units::prefix(s) {
        return Ok(Quantity::num(f));
    }
    Err(format!("unknown unit `{s}`"))
}

fn same_dim(a: &Quantity, b: &Quantity, op: &str) -> Result<(), String> {
    if a.dim != b.dim {
        return Err(format!(
            "units don't match for `{op}`: {} vs {}",
            super::format::dim_text(a.dim),
            super::format::dim_text(b.dim)
        ));
    }
    Ok(())
}

pub fn mul(a: Quantity, b: Quantity) -> Quantity {
    Quantity {
        v: a.v * b.v,
        dim: a.dim + b.dim,
    }
}

pub fn div(a: Quantity, b: Quantity) -> Quantity {
    Quantity {
        v: a.v / b.v,
        dim: a.dim - b.dim,
    }
}

fn pow(base: Quantity, exp: Quantity) -> R {
    if !exp.dim.is_none() {
        return Err("an exponent must not have units".into());
    }
    if base.dim.is_none() {
        return Ok(Quantity::num(base.v.powf(exp.v)));
    }
    let n = exp.v.round();
    if (exp.v - n).abs() > 1e-9 || n.abs() > 12.0 {
        return Err("a quantity with units needs a whole-number power".into());
    }
    Ok(Quantity {
        v: base.v.powi(n as i32),
        dim: base.dim.scale(n as i8),
    })
}

/// Call a library formula: its arguments become local variables.
fn formula(
    scope: &Scope,
    name: &str,
    f: &Formula,
    pos: &[Quantity],
    named: &[(String, Quantity)],
) -> R {
    if scope.depth > 8 {
        return Err("formulas call each other too deeply".into());
    }
    if pos.len() > f.args.len() {
        return Err(format!("{name}() takes {} arguments", f.args.len()));
    }
    let mut vars = scope.vars.clone();
    for (a, q) in f.args.iter().zip(pos) {
        vars.insert(a.clone(), *q);
    }
    for (n, q) in named {
        if !f.args.contains(n) {
            return Err(format!("{name}() has no argument `{n}`"));
        }
        vars.insert(n.clone(), *q);
    }
    let inner = Scope {
        vars,
        consts: scope.consts,
        formulas: scope.formulas,
        depth: scope.depth + 1,
    };
    let toks = super::lexer::lex(&f.expr)?;
    let mut p = Parser::new(toks, &inner);
    let q = p.expr()?;
    if !p.done() {
        return Err(format!("formula {name} has extra text"));
    }
    Ok(q)
}

pub fn dimensionless(q: &Quantity, what: &str) -> Result<f64, String> {
    if q.dim != Dim::NONE {
        return Err(format!("{what} needs a plain number (no units)"));
    }
    Ok(q.v)
}
