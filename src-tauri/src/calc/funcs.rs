//! Built-in calc functions.

use super::bench;
use super::eval::dimensionless;
use super::units::Quantity;

pub fn call(name: &str, args: &[Quantity]) -> Result<Quantity, String> {
    let one = |what: &str| -> Result<Quantity, String> {
        if args.len() != 1 {
            return Err(format!("{what}() takes one argument"));
        }
        Ok(args[0])
    };
    let plain = |f: fn(f64) -> f64| -> Result<Quantity, String> {
        let q = one(name)?;
        Ok(Quantity::num(f(dimensionless(&q, name)?)))
    };
    match name {
        "sqrt" => {
            let q = one(name)?;
            let dim = q
                .dim
                .halve()
                .ok_or("sqrt() of these units has no clean unit")?;
            Ok(Quantity { v: q.v.sqrt(), dim })
        }
        "abs" => {
            let q = one(name)?;
            Ok(Quantity { v: q.v.abs(), ..q })
        }
        "sin" => plain(f64::sin),
        "cos" => plain(f64::cos),
        "tan" => plain(f64::tan),
        "asin" => plain(f64::asin),
        "acos" => plain(f64::acos),
        "atan" => plain(f64::atan),
        "sinh" => plain(f64::sinh),
        "cosh" => plain(f64::cosh),
        "tanh" => plain(f64::tanh),
        "exp" => plain(f64::exp),
        "ln" => plain(f64::ln),
        "log" | "log10" => plain(f64::log10),
        "log2" => plain(f64::log2),
        "floor" => plain(f64::floor),
        "ceil" => plain(f64::ceil),
        "round" => plain(f64::round),
        // Ratio in decibels: 20·log10 for amplitudes, `dbp` for power.
        "db" => plain(|x| 20.0 * x.abs().log10()),
        "dbp" => plain(|x| 10.0 * x.abs().log10()),
        "atan2" => {
            if args.len() != 2 || args[0].dim != args[1].dim {
                return Err("atan2(y, x) takes two values with the same units".into());
            }
            Ok(Quantity::num(args[0].v.atan2(args[1].v)))
        }
        "min" | "max" | "par" => {
            let Some(first) = args.first() else {
                return Err(format!("{name}() needs arguments"));
            };
            if args.iter().any(|a| a.dim != first.dim) {
                return Err(format!("{name}() needs values with the same units"));
            }
            let v = match name {
                "min" => args.iter().map(|a| a.v).fold(f64::INFINITY, f64::min),
                "max" => args.iter().map(|a| a.v).fold(f64::NEG_INFINITY, f64::max),
                _ => 1.0 / args.iter().map(|a| 1.0 / a.v).sum::<f64>(),
            };
            Ok(Quantity { v, dim: first.dim })
        }
        _ => bench::call(name, args).unwrap_or_else(|| Err(format!("unknown function `{name}`"))),
    }
}
