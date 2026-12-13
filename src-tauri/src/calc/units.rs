//! Physical quantities: a number plus the powers of the seven SI base units.

use std::ops::{Add, Sub};

/// Exponents of m, kg, s, A, K, mol, cd. `[0, 0, 1, 0, 0, 0, 0]` is seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dim(pub [i8; 7]);

impl Dim {
    pub const NONE: Dim = Dim([0; 7]);

    pub fn is_none(&self) -> bool {
        *self == Dim::NONE
    }

    pub fn scale(self, k: i8) -> Dim {
        Dim(self.0.map(|e| e * k))
    }

    /// Halve every exponent (for sqrt); `None` if any is odd.
    pub fn halve(self) -> Option<Dim> {
        if self.0.iter().any(|e| e % 2 != 0) {
            return None;
        }
        Some(Dim(self.0.map(|e| e / 2)))
    }
}

impl Add for Dim {
    type Output = Dim;
    fn add(self, o: Dim) -> Dim {
        let mut d = self.0;
        for (a, b) in d.iter_mut().zip(o.0) {
            *a += b;
        }
        Dim(d)
    }
}

impl Sub for Dim {
    type Output = Dim;
    fn sub(self, o: Dim) -> Dim {
        self + o.scale(-1)
    }
}

/// A value in SI base units with its dimension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantity {
    pub v: f64,
    pub dim: Dim,
}

impl Quantity {
    pub fn num(v: f64) -> Self {
        Quantity { v, dim: Dim::NONE }
    }
}

const fn d(m: i8, kg: i8, s: i8, a: i8, k: i8) -> Dim {
    Dim([m, kg, s, a, k, 0, 0])
}

/// Named units: symbol, factor to SI, dimension. Earlier entries win when
/// a result is shown, so the most useful name for a dimension comes first.
pub const UNITS: &[(&str, f64, Dim)] = &[
    ("Ω", 1.0, d(2, 1, -3, -2, 0)),
    ("F", 1.0, d(-2, -1, 4, 2, 0)),
    ("H", 1.0, d(2, 1, -2, -2, 0)),
    ("Hz", 1.0, d(0, 0, -1, 0, 0)),
    ("s", 1.0, d(0, 0, 1, 0, 0)),
    ("V", 1.0, d(2, 1, -3, -1, 0)),
    ("A", 1.0, d(0, 0, 0, 1, 0)),
    ("W", 1.0, d(2, 1, -3, 0, 0)),
    ("J", 1.0, d(2, 1, -2, 0, 0)),
    ("C", 1.0, d(0, 0, 1, 1, 0)),
    ("S", 1.0, d(-2, -1, 3, 2, 0)),
    ("N", 1.0, d(1, 1, -2, 0, 0)),
    ("Pa", 1.0, d(-1, 1, -2, 0, 0)),
    ("T", 1.0, d(0, 1, -2, -1, 0)),
    ("Wb", 1.0, d(2, 1, -2, -1, 0)),
    ("m", 1.0, d(1, 0, 0, 0, 0)),
    ("g", 1e-3, d(0, 1, 0, 0, 0)),
    ("K", 1.0, d(0, 0, 0, 0, 1)),
    ("mol", 1.0, Dim([0, 0, 0, 0, 0, 1, 0])),
    ("cd", 1.0, Dim([0, 0, 0, 0, 0, 0, 1])),
    // Aliases and non-SI units: never chosen for display.
    ("ohm", 1.0, d(2, 1, -3, -2, 0)),
    ("Ohm", 1.0, d(2, 1, -3, -2, 0)),
    ("eV", 1.602_176_634e-19, d(2, 1, -2, 0, 0)),
    ("min", 60.0, d(0, 0, 1, 0, 0)),
    ("rad", 1.0, Dim::NONE),
    ("deg", std::f64::consts::PI / 180.0, Dim::NONE),
    ("°", std::f64::consts::PI / 180.0, Dim::NONE),
    ("inch", 0.0254, d(1, 0, 0, 0, 0)),
    ("mil", 25.4e-6, d(1, 0, 0, 0, 0)),
    ("ft", 0.3048, d(1, 0, 0, 0, 0)),
    ("Ah", 3600.0, d(0, 0, 1, 1, 0)),
    ("Wh", 3600.0, d(2, 1, -2, 0, 0)),
    ("VA", 1.0, d(2, 1, -3, 0, 0)),
    ("hp", 745.699_872, d(2, 1, -3, 0, 0)),
    ("bar", 1e5, d(-1, 1, -2, 0, 0)),
    ("psi", 6_894.757_293, d(-1, 1, -2, 0, 0)),
    ("rpm", std::f64::consts::PI / 30.0, d(0, 0, -1, 0, 0)),
];

/// How many entries of `UNITS` may be used to display results.
pub const DISPLAY_UNITS: usize = 20;

pub const PREFIXES: &[(&str, f64)] = &[
    ("meg", 1e6),
    ("f", 1e-15),
    ("p", 1e-12),
    ("n", 1e-9),
    ("u", 1e-6),
    ("µ", 1e-6),
    ("μ", 1e-6),
    ("m", 1e-3),
    ("c", 1e-2),
    ("k", 1e3),
    ("M", 1e6),
    ("G", 1e9),
    ("T", 1e12),
];

/// `kΩ`, `uF`, `mA`, `Hz`, `megohm` → a quantity. Exact names first, so
/// `m` is metres and `min` minutes, not milli-inches.
pub fn unit(name: &str) -> Option<Quantity> {
    if let Some((_, f, dim)) = UNITS.iter().find(|(s, _, _)| *s == name) {
        return Some(Quantity { v: *f, dim: *dim });
    }
    for (p, pf) in PREFIXES {
        if let Some(rest) = name.strip_prefix(p) {
            if let Some((_, f, dim)) = UNITS.iter().find(|(s, _, _)| *s == rest) {
                return Some(Quantity {
                    v: pf * f,
                    dim: *dim,
                });
            }
        }
    }
    None
}

/// A bare SPICE-style multiplier after a number: `10k`, `4.7u`, `1meg`.
pub fn prefix(name: &str) -> Option<f64> {
    PREFIXES.iter().find(|(p, _)| *p == name).map(|(_, f)| *f)
}
