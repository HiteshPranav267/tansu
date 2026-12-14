use std::fs;

use serde_json::json;

use super::*;
use crate::engines::outputs::{load_all, Output};
use crate::fsutil::test_support::scratch_dir;
use crate::notebook::{parse_notebook, Cell};

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

#[test]
fn targets_are_mapped_and_the_rest_is_kept() {
    let up = |t: &str| t.starts_with('a').then(|| t.to_uppercase());
    assert_eq!(
        map_targets("x [1](ab) ![i](b) ](", up),
        "x [1](AB) ![i](b) ]("
    );
    assert_eq!(map_targets("[1](ab\nc)", up), "[1](AB\nc)");
    assert_eq!(map_targets("none", up), "none");
}

#[test]
fn imports_cells_outputs_and_attachments() {
    let d = scratch_dir("ipynb");
    let nb = json!({
        "nbformat": 4, "nbformat_minor": 5,
        "metadata": { "language_info": { "name": "python" } },
        "cells": [
            { "cell_type": "markdown", "metadata": {}, "source": ["# Lab\n", "![p](attachment:my%20plot.png)"],
              "attachments": { "my plot.png": { "image/png": PNG } } },
            { "cell_type": "markdown", "metadata": {}, "source": "Second" },
            { "cell_type": "code", "metadata": {}, "execution_count": 3, "source": ["x = 1\n", "x"],
              "outputs": [
                { "output_type": "stream", "name": "stdout", "text": ["a\n", "b\n"] },
                { "output_type": "execute_result", "metadata": {}, "execution_count": 3, "data": { "text/plain": "1" } },
                { "output_type": "display_data", "metadata": {}, "data": { "image/png": PNG, "text/plain": "fig" } },
                { "output_type": "error", "ename": "E", "evalue": "v", "traceback": ["t"] }
              ] },
            { "cell_type": "code", "metadata": {}, "source": "%%bash\nls", "outputs": [] },
            { "cell_type": "raw", "metadata": {}, "source": "as is" }
        ]
    });
    import(&nb.to_string(), &d, "Lab \"1\"", "MSc").unwrap();
    let doc = parse_notebook(&fs::read_to_string(d.join("notebook.md")).unwrap());
    let shape: Vec<String> = doc
        .cells
        .iter()
        .map(|c| match c {
            Cell::Text { source, .. } => format!("T {source}"),
            Cell::Code { lang, source, .. } => format!("{lang} {source}"),
        })
        .collect();
    assert_eq!(
        shape,
        [
            "T # Lab\n![p](assets/my%20plot.png)",
            "T Second",
            "python x = 1\nx",
            "bash ls",
            "T ````text\nas is\n````"
        ]
    );
    assert!(d.join("assets/my plot.png").is_file());

    let Cell::Code { id, .. } = &doc.cells[2] else {
        panic!()
    };
    let r = &load_all(&d)[id];
    assert_eq!(r.status, "error");
    assert_eq!(r.execution_count, Some(3));
    assert!(matches!(&r.outputs[0], Output::Stream { text, .. } if text == "a\nb\n"));
    assert!(matches!(&r.outputs[2], Output::Image { path, .. } if d.join(path).is_file()));

    // And back: the same cells, with images inside the file again.
    let back = export(&doc, &d);
    let cells = back["cells"].as_array().unwrap();
    assert_eq!(
        cells[0]["attachments"]["my plot.png"]["image/png"],
        json!(PNG)
    );
    assert_eq!(
        text_of(&cells[0]["source"]),
        "# Lab\n![p](attachment:my%20plot.png)"
    );
    assert_eq!(cells[2]["outputs"][2]["data"]["image/png"], json!(PNG));
    assert_eq!(cells[2]["outputs"][3]["output_type"], "error");
    assert_eq!(text_of(&cells[3]["source"]), "%%bash\nls");
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn rejects_what_it_cannot_read() {
    let d = scratch_dir("ipynb-bad");
    assert!(import("not json", &d, "x", "MSc").is_err());
    assert!(import(r#"{"nbformat":3}"#, &d, "x", "MSc").is_err());
    fs::remove_dir_all(&d).unwrap();
}

/// Writes the sample notebooks for a check with Jupyter's own validator:
/// `TANSU_IPYNB_OUT=<dir> cargo test ipynb_samples -- --ignored`
#[test]
#[ignore]
fn ipynb_samples() {
    let out = std::path::PathBuf::from(std::env::var("TANSU_IPYNB_OUT").unwrap());
    let root = crate::settings::sample_vault_path();
    let tree = crate::vault::scan_vault(&root).unwrap();
    for (i, p) in crate::vault::tree::list_notebooks(&tree)
        .iter()
        .enumerate()
        .filter(|(_, p)| p.ends_with(".tansu"))
    {
        let b = root.join(p);
        let doc = parse_notebook(&fs::read_to_string(b.join("notebook.md")).unwrap());
        fs::write(out.join(format!("{i}.ipynb")), export(&doc, &b).to_string()).unwrap();
    }
}
