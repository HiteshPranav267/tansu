# Tansu — personal engineering notebook app

Tansu is a **local-first desktop notebook app** for one user (Hitesh, an ECE student).
It is used for MSc coursework, internship work logs and weekly reports for a manager,
coding notes, and electrical / digital-design study. Think "Jupyter + Obsidian, styled
with calm Japanese minimalism and engineering precision" — and open to any engineering tool through engine plugins. No accounts, no server, no cloud, no telemetry.

The full product spec lives in `docs/SPEC.md` — read it before starting a new feature.
This file holds the rules that apply to every session.

## About the owner (how to work with him)
- Comfortable with Python and C++; **new to Rust and Svelte**, so when you introduce a
  Rust/Svelte concept for the first time, add a short plain-English comment or explain it
  in your summary. Prefer simple, readable code over clever code.
- Work **one feature at a time**. Finish it so it actually runs, then summarise what was
  built and how to try it.
- Keep summaries concise; tables are welcome.

## Environment
- OS: **Windows 11** (PowerShell). Rust toolchain is already installed (`~/.cargo`, `~/.rustup`).
- On a new machine, check and report versions of: `rustc`, `cargo`, `node`, `npm`,
  WebView2 runtime. Install the Tauri CLI via npm (`@tauri-apps/cli`) inside the repo.
- Optional engines used by some cells (detect at runtime, never hard-require):
  `python` + `ipykernel`/`jupyter`, `iverilog`/`vvp`, `verilator`, `octave`, `tclsh`,
  `g++`, `ngspice`, `yosys`, `netlistsvg`, Python packages (`sympy`, `scipy`, `python-control`, `schemdraw`, `pandapower`, `pyvisa`), PlatformIO, `kicad-cli`, `tshark`, `typst`, `pandoc`. If one is missing, the related cell type shows a friendly
  "engine not found — install X" message instead of crashing.

## Locations
- App source (this repo): `C:\Users\Hitesh\Documents\projects\tansu`
- The user's real notes vault: `C:\Users\Hitesh\Documents\Tansu Vault` (MSc / Internship / Personal)
- **Never read from or write to the real vault during development or tests.** Use the
  sample vault at `sample-vault/` inside this repo.
  The app picks its vault from settings; the dev build defaults to `sample-vault/`.

## Stack
| Layer | Choice |
|---|---|
| Shell | Tauri 2 |
| Backend | Rust (stable). Crates: `serde`, `serde_json`, `serde_yaml`, `notify` (file watching), `tantivy` (full-text search), `rusqlite` (cache: search meta, flashcard history), `tokio`, `anyhow`/`thiserror`, `toml` (engine manifests), `serialport` (serial monitor) |
| Frontend | Svelte 5 + TypeScript + Vite |
| Editor | CodeMirror 6 (text + code cells) |
| Rendering | markdown-it, KaTeX, highlight.js (or Shiki), Mermaid, WaveDrom |
| Code execution | Jupyter kernels (Jupyter messaging protocol) for Python/Octave etc.; subprocess for iverilog/verilator/g++/tclsh/shell |
| Export | Typst (PDF), pandoc if present (DOCX), HTML built in |

Ask before adding any dependency not listed here, and prefer small, well-maintained crates/packages.

## Architecture rules
- **Every runnable or tool-backed cell goes through the engine plugin system** (`docs/SPEC.md` 4a).
  Don't hard-code tool-specific logic in cell components; add a manifest + an output parser/renderer.
- **Files are the source of truth.** Notebooks are `.tansu` bundle folders (format in
  `docs/SPEC.md`). SQLite and the tantivy index are caches that must be rebuildable
  from the files at any time ("Rebuild index" command).
- Never lose user data: write files atomically (write temp → rename), keep the last
  N autosave snapshots per notebook, and never delete user files without a confirm dialog.
- Assets pasted or dropped into a notebook are **copied** into its `assets/` folder and
  referenced by relative path.
- Rust owns all file system, search, process and kernel work, exposed to the frontend as
  typed Tauri commands (`src-tauri/src/commands/*.rs`). The frontend never touches the
  disk directly.
- Code execution runs only when the user presses Run (or Run All). Never auto-run
  cells on open. Show a running/idle/error state per kernel and allow interrupt/restart.
- Keep Tauri capabilities/permissions minimal (scoped to the vault and app data dir).

## Repo layout
```
tansu/
├── README.md, CHANGELOG.md, LICENSE
├── CLAUDE.md                  # this file
├── docs/
│   ├── SPEC.md                # the product spec
│   ├── manual/                # phone install manual (LaTeX)
│   └── media/                 # screenshots used in the README
├── brand/                     # logo, banner, divider, app icon; alternates/ holds unused variants
├── sample-vault/              # sample notebooks: the dev build opens it, tests read it
├── src/                       # Svelte frontend
│   ├── lib/components/        # sidebar, top bar, panels, cells, viewers
│   ├── lib/stores/            # app state
│   ├── lib/render/            # markdown, katex, mermaid, wavedrom
│   ├── lib/tools/, dsp/, digital/   # calculators and engineering toolkits
│   └── styles/                # theme tokens (CSS variables)
├── tests/                     # frontend tests (npm test)
├── mobile/                    # Android and iPhone shells and build scripts
└── src-tauri/                 # Rust core and the Tauri shell
    ├── engines/               # built-in engine manifests (*.toml), see SPEC 4a
    ├── templates/, export/    # notebook templates, Typst export styles
    └── src/
        ├── commands/          # typed Tauri commands (vault, notebook, search, kernel, export, sync …)
        ├── notebook/          # .tansu parse/serialize
        ├── engines/           # manifest loader, detection, runners (jupyter + subprocess)
        ├── parsers/           # output parsers: vcd, spice-raw, touchstone, csv, logs, pcap
        ├── index/             # search, tasks, flashcards
        ├── sync/              # phone sync (server on the computer, client on the phone)
        ├── trash.rs, tray.rs, instance.rs  # deleting and restoring, tray icon, one app at a time
        └── lib.rs
```

## Design system (summary — details in docs/SPEC.md, section 6)
Core idea: **engineering is chaotic; Tansu is calm.** Japanese minimalism (washi paper,
red ink, lots of white space) combined with engineering-drawing precision (mono labels,
title block, faint grid).
Default theme **"Washi"** (light): paper `#FAF8F3`, surfaces `#FFFFFF`, ink `#1C1C1C`,
muted `#8C8580`, hairlines `#E5DED6`, primary **red `#BC002D`** (used sparingly: active
states, links, the logo), sakura `#F4C7D0` / `#FBE9EC` for soft highlights and selection,
green `#3E7D5A` success, amber `#B7791F` due/warnings. A very faint 24px grid (`#EFEAE2`)
in the editor canvas only.
Night theme **"Blueprint"** (dark): navy `#0B1622`, grid `#12233A`/`#16304D`, cyan `#5CC8FF`,
amber `#FFB547`, green `#7CFFB2`, red `#FF6B6B`, text `#DCE7F2` / muted `#7F93A8`.
Fonts: JetBrains Mono (UI labels, uppercase, tracked), IBM Plex Sans (body), JetBrains Mono (code);
Shippori Mincho B1 only for Japanese accents (empty states, splash).
Sakura motifs (a small blossom sprig, a few drifting petals) appear only in calm moments:
empty states, splash/About, "all cards reviewed" screen. Never in the working editor, and
always respect `prefers-reduced-motion`.
Hairline 1px borders, ≤2px radius, no gradients, no glassmorphism, no emoji icons,
Lucide icons at 1.5px stroke. Motion 120–200ms ease-out, mechanical not bouncy.
All colours as CSS variables in `src/styles/tokens.css`; never hard-code colours in components.

## Code quality
- `cargo fmt`, `cargo clippy -- -D warnings`, `npm run check` (svelte-check) and the tests must
  pass before you say something is done. Check the phone build as well:
  `cargo clippy --all-targets --no-default-features --target-dir target/phone -- -D warnings`, and the tests the same way.
- Unit-test the `.tansu` parser/serializer with round-trip tests (parse → serialize → identical text),
  the SRS scheduler, and the search indexer.
- Small, focused modules; no file over ~400 lines without a reason.
- Commit each finished piece of work with a clear message.
  Ask before any destructive git operation.

## Don'ts
- No network calls at runtime except ones the user explicitly triggers (e.g. future AI features).
- No telemetry, analytics, or crash reporting services.
- Don't invent features outside `docs/SPEC.md` without asking; suggest them in your summary instead.

## Brand
- Name: **Tansu (箪笥)**, the traditional Japanese chest of drawers: a place for everything, calm through order.
- Brand assets are in `brand/` (SVG + 1024px PNG). Brand red: `#BC002D` on white.
- App icon: generate all Tauri icon sizes from `brand/icon-mincho.png` with `npm run tauri icon brand/icon-mincho.png`
  (unless the owner picks a different icon from `brand/alternates/preview.png`).
- Splash / About screen and the PDF export cover use `brand/logo-mincho.svg`.
- The kanji in the SVGs are already converted to vector paths, so no Japanese font is needed at runtime.

## README
- `README.md` is written in a calm, minimal voice: keep that tone. Header art is
  `brand/banner.svg` (animated falling petals) and section dividers use `brand/divider.svg`.
- Keep the screenshots in `docs/media/` up to date, and add a line to `CHANGELOG.md` for
  every user-visible change.
