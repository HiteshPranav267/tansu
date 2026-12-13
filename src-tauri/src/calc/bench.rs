//! Bench helpers for calc cells: standard resistor values, dividers, PCB
//! traces and wire. The Quick tools window has fuller versions of these.

use super::units::{unit, Dim, Quantity};

const E24: [f64; 24] = [
    1.0, 1.1, 1.2, 1.3, 1.5, 1.6, 1.8, 2.0, 2.2, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9, 4.3, 4.7, 5.1, 5.6,
    6.2, 6.8, 7.5, 8.2, 9.1,
];

/// The closest value of a series, by ratio.
pub fn nearest(v: f64, series: &str) -> f64 {
    let dec = 10f64.powf(v.log10().floor());
    let mut steps: Vec<f64> = match series {
        "e96" => (0..96)
            .map(|i| (10f64.powf(f64::from(i) / 96.0) * 100.0).round() / 100.0)
            .collect(),
        "e12" => E24.iter().copied().step_by(2).collect(),
        _ => E24.to_vec(),
    };
    steps.push(10.0);
    let off = |s: f64| (s * dec / v).ln().abs();
    let best = steps
        .into_iter()
        .min_by(|a, b| off(*a).total_cmp(&off(*b)))
        .unwrap_or(1.0);
    best * dec
}

fn dim(name: &str) -> Dim {
    unit(name).map(|q| q.dim).unwrap_or_default()
}

/// `None` when `name` isn't one of ours.
pub fn call(name: &str, args: &[Quantity]) -> Option<Result<Quantity, String>> {
    let is = |units: &[&str]| {
        args.len() == units.len()
            && args
                .iter()
                .zip(units)
                .all(|(a, u)| a.dim == if u.is_empty() { Dim::NONE } else { dim(u) })
    };
    let a = |i: usize| args[i].v;
    Some(match name {
        "e12" | "e24" | "e96" => match args {
            [q] if q.v > 0.0 => Ok(Quantity {
                v: nearest(q.v, name),
                dim: q.dim,
            }),
            _ => Err(format!("{name}() takes one value above zero")),
        },
        "divider" if args.len() == 3 && args[1].dim == args[2].dim => Ok(Quantity {
            v: a(0) * a(2) / (a(1) + a(2)),
            dim: args[0].dim,
        }),
        "divider" => Err("divider(Vin, R1, R2): R2 goes to ground".into()),
        // IPC-2221, outer layer: I = 0.048 · ΔT^0.44 · A^0.725 (A in square mils).
        "trace_width" if is(&["A", "", "m"]) && a(0) > 0.0 && a(1) > 0.0 && a(2) > 0.0 => {
            let mil2 = (a(0) / (0.048 * a(1).powf(0.44))).powf(1.0 / 0.725);
            Ok(Quantity {
                v: mil2 * 25.4e-6 * 25.4e-6 / a(2),
                dim: dim("m"),
            })
        }
        "trace_width" => Err("trace_width(2 A, 10, 35 µm): current, °C of rise, copper".into()),
        "awg" if is(&[""]) => Ok(Quantity {
            v: 0.127e-3 * 92f64.powf((36.0 - a(0)) / 39.0),
            dim: dim("m"),
        }),
        "awg" => Err("awg(22): diameter of a wire gauge".into()),
        _ => return None,
    })
}
