# Tansu — Product Spec

## 1. Purpose
A single-user, offline desktop notebook for engineering work:
- **MSc** lecture notes, assignments, lab reports, paper reading notes, thesis notes
- **Internship** daily work log, meeting notes, weekly report to manager
- **Self-study** coding (Python, C++, Rust), digital design (Verilog/SystemVerilog),
  circuits, signals, maths, exam prep (flashcards)

Must handle text, maths, code that runs locally, diagrams, images, PDFs, data files,
and waveforms, all inside one notebook, and export clean documents to share.

## 2. Vault and workspaces
- A **vault** is a folder on disk. Top-level folders are **workspaces**
  (default: `MSc`, `Internship`, `Personal`). Each workspace can have its own templates
  (`<workspace>/.tansu/templates/`).
- App settings live in the OS app-data dir, not the vault. Vault-level settings in
  `<vault>/.tansu/config.json`.
- Users can create plain folders inside workspaces to organise notebooks.

## 3. The `.tansu` notebook format
A notebook is a **folder** whose name ends in `.tansu`; the app shows it as one file.

```
Week 03 Report.tansu/
├── notebook.md     # the content (human-readable, git-friendly)
├── meta.json       # id, title, created, modified, template, tags, revision count
├── assets/         # copied-in images, PDFs, CSVs, .vcd, datasheets, any file
└── outputs/        # saved outputs of code cells: <cell-id>.json (+ image files)
```

### notebook.md
- Starts with YAML front matter (`title`, `tags`, `workspace`, optional `due`).
- **Text cells** are ordinary Markdown between code cells. Separate consecutive text
  cells with a line containing only `+++`.
- **Code / special cells** are fenced blocks with a language and an id:

````
```python {#c-7f3a}
import numpy as np
```

```verilog {#c-91bd top=tb_counter}
module tb_counter; ... endmodule
```

```wavedrom {#c-02aa}
{ signal: [{ name: "clk", wave: "p...." }] }
```
````

- Assets are referenced by relative path: `![scope capture](assets/scope-01.png)`,
  `[[pdf:assets/datasheet.pdf#page=4]]`, `[[csv:assets/run1.csv]]`, `[[vcd:assets/dump.vcd]]`.
- Links to other notebooks: `[[Week 02 Report]]`, `[[MSc/DSP/Lecture 05#Z-transform]]`.
- Flashcards anywhere in text: `Q: What causes metastability? :: A: Setup/hold violation ...`
- Tasks: `- [ ] Send report to manager @due(2027-02-14)`
- Callouts: `> [!note]`, `> [!def]`, `> [!formula]`, `> [!trap]`, `> [!result]`, `> [!todo]`
- Parser/serializer must round-trip exactly (no reformatting of user text).

### outputs/<cell-id>.json
`{ "cell_id", "engine", "executed_at", "duration_ms", "status", "outputs": [ {type: "stream"|"image"|"table"|"error"|"waveform"|"html", ...} ] }`
Images referenced as files in `outputs/`. Outputs show on reopen without re-running.

### Compatibility
- Import `.ipynb` → `.tansu` (cells, outputs, attachments). Export `.tansu` → `.ipynb` (best effort).
- Open plain `.md` files as single-text-cell notebooks (read/write in place).

## 4. Cell types
| Cell | Fence lang | Engine | Output |
|---|---|---|---|
| Text | (markdown) | built in | Markdown + KaTeX + callouts + embeds |
| Python | `python` | Jupyter kernel (ipykernel) | stdout, rich (PNG/SVG plots, HTML tables), errors |
| Octave | `octave` | Jupyter octave_kernel, else `octave-cli` subprocess | as above |
| C++ | `cpp` | `g++` compile + run (subprocess) | stdout/stderr, compile errors |
| Rust | `rust` | `rustc` compile + run | stdout/stderr |
| Verilog / SV | `verilog`, `systemverilog` | `iverilog` + `vvp` (or `verilator`) | log + inline VCD waveform viewer if a dump is produced |
| Shell / TCL | `shell`, `powershell`, `tcl` | subprocess | stdout/stderr |
| Mermaid | `mermaid` | built in | diagram (themed) |
| WaveDrom | `wavedrom` | built in | timing diagram (themed) |
| Math block | `$$ ... $$` in text | KaTeX | auto-numbered equation |
| Table | `table` (CSV inside) or `[[csv:...]]` | built in | sortable table + quick line/bar/scatter plot toggle |
| Embed | `[[pdf:...]]`, images, any file | built in | PDF page viewer, image with caption, file chip that opens in OS default app |
| SPICE | `spice` | `ngspice -b` | log + transient / DC / AC plots parsed from `.raw` (Bode magnitude/phase for AC) |
| Symbolic maths | `sympy` | Python kernel with SymPy pretty printing | LaTeX-rendered results |
| Plot | `plot` | Python kernel (matplotlib / python-control presets) | presets: `bode`, `pole-zero`, `step`, `nyquist`, `root-locus`, `xy` from a transfer function or data |
| Circuit drawing | `schemdraw` | Python kernel + Schemdraw | SVG schematic, theme-aware |
| Serial monitor | `serial` | built-in Rust serial port reader | live log + live plot of numeric fields; "Save capture" writes CSV to `assets/` |
| Build & flash | `firmware` | PlatformIO / arm-none-eabi-gcc (engine manifest) | build log, size report, flash result |
| Unit calculator | `calc` | built in (Rust, unit-aware) | results with units, e.g. `tau = 10kΩ * 4.7µF` → `47 ms` |
| Log viewer | `log` or `[[log:...]]` | built in | Vivado / gcc / simulator logs with errors, critical warnings, warnings highlighted and counted; jump list |
| Make / TCL flow | `flow` | subprocess (`make`, `tclsh`, `vivado -mode batch` via manifest) | streamed log (rendered with the log viewer) + produced reports |
| Typst / LaTeX | `typst`, `latex` | Typst (built in); LaTeX if `tectonic`/`pdflatex` present | rendered PDF/SVG block |
| Touchstone | `[[sparam:assets/x.s2p]]` | built in parser | S-parameter dB/phase plots + Smith chart |
| Scope / logic capture | `[[scope:assets/x.csv]]`, `[[logic:assets/x.sr]]` | built in parsers | zoomable traces with cursors (Δt, frequency, Vpp) |
| KiCad | `[[kicad:assets/board.kicad_pcb]]` | `kicad-cli` export to SVG | schematic / PCB snapshot, refresh button |
| 3D model | `[[3d:assets/part.stl]]` (STL, STEP via conversion) | built in (three.js) | orbit/zoom viewer |
| Packet capture | `[[pcap:assets/x.pcap]]` | built in parser (or `tshark` if present) | packet table with filter |

Most of these are provided through the **engine plugin system** (section 4a); only the
renderers for output types are built into the app.

Each runnable cell has: Run (Shift+Enter), Run All, Clear output, Interrupt, Restart kernel,
execution counter, duration, and status dot. One kernel per notebook per language.
Missing engines show an "engine not found — install X" card.

## 4a. Engine plugin system
Tansu must stay open to any engineering tool. Cell types are provided by **engines**
described in TOML manifests, so new tools can be added without changing app code.

- Locations: built-in manifests shipped in the app (`src-tauri/engines/*.toml`) and user
  manifests in `<vault>/.tansu/engines/*.toml` (user ones override built-in ones by `id`).
- Manifest fields:

```toml
id        = "ngspice"
name      = "SPICE (ngspice)"
fences    = ["spice", "cir"]           # code fences handled by this engine
kind      = "subprocess"               # "subprocess" | "jupyter" | "builtin"
command   = "ngspice -b -r {out}/result.raw {file}"
file_ext  = ".cir"                     # cell source is written to a temp file with this ext
cwd       = "notebook"                 # run in the notebook folder so assets/ resolve
detect    = "ngspice --version"        # how to check the tool is installed
install_hint = "Install ngspice and add it to PATH: https://ngspice.sourceforge.io"
timeout_s = 120
outputs   = [                           # which built-in parsers/renderers to apply
  { type = "stream" },
  { type = "spice-raw", glob = "{out}/*.raw" },
]
attrs     = ["top", "args"]            # allowed {#id key=value} cell attributes, passed as {attr.top}
```

- Built-in output types (renderers in the frontend, parsers in Rust): `stream`, `image`
  (png/svg glob), `table` (csv), `plot` (series JSON), `waveform` (vcd), `spice-raw`,
  `touchstone`, `log` (error/warning highlighting via regex sets per tool), `pdf`, `html`
  (sanitised), `latex`.
- Jupyter engines name a kernel (`kernel = "python3"`) instead of a command.
- Settings → Engines lists every engine, its detected status/version, and a "Test" button.
- Safety: engines run only when the user presses Run; the exact command is shown in the cell's
  info popover; no shell interpolation of cell text (arguments passed as an array).
- Ship built-in manifests for: python, octave, cpp, rust, iverilog, verilator, ngspice,
  platformio, arm-gcc, make, tclsh, vivado-batch, yosys, typst, tectonic, kicad-cli, tshark.

## 5. Features
### Core
- Live-preview editor (renders as you type), split source/preview toggle
- Sidebar file tree with workspace switcher; subject folders get a colour "wire" dot
- Paste/drag images, screenshots, PDFs, CSVs, VCDs → copied into `assets/`
- ⌘K command palette: fuzzy search notebooks, headings, full text, and commands
- Full-text search (tantivy) across text, code, and OCR-free asset names
- `[[links]]`, backlinks panel, outline panel, tags
- Focus mode, dark/light themes, fully keyboard-driven
- Autosave + snapshots; "Revision" counter in the title block

### Work & reports (internship / MSc)
- **Templates:** Weekly Report, Daily Log, Meeting Notes, Lab Report, Lecture Notes,
  Paper Notes, Experiment Log. Template = an `.tansu` in the templates folder with
  `{{date}}`, `{{week}}`, `{{title}}` placeholders.
- **Daily log → weekly report:** daily log entries (one notebook per day or one per week
  with dated sections) are compiled by a command into a new Weekly Report notebook
  grouping Done / In progress / Blockers / Next week, pulling tasks and `[!result]` callouts.
- **Tasks view:** all `- [ ]` across the vault, filter by workspace, due date, This Week.
- **Export:** PDF via Typst (two styles: Blueprint and Clean Print, with title block,
  page numbers, numbered equations and figures), DOCX via pandoc if installed, HTML.
  Export a single notebook or a selection (e.g. a whole week).
- **Citations:** a vault `references.bib`; `[@key]` in text; bibliography on export.
- **Version history:** optional built-in git for the vault: auto-commit snapshots,
  "View history" per notebook with a diff view. The repository is `<vault>/.git`, made by the
  installed `git` and never pushed. `outputs/` and password-locked workspaces stay out of it.
- **Locked workspaces:** a password turns a workspace folder into one encrypted file,
  `<vault>/.tansu/locked/<name>.tlock`, and back. Key: Argon2id (64 MiB, 3 passes) of the password;
  data: XChaCha20-Poly1305 in 256 KiB chunks. The layout is described in
  `src-tauri/src/locking/archive.rs`. While unlocked, the notes are ordinary files on disk.

- **Graph view:** links between notebooks drawn like a PCB: folders are chips, notebooks are
  pins, links are traces; pointing at a notebook highlights its net.

### Study
- **Inline flashcards** collected from all notebooks into decks by workspace/tag
- **SRS** (SM-2): grades Again/Hard/Good/Easy (keys 1–4). Every grade is a line in
  `<vault>/.tansu/reviews.jsonl` (append-only, the source of truth); SQLite is a cache replayed from it
- **Review bench:** cards due (seven-segment style counter), notebooks not opened in
  14+ days, tasks due this week, 12-week activity heatmap
- **Mistake log:** `> [!trap]` callouts and tagged wrong answers, grouped by type
  (a trap's first `#tag`, or the type picked after grading a card Again)

### Engineering knowledge
- **Component cards:** a notebook type for a part (e.g. `LM358`, `IRF540N`): pinout image,
  key specs table, datasheet PDF, notes. Reference it anywhere with `[[part:LM358]]` to show
  a compact hover card.
- **Formula & constants library:** `<vault>/.tansu/library.toml` defines constants
  (`k_B`, `q`, `eps0`, own values) and named formulas; usable in `calc` cells and shown as
  hover cards when referenced in text (`{{q}}`).

### Interactive parameters
- `param` cells (or inline `{{R = slider(1k, 100k, 10k, log)}}`) define named parameters
  shown as sliders, number inputs or dropdowns. Python / plot / SPICE / calc cells that use
  a parameter re-run automatically (debounced, ~200 ms) when it changes, so plots update live.
- Parameter values are saved in `meta.json`; "Reset to defaults" restores the declared values.

### Domain toolkits
Built as engines, cell types or small tools, all following the plugin system.

**Digital design**
- **Register map editor** (`regmap` cell, YAML/table inside): registers, offsets, bit fields,
  access (RW/RO/W1C), reset values. Renders a bit-field diagram and table; generates a
  C header, an SV package and Markdown docs into `outputs/`.
- **Number format converter** (`numfmt` cell / palette command): hex ↔ binary ↔ unsigned ↔
  signed ↔ fixed-point Qm.n ↔ IEEE-754 half/single/double, with a clickable bit view.
- **FSM designer** (`fsm` cell): states/transitions written as text (or edited visually);
  renders a diagram and generates Verilog (Moore or Mealy, one-hot or binary encoding).
- **Synthesis & timing report viewer** (`[[report:...]]`): parses Vivado / Yosys / OpenSTA
  utilisation and timing summaries into tables; worst negative slack, failing paths
  highlighted.
- **Netlist schematic** (`netlist` engine: Yosys + netlistsvg): gate/RTL-level diagram of a module.

**Power electronics**
- **Converter calculators** (`converter` cell): buck, boost, buck-boost, flyback: duty cycle,
  inductor/capacitor sizing, ripple, conduction and switching loss estimates.
- **LTspice import**: `[[ltspice:assets/x.raw]]` plots; `.asc` shown as a schematic snapshot where possible.

**Power systems**
- **Phasor cell** (`phasor`): define voltages/currents, draws phasor diagrams, 3-phase helpers
  (line/phase, sequence components).
- **Per-unit calculator** and **load flow** (pandapower via the Python kernel) with bus/line result tables.

**Machines & EV**
- **Motor/transformer calculators:** equivalent circuits, torque-speed curves, efficiency.
- **Battery pack calculator:** series/parallel config, capacity, energy, discharge curves.

**Signals & communication**
- **Filter designer** (`filter` cell): Butterworth, Chebyshev I/II, elliptic, FIR (window,
  Parks-McClellan); magnitude/phase/group-delay plots, pole-zero plot; coefficients exported
  as Python, C arrays and Verilog constants (fixed-point option).
- **Comms plots** presets: constellation, eye diagram, BER vs Eb/N0 curves.
- **Antenna patterns:** polar plots from data or formulas.

**Devices**
- **Device curves:** MOSFET/BJT I-V and transfer curves from model parameters; simple
  energy band diagrams.

**Lab bench**
- **Instrument control** (`scpi` cell, PyVISA / pyvisa-py): send SCPI commands to
  oscilloscopes, PSUs, DMMs, function generators; fetch waveforms/measurements as tables and
  plots saved into `assets/`. Shows the connected instrument's `*IDN?`.

**Quick tools** (palette commands and `calc` helpers)
- PCB trace width (IPC-2221) and microstrip impedance, voltage divider finder (nearest E-series
  pair), E12/E24/E96 picker, resistor colour code, unit conversions, wire gauge.

### Later
- Truth table / K-map generator from a Boolean expression
- Optional AI actions (summarise, make flashcards) using a user-provided API key, off by default

## 6. UI design prompt (the look)
**Aesthetic: "Calm in the chaos".** Engineering is chaotic (deadlines, logs, waveforms,
half-finished experiments); Tansu should feel like opening a well-kept chest of drawers in
a quiet room. Japanese minimalism (washi paper, red ink, generous white space, a hint of
sakura) meets engineering-drawing precision (mono labels, title block, faint grid).
It must NOT look like a generic SaaS dashboard.

- **Default theme "Washi" (light):** paper `#FAF8F3` background, `#FFFFFF` surfaces, ink
  `#1C1C1C`, muted `#8C8580`, hairlines `#E5DED6`, a very faint 24px grid `#EFEAE2` in the
  editor canvas only.
- **Colours:** primary **red `#BC002D`**, used sparingly (active item, links, focus ring,
  logo, the `整` seal). Sakura `#F4C7D0` / `#FBE9EC` for selection and soft highlights.
  Green `#3E7D5A` success, amber `#B7791F` due/warnings, red `#BC002D` errors (with icon,
  never colour alone). Subject dots: red, indigo `#3B4A8C`, moss `#5B7A4A`, ochre `#B7791F`, plum `#8A4F7D`.
- **Night theme "Blueprint" (dark):** navy `#0B1622`, grid `#12233A` / major `#16304D`,
  cyan `#5CC8FF` primary, amber `#FFB547`, green `#7CFFB2`, red `#FF6B6B`, text `#DCE7F2`,
  muted `#7F93A8`.
- **Shapes:** 1px hairline borders, ≤2px radius; panels look like boxes on a drawing sheet.
  Lots of white space; no shadows except a soft 1px one on popovers.
- **Sakura motifs:** a small blossom sprig and a few slowly drifting petals appear only in
  calm moments: splash/About, empty states, "all cards reviewed", end of a weekly report
  export. Never in the working editor. Respect `prefers-reduced-motion`. Brand art is in `brand/`.
- **Japanese accents:** Shippori Mincho B1 for a few short phrases, e.g. empty vault:
  "整えて、静かに。" (Arrange things, quietly.)
- **Type:** JetBrains Mono for UI labels (uppercase, 11–12px, letter-spacing 0.08em);
  IBM Plex Sans 16px/1.7 body, max width ~780px; JetBrains Mono 14px code.
  H1 is preceded by a mono tag like `SHEET 03 / INTERNSHIP`.

**Layout**
1. Left rail (48px): Vault, Search, Tasks, Review, Graph, Settings. Active icon has a red edge marker.
2. Sidebar (260px, collapsible): workspace switcher at top; file tree with schematic-trace
   connector lines and junction dots; subject colour dots.
3. Main: the notebook. Cells stack vertically with a thin left gutter showing cell type tag
   (`TXT`, `PY [3]`, `SV`, `WAVE`) and a status dot. Hovering a cell shows a small toolbar
   (Run, Move, Delete, Change type). A `+` between cells inserts a new cell with a type picker.
4. Right panel (300px, toggleable): Outline, Backlinks, Assets, Flashcards, Properties.
5. Top bar: mono breadcrumb (`VAULT / INTERNSHIP / WEEK 03 REPORT`), centred
   `⌘K  Search or run command…`, kernel status and git status on the right.
6. Status bar like an instrument readout: words, cells, kernel `PY ● IDLE`, `CARDS DUE: 14` (amber), Ln/Col.
7. Engineering **title block** bottom-right of each notebook (title, workspace, revision, date);
   fades while typing; also printed on PDF export.

**Cells' look**
- Code cells: inset darker panel, language tag top-left, Run ▶ top-right, output below in
  a terminal-style pane; plots rendered on the dark theme.
- Waveform viewer: clean ink traces on the grid (red for the selected signal; cyan in Blueprint), zoom/pan, cursor with time readout,
  signal list on the left.
- Mermaid/WaveDrom themed to match (hairline ink lines, mono labels; theme-aware).
- Equations auto-numbered "(3)" in mono on the right.
- Callouts have a mono tab like a component designator (`DEF-1`, `TRAP-2`).
- Images get a mono caption "FIG 2 — …"; PDFs show as a framed page with a scrubber.

**Key screens:** Notebook editor; ⌘K palette; Tasks view (This Week / Overdue / by workspace);
Review bench + flashcard session (full-screen card, 3D flip, hardware-key style grade buttons
AGAIN/HARD/GOOD/EASY); Template picker (cards drawn like drawing-sheet thumbnails);
Export dialog with live PDF preview; empty state = blank drawing sheet with "Open vault".

**Motion:** 120–200ms ease-out, mechanical. Save = brief thin red line drawn along the top bar, like a brush stroke.

**Avoid:** gradients, glassmorphism, emoji icons, bubbly rounded cards, default component-library styling.
All text meets WCAG AA contrast.

## 7. Build plan
Each milestone ends with a running app, passing checks, and a commit.

| Milestone | Deliverable |
|---|---|
| 0 | Check environment. Scaffold Tauri 2 + Svelte 5 + TS. Git init + `.gitignore`. Theme tokens, fonts, app shell (rail, sidebar, top bar, status bar, empty state). Create `dev-vault/` with 3 sample notebooks. Open a vault and show the tree. |
| 1 | `.tansu` parser/serializer with round-trip tests. Open/edit/save text cells in CodeMirror with live preview: Markdown, KaTeX (numbered), callouts, highlighted code (not runnable yet). Paste/drag images into `assets/`. Autosave + snapshots. Title block. |
| 2 | tantivy search, ⌘K palette, `[[links]]` + backlinks, outline, tags, new notebook / rename / move. |
| 3 | **Engine plugin system** (manifest loader, detection, Settings → Engines, output-type registry). Runnable cells on top of it: Python via Jupyter kernel (rich outputs, plots), shell/PowerShell/TCL subprocess. Outputs saved to `outputs/` and shown on reopen. Kernel status, interrupt, restart. |
| 4 | Engineering cells: Mermaid, WaveDrom, Verilog/SV (iverilog/verilator) with VCD waveform viewer, C++ and Rust compile-and-run, CSV table + quick plot, PDF viewer, Octave. |
| 5 | Analysis cells: **interactive parameters/sliders**, SPICE (ngspice) with plots, SymPy, plot presets (Bode, pole-zero, step, Nyquist, root locus), Schemdraw, unit calculator, formula & constants library, log viewer, Make/TCL flow cell, Typst/LaTeX cell. |
| 6 | Templates, tasks view, daily log → weekly report, export (Typst PDF in two styles, DOCX via pandoc, HTML), citations, component cards. |
| 7 | Flashcards + SRS + review bench + heatmap + mistake log. |
| 8 | Lab & hardware: serial monitor with live plot, build & flash, scope/logic capture import with cursors, Touchstone + Smith chart, KiCad preview, 3D model viewer, pcap viewer. |
| 9 | Domain toolkits: register map editor, number format converter, FSM designer, synthesis/timing report viewer, netlist schematic, filter designer, comms plots, converter/phasor/per-unit/load-flow/machine/battery calculators, device curves, instrument control (SCPI), quick PCB tools. |
| 10 | `.ipynb` import/export, vault git history with diffs, graph view, workspace encryption, theme polish, installer build (`tauri build` → `.msi`). |
| 11 | **Mobile companion (iOS + Android) + local sync**, see 7a. |

## 7a. Mobile companion and local sync
- **App:** the same Svelte pages and Rust core as the computer app, with a phone layout (one column, tabs) and a
  tablet layout. The core is built without the `desktop` feature (no Tauri, no engines, no git), and a small native
  shell shows the pages in the system's web view: `mobile/ios` (Objective-C) and `mobile/android` (Java). Native
  installed apps, not web apps.
- **Install:** iOS is sideloaded with **SideStore** (free Apple ID, 7-day refresh). Android installs a signed `.apk`
  directly, with no refresh. No app stores. The manual is `docs/manual/tansu-mobile-manual.tex`.
- **Build:** on Windows, without a Mac and without a build service: `mobile/setup-tools.ps1` once, then
  `mobile/build-android.ps1` and `mobile/build-ios.ps1`. The `.ipa` carries no Apple signature; SideStore adds one.
  Every `.apk` uses the same signing key so updates install over the old version. The key is kept in the user's own
  folder, never in the repo.
- **Vault on the device:** kept in the app's private storage on both platforms, and out of cloud backups.
- **Offline first:** each device keeps a full copy of the vault and works with no network at all.
  Read notebooks, create notebooks, edit cells, review flashcards, view saved outputs. Runnable cells
  show their last saved output with a "run on laptop" note (desktop engines don't run on mobile).
- **Sync:** peer-to-peer over the local network only (same Wi-Fi or phone hotspot; no internet, no cloud), off until
  turned on in the computer's settings. The desktop app hosts the sync endpoint while open; the phone triggers sync
  manually. One-time pairing with a short-lived code; after that every connection is authenticated and encrypted
  with the paired key.
  - A per-file hash manifest with the last synced state decides: changed on one side → copy across; changed on both →
    keep both. The computer's version keeps the name; the phone's becomes `<name> (phone YYYY-MM-DD)`.
  - Review history is joined, not replaced.
  - A file deleted on one side moves to `.tansu/trash/<date>/` on the other. If more than half of one side would go,
    the phone asks first.
  - Workspaces with a password travel only in their encrypted form, and are left out while they are open. The first
    password is set on the computer.
  - Engine definitions never come from a phone. Outputs and vault settings come from the computer.
  - SQLite/tantivy caches are rebuilt locally on each device, never synced.

## 8. Non-goals
Multi-user, cloud sync service, real-time collaboration, handwriting/tablet input.
