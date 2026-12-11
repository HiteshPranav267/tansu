use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::manifest::{expand, load_all, parse, split_args};
use super::outputs::{self, CellResult, Output};
use super::subprocess::{self, RunControl, RunCtx};
use super::*;
use crate::fsutil::test_support::scratch_dir;

#[test]
fn split_args_respects_quotes() {
    assert_eq!(
        split_args(r#"a "b c" 'd e' f"#),
        vec!["a", "b c", "d e", "f"]
    );
    assert_eq!(
        split_args(r#"python -c "print('x')""#),
        vec!["python", "-c", "print('x')"]
    );
    assert_eq!(split_args(r#"x """#), vec!["x", ""]);
}

#[test]
fn expand_fills_known_placeholders_only() {
    let vars = HashMap::from([
        ("file".to_string(), r"C:\tmp dir\cell.cpp".to_string()),
        ("out".to_string(), "/o".to_string()),
        ("attr.args".to_string(), String::new()),
    ]);
    let args = split_args("g++ {attr.args} {file} -o {out}/a.exe page-{p}.svg");
    assert_eq!(
        expand(&args, &vars),
        vec![
            "g++",
            r"C:\tmp dir\cell.cpp",
            "-o",
            "/o/a.exe",
            "page-{p}.svg"
        ]
    );
}

#[test]
fn optional_groups_vanish_when_empty() {
    let mut vars = HashMap::from([
        ("attr.top".to_string(), String::new()),
        ("file".to_string(), "f.sv".to_string()),
    ]);
    let args = split_args("iverilog [ -s {attr.top} ] {file}");
    assert_eq!(expand(&args, &vars), vec!["iverilog", "f.sv"]);
    vars.insert("attr.top".into(), "tb".into());
    assert_eq!(expand(&args, &vars), vec!["iverilog", "-s", "tb", "f.sv"]);
}

#[test]
fn every_builtin_manifest_parses() {
    let (all, problems) = load_all(None);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(all.len() >= 20);
    for id in [
        "python",
        "bash",
        "powershell",
        "tclsh",
        "cpp",
        "iverilog",
        "ngspice",
        "typst",
    ] {
        assert!(all.iter().any(|m| m.id == id), "missing {id}");
    }
    let py = all.iter().find(|m| m.id == "python").unwrap();
    assert_eq!(py.kind, Kind::Jupyter);
    assert_eq!(py.kernel.as_deref(), Some("python3"));
}

#[test]
fn vault_manifest_overrides_builtin() {
    let dir = scratch_dir("engines-override");
    let eng = dir.join(".tansu").join("engines");
    std::fs::create_dir_all(&eng).unwrap();
    std::fs::write(
        eng.join("tcl.toml"),
        "id='tclsh'\nname='My Tcl'\nfences=['tcl']\nkind='subprocess'\ncommand='tclsh86 {file}'\n",
    )
    .unwrap();
    std::fs::write(eng.join("bad.toml"), "id = ").unwrap();
    let (all, problems) = load_all(Some(&dir));
    let t = all.iter().find(|m| m.id == "tclsh").unwrap();
    assert_eq!(t.name, "My Tcl");
    assert_eq!(t.source, "vault");
    assert_eq!(problems.len(), 1);
}

#[test]
fn base64_round_trip() {
    assert_eq!(
        jupyter::base64_decode("aGVsbG8gd29ybGQ=").unwrap(),
        b"hello world"
    );
    assert_eq!(jupyter::base64_decode("YQ==\n").unwrap(), b"a");
    assert_eq!(jupyter::base64_decode("YWI=").unwrap(), b"ab");
    assert!(jupyter::base64_decode("**").is_none());
}

fn fake(id: &str, fence: &str, detect: Option<&str>, priority: i32) -> Manifest {
    let mut m = parse(&format!("id='{id}'\nname='{id}'\nfences=['{fence}']\nkind='subprocess'\ncommand='x'\npriority={priority}")).unwrap();
    m.detect = detect.map(String::from);
    m
}

#[test]
fn choose_prefers_installed_then_priority() {
    let e = Engines::default();
    let all = vec![
        fake(
            "hi-missing",
            "foo",
            Some("definitely-not-a-real-tool-xyz"),
            10,
        ),
        fake("lo-ok", "foo", None, 0),
    ];
    let (m, c) = e.choose(&all, "FOO").unwrap();
    assert_eq!(m.id, "lo-ok");
    assert!(c.found);
    assert_eq!(c.alternatives, vec!["hi-missing"]);
    let only_missing = vec![fake(
        "gone",
        "bar",
        Some("definitely-not-a-real-tool-xyz"),
        0,
    )];
    let (_, c) = e.choose(&only_missing, "bar").unwrap();
    assert!(!c.found);
    assert!(e.choose(&all, "baz").is_none());
}

#[test]
fn subprocess_streams_and_reports_failure() {
    let dir = scratch_dir("engines-run");
    let mut m = fake("rv", "x", None, 0);
    m.command = Some("rustc --version".into());
    let seen = Mutex::new(String::new());
    let emit = |o: Output| {
        if let Output::Stream { text, .. } = o {
            seen.lock().unwrap().push_str(&text);
        }
    };
    let ctx = RunCtx {
        bundle: &dir,
        cell_id: "c-1",
        source: "",
        attrs: &[],
        params: &[],
        scratch: dir.join("scratch"),
        control: Arc::new(RunControl::default()),
        emit: &emit,
    };
    let out = subprocess::run(&m, &ctx);
    assert_eq!(out.status, "ok");
    assert!(seen.lock().unwrap().starts_with("rustc "));

    m.command = Some("definitely-not-a-real-tool-xyz".into());
    let out = subprocess::run(&m, &ctx);
    assert_eq!(out.status, "error");
}

#[test]
fn outputs_round_trip_and_clear() {
    let dir = scratch_dir("engines-outputs");
    outputs::begin(&dir, "c-9").unwrap();
    let img = outputs::save_file(&dir, "c-9", 1, "png", b"png").unwrap();
    assert_eq!(img, "outputs/c-9-1.png");
    let r = CellResult {
        cell_id: "c-9".into(),
        engine: "python".into(),
        executed_at: "2026-12-11T00:00:00Z".into(),
        duration_ms: 12,
        status: "ok".into(),
        execution_count: Some(3),
        commands: vec![],
        outputs: vec![Output::Image {
            path: img.clone(),
            mime: "image/png".into(),
        }],
    };
    outputs::write(&dir, &r).unwrap();
    let all = outputs::load_all(&dir);
    assert_eq!(all["c-9"].execution_count, Some(3));
    // A new run removes the old image.
    outputs::begin(&dir, "c-9").unwrap();
    assert!(!dir.join(&img).exists());
    outputs::clear(&dir, "c-9").unwrap();
    assert!(outputs::load_all(&dir).is_empty());
}

/// Needs Python + ipykernel. Run with `cargo test -- --ignored kernel`.
#[test]
#[ignore]
fn kernel_keeps_state_and_returns_rich_output() {
    let dir = scratch_dir("engines-kernel");
    let (all, _) = load_all(None);
    let e = Engines::default();
    let (m, c) = e.choose(&all, "python").unwrap();
    assert!(c.found, "ipykernel not installed");
    assert_eq!(m.id, "python");
    let req = |cell: &'static str, src: &'static str| Request {
        bundle: &dir,
        notebook: "t.tansu",
        cell_id: cell,
        source: src,
        attrs: &[],
        params: &[],
        data_dir: &dir,
    };
    let quiet = |_e: Event| {};
    let r1 = e.run(&m, &req("c-a", "x = 6 * 7\nprint('hi')"), &quiet);
    assert_eq!(r1.status, "ok", "{:?}", r1.outputs);
    let r2 = e.run(&m, &req("c-b", "x"), &quiet);
    assert!(
        matches!(&r2.outputs[0], Output::Text { text } if text == "42"),
        "{:?}",
        r2.outputs
    );
    let r3 = e.run(&m, &req("c-c", "1/0"), &quiet);
    assert_eq!(r3.status, "error");
    let r4 = e.run(
        &m,
        &req(
            "c-d",
            "import matplotlib.pyplot as plt\nplt.plot([1,2,3])\nplt.show()",
        ),
        &quiet,
    );
    assert!(
        r4.outputs.iter().any(|o| matches!(o, Output::Image { .. })),
        "{:?}",
        r4.outputs
    );
    e.shutdown_all();
}

#[test]
fn prepare_adds_params_and_wraps() {
    let spice = parse(
        "id='s'\nname='s'\nfences=['spice']\nkind='subprocess'\ncommand='x'\nparam_line='.param {name}={value}'\nparam_at='after-first-line'",
    )
    .unwrap();
    let params = vec![("R".to_string(), "22000.0".to_string())];
    assert_eq!(
        spice.prepare("title\nR1 a b {R}\n", &params),
        "title\n.param R=22000.0\nR1 a b {R}\n"
    );

    let tex = parse(
        "id='t'\nname='t'\nfences=['latex']\nkind='subprocess'\ncommand='x'\nwrap='<{cell}>'\nwrap_unless='\\documentclass'",
    )
    .unwrap();
    assert_eq!(tex.prepare("a", &[]), "<a>");
    assert_eq!(tex.prepare("\\documentclass{x}", &[]), "\\documentclass{x}");

    let py = parse(
        "id='p'\nname='p'\nfences=['plot']\nkind='jupyter'\nwrap='f({cell.json})'\nparam_line='{name} = {value}'",
    )
    .unwrap();
    assert_eq!(
        py.prepare("x = \"1\"\n", &params),
        "f(\"x = \\\"1\\\"\\n\")"
    );
    assert_eq!(py.param_code(&params).as_deref(), Some("R = 22000.0"));
}

#[test]
fn phase5_manifests_present() {
    let (all, problems) = load_all(None);
    assert!(problems.is_empty(), "{problems:?}");
    for id in [
        "sympy",
        "plot",
        "schemdraw",
        "calc",
        "param",
        "log",
        "flow-tcl",
        "pdflatex",
    ] {
        assert!(all.iter().any(|m| m.id == id), "missing {id}");
    }
}
