<p align="center">
  <img src="brand/banner.svg" alt="Tansu (箪笥) — Engineering is chaos. Your notes don't have to be." width="100%">
</p>

<p align="center">
  <b>A calm, local-first notebook for engineers.</b><br>
  Text, maths, runnable code, circuits and waveforms: one quiet place for all of it.
</p>

<p align="center">
  <img alt="status" src="https://img.shields.io/badge/status-in%20development-BC002D?style=flat-square">
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-1C1C1C?style=flat-square">
  <img alt="built with" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-8C8580?style=flat-square">
  <img alt="license" src="https://img.shields.io/badge/license-MIT-E5DED6?style=flat-square&labelColor=8C8580">
</p>

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## 箪笥 · Why "Tansu"

A *tansu* is the traditional Japanese chest of drawers: simple, sturdy, with a place for everything.

Engineering work is rarely like that. Lecture notes in one app, code in another, a waveform
screenshot in Downloads, a half-written lab report somewhere in between, and a weekly update
due on Friday. The chaos is part of the job, but it doesn't have to live in your head.

Tansu is the chest of drawers for that work. Every notebook keeps its text, equations,
code, outputs, images and data together, on your own disk, in plain files you own.

> **整えて、静かに。** *Arrange things, quietly.*

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## What it does

**One notebook, every kind of engineering content**

|                    |                                                                                                                                   |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------- |
| **Write**    | Markdown with live preview, numbered KaTeX equations, callouts for definitions, formulas and common traps                         |
| **Run**      | Python (Jupyter kernels), C++, Rust, Octave, shell and TCL, run locally, with outputs saved in the notebook                       |
| **Simulate** | Verilog / SystemVerilog cells via Icarus Verilog or Verilator, with an inline waveform viewer for `.vcd` dumps                  |
| **Draw**     | Timing diagrams (WaveDrom) and state machines / flowcharts (Mermaid), written as text                                             |
| **Design**   | Register maps, state machines, filters, converters, phasors and PCB calculators, as cells or in a quick tools window              |
| **Measure**  | Serial monitor with live plots, scope and logic captures, S-parameters, packet captures, and instruments over SCPI                |
| **Attach**   | Paste or drop images, PDFs, CSVs and datasheets; they're copied into the notebook and shown inline                                |
| **Report**   | Templates for weekly reports, lab reports and meeting notes; turn a week of daily logs into a report; export to PDF, DOCX or HTML |
| **Remember** | Flashcards written inline (`Q: … :: A: …`), spaced repetition, and a daily review page                                        |
| **Keep**     | Every earlier version with a word-by-word diff, workspaces locked with a password, and Jupyter notebooks in and out                |
| **Find**     | Instant full-text search, `[[links]]`, backlinks and a command palette (`Ctrl K`)                                             |

**On the phone too**

An app for Android, iPhone and iPad keeps a full copy of your vault: read, write and review anywhere, without a
connection. Press Sync and it trades changes with your computer over your own Wi-Fi, encrypted, with nothing in between.

**Quiet by design**

- **Local-first.** No account, no server, no telemetry. Your notes never leave your machine unless you move them.
- **Plain files.** A notebook is a folder with a readable Markdown file plus its assets. Works with Git. Readable in 20 years.
- **Calm interface.** Washi-paper light theme with red ink, a Blueprint night theme, generous white space, keyboard-first.

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## A look

<p align="center">
  <img src="docs/media/notebook-washi.png" width="100%" alt="A lab notebook in the Washi theme: Python cells run in a Jupyter kernel, with a sampled sine wave plotted inline">
</p>
<p align="center"><sub>Washi: a sampling lab, run cell by cell in a Python kernel.</sub></p>

<p align="center">
  <img src="docs/media/notebook-blueprint.png" width="100%" alt="Lecture notes in the Blueprint night theme, with numbered equations, a definition callout and the outline panel">
</p>
<p align="center"><sub>Blueprint: lecture notes with numbered equations and the outline open.</sub></p>

<p align="center">
  <img src="docs/media/graph-blueprint.png" width="100%" alt="The graph view: each folder is drawn as a chip, its notebooks as pins, and the links between them as circuit board traces">
</p>
<p align="center"><sub>The graph: folders are chips, notebooks are pins, links are traces.</sub></p>

<p align="center">
  <img src="docs/media/phone-washi.png" width="100%" alt="The phone app: the list of notebooks, a code cell with its saved plot, and the review page with cards due">
</p>
<p align="center"><sub>On the phone: the same notebooks, with outputs saved on the computer.</sub></p>

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## A notebook on disk

```
Week 03 Report.tansu/
├── notebook.md     # your content: text, code cells, links, flashcards
├── meta.json       # title, tags, dates, revision
├── assets/         # images, PDFs, CSVs, waveforms you added
└── outputs/        # saved results of code cells
```

Inside `notebook.md`, code cells are ordinary fenced blocks:

````markdown
## Counter testbench

The counter wraps at 15, see equation (1): $N_{max} = 2^n - 1$.

```systemverilog {#c-91bd top=tb_counter}
module tb_counter; /* ... */ endmodule
```

Q: What causes metastability? :: A: A setup or hold time violation on a flip-flop input.
````

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## Getting started

### Install

Prebuilt installers will be on the [Releases](../../releases) page from v0.1.

### Build from source

Requires [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 20+, and on Windows the WebView2 runtime (preinstalled on Windows 11).

```bash
git clone https://github.com/<your-username>/tansu.git
cd tansu
npm install
npm run tauri dev      # run in development
npm run tauri build    # build an installer
```

**Phone apps** are built on Windows too, no Mac needed, and installed from a file. The
[manual](docs/manual/tansu-mobile-manual.tex) covers Android and iPhone, from the first install to the first sync.

```powershell
powershell -ExecutionPolicy Bypass -File mobile\setup-tools.ps1     # once: about 1.1 GB of build tools
powershell -ExecutionPolicy Bypass -File mobile\build-android.ps1   # mobile\out\Tansu-<version>.apk
powershell -ExecutionPolicy Bypass -File mobile\build-ios.ps1       # mobile\out\Tansu-<version>.ipa
```

**Optional engines** (Tansu detects them; each one unlocks a cell type):
Python + `ipykernel` · Icarus Verilog / Verilator · `g++` · GNU Octave · `tclsh` · `ngspice` · `typst` · `pandoc` · `git` (version history)

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## How it's built

| Layer     | Technology                                                                         |
| --------- | ---------------------------------------------------------------------------------- |
| App shell | Tauri 2                                                                            |
| Core      | Rust: file format, file watching, search (tantivy), kernels and simulators, export |
| Interface | Svelte 5 + TypeScript, CodeMirror 6                                                |
| Rendering | markdown-it, KaTeX, Mermaid, WaveDrom                                              |
| Export    | Typst (PDF), pandoc (DOCX), HTML                                                   |
| Phones    | The same core and pages in a small native shell, Objective-C on iOS, Java on Android |

See [`docs/SPEC.md`](docs/SPEC.md) for the full design.

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## Roadmap

- [x] **0** App shell, themes, open a vault
- [x] **1** Notebook format, editor, maths, images
- [x] **2** Search, command palette, links and backlinks
- [x] **3** Runnable Python and shell cells
- [x] **4** Verilog + waveform viewer, C++/Rust, diagrams, CSV, PDF
- [x] **5** Sliders, SPICE, SymPy, plot presets, unit calculator, logs
- [x] **6** Templates, tasks, weekly reports, export, citations, part cards
- [x] **7** Flashcards and daily review
- [x] **8** Lab tools: serial monitor, scope and logic captures, S-parameters, packets, 3D, KiCad
- [x] **9** Toolkits: registers, FSMs, filters, power, devices, instruments
- [x] **10** Jupyter import/export, history, graph view, encryption, installers
- [ ] **11** Phone and tablet apps with local sync

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## License

MIT © Hitesh Pranav Reddy

<p align="center">
  <sub>箪笥 · a place for everything, and calm in the chaos.</sub>
</p>
