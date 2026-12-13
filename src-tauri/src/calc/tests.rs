use std::collections::HashMap;

use super::*;

fn run(src: &str) -> Vec<Line> {
    let mut consts = HashMap::new();
    consts.insert("q".to_string(), quantity("1.602176634e-19 C").unwrap());
    let mut formulas = HashMap::new();
    formulas.insert(
        "f_c".to_string(),
        Formula {
            args: vec!["R".into(), "C".into()],
            expr: "1/(2 pi R C)".into(),
        },
    );
    evaluate(src, &[], &consts, &formulas)
}

fn values(src: &str) -> Vec<String> {
    run(src)
        .into_iter()
        .map(|l| {
            l.value
                .unwrap_or_else(|| format!("ERR {}", l.error.unwrap_or_default()))
        })
        .collect()
}

#[test]
fn rc_time_constant() {
    assert_eq!(
        values("tau = 10kΩ * 4.7µF\nf = 1 / (2 pi tau)"),
        ["47 ms", "3.386 Hz"]
    );
}

#[test]
fn units_with_spaces_and_division() {
    assert_eq!(values("5 V / 2 mA"), ["2.5 kΩ"]);
    assert_eq!(values("I = 5 V / 2.2 kohm -> mA"), ["2.273 mA"]);
}

#[test]
fn spice_multipliers_and_parallel() {
    assert_eq!(values("10k || 10k"), ["5000"]);
    assert_eq!(values("10kΩ || 22kΩ"), ["6.875 kΩ"]);
    assert_eq!(values("1meg * 1n"), ["0.001"]);
}

#[test]
fn powers_and_sqrt() {
    assert_eq!(values("sqrt(1 / (10 mH * 100 nF))"), ["31.62 kHz"]);
    assert_eq!(values("3 m^2"), ["3 m²"]);
    assert_eq!(values("2^10"), ["1024"]);
}

#[test]
fn derived_and_composite_units() {
    assert_eq!(values("10 V / 2 µs"), ["5 MV/s"]);
    assert_eq!(values("2 A * 3 s"), ["6 C"]);
    assert_eq!(values("1 kg"), ["1 kg"]);
}

#[test]
fn library_constants_and_formulas() {
    assert_eq!(values("q * 1 V"), ["1.602e-19 J"]);
    assert_eq!(values("f_c(1kΩ, 1uF)"), ["159.2 Hz"]);
    assert_eq!(values("f_c(C = 1uF, R = 1kΩ)"), ["159.2 Hz"]);
}

#[test]
fn errors_are_per_line() {
    let r = run("x = 1 V + 1 A\ny = 2\nz = y * 3");
    assert!(r[0].error.as_deref().unwrap().contains("don't match"));
    assert_eq!(r[2].value.as_deref(), Some("6"));
    assert!(run("nope + 1")[0].error.is_some());
    assert!(run("1 V -> mA")[0].error.is_some());
}

#[test]
fn comments_and_db() {
    let r = run("# heading\n\ndb(0.5) # gain");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].line, 2);
    assert_eq!(r[0].value.as_deref(), Some("-6.021"));
}

#[test]
fn degrees() {
    assert_eq!(values("sin(30°)"), ["0.5"]);
}

#[test]
fn bench_helpers() {
    assert_eq!(
        values(
            "e24(4.8 kΩ)\ne96(4.8k)\ne12(950 Ω)\ndivider(12 V, 27k, 10k)\nawg(22)\n1 inch / 1 mil"
        ),
        ["4.7 kΩ", "4750", "1 kΩ", "3.243 V", "643.8 µm", "1000"]
    );
    // 2 A, 10 °C, 1 oz: about 31 mil.
    let w = values("trace_width(2 A, 10, 34.8 µm) / 1 mil");
    assert!(w[0].starts_with("30.") || w[0].starts_with("31."), "{w:?}");
    assert!(values("divider(5 V, 1 kΩ, 2 V)")[0].starts_with("ERR divider(Vin"));
    assert_eq!(values("2.6 Ah * 3.6 V / 1 Wh"), ["9.36"]);
}
