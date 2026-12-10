// Which CodeMirror language to load for each fence language.

import type { Extension } from "@codemirror/state";
import { StreamLanguage } from "@codemirror/language";
import { markdown } from "@codemirror/lang-markdown";
import { python } from "@codemirror/lang-python";
import { cpp } from "@codemirror/lang-cpp";
import { rust } from "@codemirror/lang-rust";
import { json } from "@codemirror/lang-json";
import { verilog } from "@codemirror/legacy-modes/mode/verilog";
import { tcl } from "@codemirror/legacy-modes/mode/tcl";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { octave } from "@codemirror/legacy-modes/mode/octave";

export function languageFor(lang: string): Extension {
  switch (lang.toLowerCase()) {
    case "markdown":
    case "md":
      return markdown();
    case "python":
    case "py":
    case "sympy":
    case "plot":
    case "schemdraw":
      return python();
    case "cpp":
    case "c++":
    case "c":
      return cpp();
    case "rust":
    case "rs":
      return rust();
    case "json":
    case "wavedrom":
      return json();
    case "verilog":
    case "systemverilog":
    case "sv":
      return StreamLanguage.define(verilog);
    case "tcl":
    case "flow":
      return StreamLanguage.define(tcl);
    case "shell":
    case "bash":
    case "sh":
      return StreamLanguage.define(shell);
    case "powershell":
    case "ps1":
      return StreamLanguage.define(powerShell);
    case "octave":
    case "matlab":
      return StreamLanguage.define(octave);
    default:
      return [];
  }
}
