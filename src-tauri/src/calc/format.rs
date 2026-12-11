//! Showing a quantity: engineering prefixes and the best-fitting unit name,
//! so `10kΩ * 4.7µF` reads `47 ms`, not `0.047 kg⁰·s`.

use super::units::{Dim, Quantity, DISPLAY_UNITS, UNITS};

const BASE: [&str; 7] = ["m", "kg", "s", "A", "K", "mol", "cd"];

/// Four significant digits, trailing zeros trimmed.
pub fn sig(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v.is_nan() {
            "NaN".into()
        } else if v.is_infinite() {
            if v > 0.0 { "∞" } else { "-∞" }.into()
        } else {
            "0".into()
        };
    }
    let a = v.abs();
    if !(1e-3..1e6).contains(&a) {
        let s = format!("{v:.3e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        return format!("{}e{e}", trim(m));
    }
    let decimals = (3 - a.log10().floor() as i32).clamp(0, 6) as usize;
    trim(&format!("{v:.decimals$}"))
}

fn trim(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

/// `0.047, "s"` → `47 ms`.
pub fn eng(v: f64, sym: &str) -> String {
    const P: [(i32, &str); 10] = [
        (-15, "f"),
        (-12, "p"),
        (-9, "n"),
        (-6, "µ"),
        (-3, "m"),
        (0, ""),
        (3, "k"),
        (6, "M"),
        (9, "G"),
        (12, "T"),
    ];
    if v == 0.0 || !v.is_finite() {
        return format!("{} {sym}", sig(v));
    }
    let e3 = (v.abs().log10() / 3.0).floor() as i32 * 3;
    if !(-15..=12).contains(&e3) {
        return format!("{} {sym}", sig(v));
    }
    let (_, p) = P.iter().find(|(e, _)| *e == e3).copied().unwrap_or((0, ""));
    let m = v / 10f64.powi(e3);
    // Rounding can make 999.96 → 1000: move up one prefix.
    let text = sig(m);
    if text.trim_start_matches('-') == "1000" && e3 < 12 {
        return eng(v.signum() * 10f64.powi(e3 + 3), sym);
    }
    format!("{text} {p}{sym}")
}

fn named(dim: Dim) -> Option<&'static str> {
    UNITS[..DISPLAY_UNITS]
        .iter()
        .find(|(_, _, d)| *d == dim)
        .map(|(s, _, _)| *s)
}

pub fn show(q: Quantity) -> String {
    if q.dim.is_none() {
        return sig(q.v);
    }
    if let Some(sym) = named(q.dim) {
        return if sym == "g" {
            eng(q.v * 1e3, "g")
        } else {
            eng(q.v, sym)
        };
    }
    // A named unit per second / metre / kelvin: V/s, A/m, Ω/K…
    for (den, d) in [("s", 2usize), ("m", 0), ("K", 4)] {
        let mut b = [0i8; 7];
        b[d] = 1;
        if let Some(sym) = named(q.dim + Dim(b)) {
            if sym != "g" {
                return eng(q.v, &format!("{sym}/{den}"));
            }
        }
    }
    format!("{} {}", sig(q.v), dim_text(q.dim))
}

fn sup(n: i8) -> String {
    const D: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut s = String::new();
    if n < 0 {
        s.push('⁻');
    }
    for c in n.unsigned_abs().to_string().chars() {
        s.push(D[c.to_digit(10).unwrap_or(0) as usize]);
    }
    s
}

/// Base units, e.g. `kg·m²/s³`; `1` for a plain number.
pub fn dim_text(dim: Dim) -> String {
    let part = |pos: bool| -> Vec<String> {
        dim.0
            .iter()
            .zip(BASE)
            .filter(|(e, _)| if pos { **e > 0 } else { **e < 0 })
            .map(|(e, b)| {
                let n = e.abs();
                if n == 1 {
                    b.to_string()
                } else {
                    format!("{b}{}", sup(n))
                }
            })
            .collect()
    };
    let (num, den) = (part(true), part(false));
    match (num.is_empty(), den.is_empty()) {
        (true, true) => "1".into(),
        (false, true) => num.join("·"),
        (true, false) => format!("1/{}", den.join("·")),
        (false, false) => format!("{}/{}", num.join("·"), den.join("·")),
    }
}
