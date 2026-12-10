//! Round-trip tests: parse → serialize must give back identical text.

use super::model::Cell;
use super::*;

fn round_trip(text: &str) {
    let doc = parse_notebook(text);
    assert_eq!(
        serialize(&doc),
        text,
        "round trip failed for:\n{text:?}\n{doc:#?}"
    );
    // Through JSON too, as the frontend sends it back.
    let json = serde_json::to_string(&doc).unwrap();
    let back: Document = serde_json::from_str(&json).unwrap();
    assert_eq!(serialize(&back), text);
}

#[test]
fn dev_vault_notebooks_round_trip() {
    let root = crate::settings::dev_vault_path();
    let mut seen = 0;
    for rel in [
        "MSc/DSP/Lecture 05.tansu/notebook.md",
        "Internship/Week 03 Report.tansu/notebook.md",
        "Personal/Verilog/Counter Testbench.tansu/notebook.md",
    ] {
        let text = std::fs::read_to_string(root.join(rel)).unwrap();
        round_trip(&text);
        seen += 1;
    }
    assert_eq!(seen, 3);
}

#[test]
fn tricky_inputs_round_trip() {
    let cases = [
        "",
        "\n",
        "just text",
        "just text\n",
        "\n\n  \n",
        "---\ntitle: x\n---\n",
        "---\ntitle: x\n---\nbody",
        "---\nnot closed\nbody\n",
        "a\n+++\nb\n",
        "a\n\n+++\n\nb\n\n+++\n\nc",
        "+++\nstarts with sep\n",
        "a\n+++\n+++\nb\n",
        "+++   \nsep with spaces\n",
        "```python {#c-1}\nprint(1)\n```\n",
        "```python {#c-1}\nprint(1)\n```",
        "```python {#c-1}\n```\n",
        "```python {#c-1}\n\n```\n",
        "```python {#c-1}\nunclosed",
        "```python {#c-1}\nunclosed\n",
        "text\n```py {#a}\nx\n```\n```py {#b}\ny\n```\nmore\n",
        "```py {#a}\nx\n```\n+++\ntext\n",
        "intro\n\n```text\nplain fence, not a cell\n+++\n```\n\nafter\n",
        "````md\n```python {#c-9}\ninside a plain fence\n```\n````\n",
        "~~~verilog {#c-2 top=tb}\nmodule m; endmodule\n~~~~\n",
        "```systemverilog {#c-91bd top=tb_counter args=\"-g2012 -Wall\"}\nx\n```\n",
        "```python {#c-1}\n```` not a close\n```\n",
        "   ```python {#c-1}\nindented opener is plain text\n   ```\n",
        "trailing spaces   \n\n```py {#a}   \nx\n```   \n\n",
        "\u{feff}bom first\n",
        "crlf\r\n\r\n```py {#a}\r\nx\r\n```\r\n",
        "mixed\r\nendings\n",
        "Q: What causes metastability? :: A: Setup/hold violation\n- [ ] task @due(2027-02-14)\n",
    ];
    for case in cases {
        round_trip(case);
    }
}

#[test]
fn parses_cells_and_headers() {
    let doc = parse_notebook(
        "---\ntitle: T\ntags: [a, b]\n---\n\n# Hi\n\n```verilog {#c-91bd top=tb_counter}\nmodule m;\n```\n\nbye\n+++\nnext\n",
    );
    let info = FrontInfo::from_raw(doc.front_matter.as_deref());
    assert_eq!(info.title.as_deref(), Some("T"));
    assert_eq!(info.tags, ["a", "b"]);

    assert_eq!(doc.cells.len(), 4);
    match &doc.cells[0] {
        Cell::Text { source, lead, .. } => {
            assert_eq!(source, "# Hi");
            assert_eq!(lead.as_deref(), Some("\n"));
        }
        c => panic!("{c:?}"),
    }
    match &doc.cells[1] {
        Cell::Code {
            lang,
            id,
            attrs,
            source,
            ..
        } => {
            assert_eq!(lang, "verilog");
            assert_eq!(id, "c-91bd");
            assert_eq!(attrs, &[("top".to_string(), "tb_counter".to_string())]);
            assert_eq!(source, "module m;");
        }
        c => panic!("{c:?}"),
    }
    assert!(
        matches!(&doc.cells[3], Cell::Text { sep: Some(s), source, .. } if s == "+++\n" && source == "next")
    );
}

#[test]
fn editing_only_rewrites_the_changed_cell() {
    let text = "intro  \n\n```py {#a}\nx = 1\n```\n\nend\n";
    let mut doc = parse_notebook(text);
    if let Cell::Code { source, .. } = &mut doc.cells[1] {
        *source = "x = 2\ny = 3".into();
    }
    assert_eq!(
        serialize(&doc),
        "intro  \n\n```py {#a}\nx = 2\ny = 3\n```\n\nend\n"
    );
}

#[test]
fn removing_a_code_cell_joins_text_with_a_separator() {
    let mut doc = parse_notebook("one\n\n```py {#a}\nx\n```\n\ntwo\n");
    doc.cells.remove(1);
    assert_eq!(serialize(&doc), "one\n\n+++\n\ntwo\n");
    // ...and it parses back to two text cells.
    assert_eq!(parse_notebook(&serialize(&doc)).cells.len(), 2);
}

#[test]
fn new_cells_get_canonical_text() {
    let doc = Document {
        bom: false,
        crlf: false,
        front_matter: Some("---\ntitle: New\n---\n".into()),
        cells: vec![
            Cell::Text {
                sep: None,
                lead: None,
                source: "# New".into(),
                trail: None,
            },
            Cell::Code {
                lang: "python".into(),
                id: "c-0001".into(),
                attrs: vec![("args".into(), "a b".into())],
                source: "print('hi')".into(),
                raw: None,
            },
            Cell::Text {
                sep: None,
                lead: None,
                source: "done".into(),
                trail: None,
            },
        ],
    };
    let text = serialize(&doc);
    assert_eq!(
        text,
        "---\ntitle: New\n---\n\n# New\n\n```python {#c-0001 args=\"a b\"}\nprint('hi')\n```\n\ndone\n"
    );
    round_trip(&text);
}

#[test]
fn header_change_and_fence_growth() {
    let mut doc = parse_notebook("```py {#a}\nx\n```\n");
    if let Cell::Code { lang, source, .. } = &mut doc.cells[0] {
        *lang = "python".into();
        *source = "s = '''\n```\n'''".into();
    }
    let text = serialize(&doc);
    assert_eq!(text, "````python {#a}\ns = '''\n```\n'''\n````\n");
    round_trip(&text);
}

#[test]
fn appending_after_text_without_newline() {
    let mut doc = parse_notebook("no newline at end");
    doc.cells.push(Cell::Code {
        lang: "py".into(),
        id: "b".into(),
        attrs: vec![],
        source: "x".into(),
        raw: None,
    });
    assert_eq!(serialize(&doc), "no newline at end\n```py {#b}\nx\n```\n");
}

#[test]
fn crlf_is_preserved_after_edits() {
    let mut doc = parse_notebook("a\r\n\r\n```py {#a}\r\nx\r\n```\r\n");
    assert!(doc.crlf);
    if let Cell::Code { source, .. } = &mut doc.cells[1] {
        *source = "y".into();
    }
    assert_eq!(serialize(&doc), "a\r\n\r\n```py {#a}\r\ny\r\n```\r\n");
}

#[test]
fn markdown_files_are_one_text_cell() {
    let text =
        "---\ntitle: R\n---\n# List\n\n```py {#a}\nnot a cell in .md\n```\n+++\nstill one cell\n";
    let doc = parse_markdown_file(text);
    assert_eq!(doc.cells.len(), 1);
    assert_eq!(serialize(&doc), text);
}
