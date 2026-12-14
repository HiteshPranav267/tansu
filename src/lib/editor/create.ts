// Build a CodeMirror editor for one cell.

import { EditorState, Prec, type Extension } from "@codemirror/state";
import { EditorView, keymap, placeholder as placeholderExt, drawSelection, highlightSpecialChars } from "@codemirror/view";
import { defaultKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, indentOnInput } from "@codemirror/language";
import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { languageFor } from "./languages";
import { editorTheme, highlightStyle, proseTheme } from "./theme";

export type ExitDirection = "up" | "down" | "next" | "blur";

export interface EditorOptions {
  doc: string;
  lang: string; // "markdown" for text cells
  placeholder?: string;
  onChange: (text: string) => void;
  onCursor?: (line: number, col: number) => void;
  onExit?: (dir: ExitDirection) => void;
  onFocus?: () => void;
  onPasteFiles?: (files: File[]) => void;
  /** Undo covers the whole notebook, so the editor keeps no history of its own. */
  onUndo?: () => void;
  onRedo?: () => void;
  /** Code cells: Shift+Enter runs and moves on, Ctrl+Enter runs in place. */
  onRun?: (advance: boolean) => void;
}

export function createEditor(parent: HTMLElement, o: EditorOptions): EditorView {
  const isText = o.lang === "markdown";

  // Arrow keys at the very top/bottom move to the neighbouring cell.
  const cellKeys = keymap.of([
    { key: "Shift-Enter", run: () => (o.onRun ? o.onRun(true) : o.onExit?.("next"), true) },
    { key: "Mod-Enter", run: () => (o.onRun ? o.onRun(false) : o.onExit?.("blur"), true) },
    { key: "Mod-z", run: () => (o.onUndo?.(), true), preventDefault: true },
    { key: "Mod-y", run: () => (o.onRedo?.(), true), preventDefault: true },
    { key: "Mod-Shift-z", run: () => (o.onRedo?.(), true), preventDefault: true },
    { key: "Escape", run: () => (o.onExit?.("blur"), true) },
    {
      key: "ArrowUp",
      run: (v) => {
        const head = v.state.selection.main.head;
        if (v.state.doc.lineAt(head).number !== 1) return false;
        o.onExit?.("up");
        return true;
      },
    },
    {
      key: "ArrowDown",
      run: (v) => {
        const head = v.state.selection.main.head;
        if (v.state.doc.lineAt(head).number !== v.state.doc.lines) return false;
        o.onExit?.("down");
        return true;
      },
    },
  ]);

  const extensions: Extension[] = [
    cellKeys,
    drawSelection(),
    highlightSpecialChars(),
    indentOnInput(),
    bracketMatching(),
    closeBrackets(),
    keymap.of([...closeBracketsKeymap, ...defaultKeymap, indentWithTab]),
    languageFor(o.lang),
    editorTheme,
    highlightStyle,
    // Prec.high: the prose font must beat the base theme's mono font.
    isText ? [Prec.high(proseTheme), EditorView.lineWrapping] : [],
    o.placeholder ? placeholderExt(o.placeholder) : [],
    EditorView.updateListener.of((u) => {
      if (u.docChanged) o.onChange(u.state.doc.toString());
      if (u.selectionSet || u.docChanged || u.focusChanged) {
        const head = u.state.selection.main.head;
        const line = u.state.doc.lineAt(head);
        o.onCursor?.(line.number, head - line.from + 1);
      }
      if (u.focusChanged && u.view.hasFocus) o.onFocus?.();
    }),
    EditorView.domEventHandlers({
      // Undo from the system: a right-click menu, or shaking an iPhone.
      beforeinput: (e) => {
        if (e.inputType === "historyUndo") o.onUndo?.();
        else if (e.inputType === "historyRedo") o.onRedo?.();
        else return false;
        e.preventDefault();
        return true;
      },
      paste: (e) => {
        const files = Array.from(e.clipboardData?.files ?? []);
        if (files.length === 0 || !o.onPasteFiles) return false;
        e.preventDefault();
        o.onPasteFiles(files);
        return true;
      },
    }),
  ];

  return new EditorView({
    parent,
    state: EditorState.create({ doc: o.doc, extensions }),
  });
}

/** Insert text at the cursor (used after pasting or dropping a file). */
export function insertAtCursor(view: EditorView, text: string) {
  const { from, to } = view.state.selection.main;
  view.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: from + text.length },
    scrollIntoView: true,
  });
  view.focus();
}
