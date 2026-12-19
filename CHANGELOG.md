# Changelog

## 0.1.3

- Fixed: the **Add file** button did not show on phones.

## 0.1.2

- **Add file** button on a notebook: pick images and PDFs, on the computer or the phone (on iPhone also from the
  camera or photo library). They're copied into the notebook's `assets/`.

## 0.1.1

**Editing**
- Undo and redo for the whole notebook (`Ctrl Z`, `Ctrl Y`): typing, and adding, deleting, moving or changing cells.
- Cut, copy, paste and duplicate cells. `Esc` leaves the editor; then the arrow keys walk through the cells, `Enter`
  edits, `Del` deletes, `Ctrl C` / `X` / `V` / `D` copy, cut, paste and duplicate, and `Alt ↑` / `↓` move the cell.
- A toolbar with undo, cell, text and calculator buttons. Drag its grip to any side of the notebook, or hide it.
- Delete notebooks and folders, from the sidebar or with `Del`. They go to the vault's trash, and
  **Restore deleted…** puts them back.

**Window and engines**
- Closing the window keeps Tansu among the hidden icons next to the clock; Settings can make it quit instead. Starting
  Tansu again shows the window that is already open.
- **Check again** in Settings → Engines finds tools installed while Tansu is open, and tools that don't add themselves
  to PATH (KiCad, Octave, Wireshark, Vivado and others). Make cells work with MSYS2's `mingw32-make`.

**Fixed**
- The close button did nothing.
- `Ctrl K`, the cell picker, search and password fields ignored typing after a click elsewhere in the app.
- Moving a cell past another one sometimes took two clicks, and moving or deleting code cells could leave an empty
  text cell behind.

**Upgrading from 0.1.0 on Windows**
- If the installer says *Error launching installer* or *Unable to uninstall*, go back and choose **Do not uninstall**.
  0.1.1 then installs over the old version. Your vault and settings are kept somewhere else and aren't touched.

## 0.1.0

The first version.

**Notebooks**
- `.tansu` notebooks: Markdown with live preview, numbered KaTeX equations, callouts, images, PDFs and data files
  kept inside the notebook folder. Autosave with snapshots.
- Workspaces, `[[links]]` and backlinks, an outline, full-text search and a command palette (`Ctrl K`).
- Version history with word-by-word diffs, a graph view, workspaces locked with a password, and Jupyter
  notebook import and export.

**Cells**
- Run Python (Jupyter kernels), shell, PowerShell, TCL, C++, Rust and Octave, with outputs saved in the notebook.
- Verilog / SystemVerilog with Icarus Verilog or Verilator and a waveform viewer, SPICE with ngspice, SymPy,
  sliders, plot presets, WaveDrom and Mermaid diagrams, CSV tables and a PDF viewer.
- Engine plugins: each tool is described by a small manifest, detected at run time and never required.

**Engineering tools**
- Register maps, FSM designer, number formats, filters, converters, phasors, per-unit and load flow, machines,
  device curves, a unit calculator and a formula library.
- Serial monitor with live plots, scope and logic captures, S-parameters and Smith chart, packet captures, KiCad
  and 3D model previews, and instruments over SCPI.

**Reports and study**
- Templates, a tasks view, daily logs turned into weekly reports, and export to PDF, DOCX and HTML.
- Flashcards written inline, spaced repetition, a daily review page and a mistake log.

**Phone and tablet**
- Android and iPhone apps with a full copy of the vault that works offline.
- Pair once with a short code, then sync over your own Wi-Fi, encrypted, with both versions kept when a note
  changed on both sides.
- Windows build scripts for the `.apk` and `.ipa`, and a manual for installing them.
