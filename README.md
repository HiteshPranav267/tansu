<p align="center">
  <img src="brand/banner.svg" alt="Tansu (箪笥) — Engineering is chaos. Your notes don't have to be." width="100%">
</p>

<p align="center">
  <b>A calm, local-first notebook for engineers.</b><br>
  Text, maths, runnable code, circuits and waveforms: one quiet place for all of it.
</p>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-0.1.1-BC002D?style=flat-square">
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20Android%20%7C%20iOS-1C1C1C?style=flat-square">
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
| **Edit**     | One undo for the whole notebook, cells you can cut, copy, duplicate and move, and a toolbar that docks to any side |
| **Run**      | Python (Jupyter kernels), C++, Rust, Octave, shell and TCL, run locally, with outputs saved in the notebook                       |
| **Simulate** | Verilog / SystemVerilog cells via Icarus Verilog or Verilator, with an inline waveform viewer for `.vcd` dumps                  |
| **Draw**     | Timing diagrams (WaveDrom) and state machines / flowcharts (Mermaid), written as text                                             |
| **Design**   | Register maps, state machines, filters, converters, phasors and PCB calculators, as cells or in a quick tools window              |
| **Measure**  | Serial monitor with live plots, scope and logic captures, S-parameters, packet captures, and instruments over SCPI                |
| **Attach**   | Paste or drop images, PDFs, CSVs and datasheets; they're copied into the notebook and shown inline                                |
| **Report**   | Templates for weekly reports, lab reports and meeting notes; turn a week of daily logs into a report; export to PDF, DOCX or HTML |
| **Remember** | Flashcards written inline (`Q: … :: A: …`), spaced repetition, and a daily review page                                        |
| **Keep**     | Every earlier version with a word-by-word diff, a trash you can restore from, workspaces locked with a password, and Jupyter notebooks in and out |
| **Find**     | Instant full-text search, `[[links]]`, backlinks and a command palette (`Ctrl K`)                                             |

**On the phone too**

An app for Android, iPhone and iPad keeps a full copy of your vault: read, write and review anywhere, without a
connection. Press Sync and it trades changes with your computer over your own Wi-Fi, encrypted, with nothing in between.

**Quiet by design**

- **Local-first.** No account, no server, no telemetry. Your notes never leave your machine unless you move them.
- **Plain files.** A notebook is a folder with a readable Markdown file plus its assets. Works with Git. Readable in 20 years.
- **Calm interface.** Washi-paper light theme with red ink, a Blueprint night theme, generous white space, keyboard-first.
- **Out of the way.** Close the window and Tansu waits next to the clock, with your kernels still running.

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## A look

<p align="center">
  <img src="docs/media/notebook-washi.png" width="100%" alt="A lab notebook in the Washi theme: Python cells run in a Jupyter kernel, with a sampled sine wave plotted inline and the toolbar along the top">
</p>
<p align="center"><sub>Washi: a sampling lab, run cell by cell in a Python kernel.</sub></p>

<p align="center">
  <img src="docs/media/notebook-blueprint.png" width="100%" alt="Lecture notes in the Blueprint night theme, with numbered equations, a definition callout, the outline panel and the toolbar on the left">
</p>
<p align="center"><sub>Blueprint: lecture notes with the outline open and the toolbar moved to the left.</sub></p>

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

### Install on Windows

Build the installer once, then install Tansu like any other program. You need [Rust](https://rustup.rs) (stable) and
[Node.js](https://nodejs.org) 20 or newer. The WebView2 runtime is already part of Windows 11.

```bash
git clone https://github.com/HiteshPranav267/tansu.git
cd tansu
npm install
npm run tauri build
```

The installers are written to `src-tauri/target/release/bundle/`: run `nsis/Tansu_0.1.1_x64-setup.exe` (or the `.msi`
next to it) and open Tansu from the Start menu. Windows SmartScreen may warn about an unsigned app: choose
**More info, then Run anyway**. After that Tansu needs no terminal and no Node.

Tansu is a Tauri 2 app and should build the same way on Linux and macOS, but I've only run it on Windows.

### First run

1. Press **Open vault** and pick a folder. A vault is just a folder: your notebooks go inside it, in workspaces (one
   folder each, like MSc or Internship). An empty folder is fine.
2. To look around first, open the [`sample-vault/`](sample-vault) folder from this repo: it has lecture notes,
   a testbench with a waveform, daily logs and a weekly report.
3. In an empty vault, press **New folder** in the sidebar to make your first workspace, then **New notebook**
   (`Ctrl N`). `Ctrl K` opens the command palette.
4. Press Run on a code cell. If the tool it needs isn't installed, the cell says which one to install.

### Keys worth knowing

| Key | Does |
| --- | ---- |
| `Ctrl K` | Find a notebook or run any command |
| `Ctrl Z` / `Ctrl Y` | Undo and redo, anywhere in the notebook |
| `Shift Enter` / `Ctrl Enter` | Run the cell and move on / stay |
| `Esc`, then `↑` `↓` | Leave the text and walk through the cells; `Enter` edits one |
| `Ctrl C` `X` `V` `D` | Copy, cut, paste or duplicate the selected cell |
| `Alt ↑` / `Alt ↓` | Move the selected cell |
| `Del` | Delete the selected cell, or the notebook selected in the sidebar |
| `Ctrl E` / `Ctrl .` | Split preview / focus mode |

### Phone apps

The Android and iPhone apps are built on Windows too, with no Mac, and installed from a file. The
[manual](docs/manual/tansu-mobile-manual.tex) covers both, from the first install to the first sync.

```powershell
powershell -ExecutionPolicy Bypass -File mobile\setup-tools.ps1     # once: about 1.1 GB of build tools
powershell -ExecutionPolicy Bypass -File mobile\build-android.ps1   # mobile\out\Tansu-<version>.apk
powershell -ExecutionPolicy Bypass -File mobile\build-ios.ps1       # mobile\out\Tansu-<version>.ipa
```

To pair a phone, turn on **Phone** in the computer's Settings, press **Pair a phone**, and type the address and code
it shows into the phone's Settings. Both must be on the same Wi-Fi.

### Optional engines

Tansu detects these on your machine, and each one unlocks a cell type. Without one, its cell says what to install.
After installing a tool, press **Check again** in Settings → Engines.

| Tool | Unlocks |
| ---- | ------- |
| Python + `ipykernel` | Python cells, plots, SymPy, Schemdraw |
| Icarus Verilog or Verilator | Verilog / SystemVerilog cells with waveforms |
| `g++`, Rust, Make | C++, Rust and Make cells |
| GNU Octave | Octave cells |
| `tclsh` | TCL cells |
| `ngspice` | SPICE circuits with plots |
| `typst`, `pandoc` | PDF and DOCX export |
| `git` | Version history |

### Develop

```bash
npm run tauri dev      # run with live reload; opens sample-vault/ the first time
npm run check          # type check
npm test               # frontend tests
cargo test             # Rust tests, from src-tauri/
```

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## How it's built

| Layer     | Technology                                                                         |
| --------- | ---------------------------------------------------------------------------------- |
| App shell | Tauri 2                                                                            |
| Core      | Rust: file format, file watching, search (tantivy), kernels and simulators, export |
| Interface | Svelte 5 + TypeScript, CodeMirror 6                                                |
| Rendering | markdown-it, KaTeX, Mermaid, WaveDrom                                              |
| Export    | Typst (PDF), pandoc (DOCX), HTML                                                   |
| Phones    | The same core and pages in a small native shell: Objective-C on iOS, Java on Android |

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## Documentation

| | |
| --- | --- |
| [`docs/SPEC.md`](docs/SPEC.md) | What Tansu does and how it looks: the notebook format, cell types, engine plugins |
| [`docs/manual/`](docs/manual) | Installing and syncing the phone apps (LaTeX source) |
| [`mobile/`](mobile) | The Android and iPhone shells and their build scripts |
| [`CHANGELOG.md`](CHANGELOG.md) | What changed in each version |

<p align="center"><img src="brand/divider.svg" width="60%" alt=""></p>

## License

MIT © Hitesh Pranav Reddy

<p align="center">
  <sub>箪笥 · a place for everything, and calm in the chaos.</sub>
</p>
