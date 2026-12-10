// highlight.js with only the languages an engineering notebook needs.

import hljs from "highlight.js/lib/core";
import python from "highlight.js/lib/languages/python";
import cpp from "highlight.js/lib/languages/cpp";
import rust from "highlight.js/lib/languages/rust";
import verilog from "highlight.js/lib/languages/verilog";
import tcl from "highlight.js/lib/languages/tcl";
import bash from "highlight.js/lib/languages/bash";
import powershell from "highlight.js/lib/languages/powershell";
import json from "highlight.js/lib/languages/json";
import yaml from "highlight.js/lib/languages/yaml";
import matlab from "highlight.js/lib/languages/matlab";
import markdown from "highlight.js/lib/languages/markdown";
import plaintext from "highlight.js/lib/languages/plaintext";
import { escapeHtml } from "./env";

hljs.registerLanguage("python", python);
hljs.registerLanguage("cpp", cpp);
hljs.registerLanguage("rust", rust);
hljs.registerLanguage("verilog", verilog);
hljs.registerLanguage("tcl", tcl);
hljs.registerLanguage("bash", bash);
hljs.registerLanguage("powershell", powershell);
hljs.registerLanguage("json", json);
hljs.registerLanguage("yaml", yaml);
hljs.registerLanguage("matlab", matlab);
hljs.registerLanguage("markdown", markdown);
hljs.registerLanguage("plaintext", plaintext);

const ALIASES: Record<string, string> = {
  py: "python",
  "c++": "cpp",
  c: "cpp",
  h: "cpp",
  rs: "rust",
  sv: "verilog",
  systemverilog: "verilog",
  v: "verilog",
  sh: "bash",
  shell: "bash",
  zsh: "bash",
  ps1: "powershell",
  octave: "matlab",
  m: "matlab",
  wavedrom: "json",
  md: "markdown",
  yml: "yaml",
};

export function highlight(code: string, lang: string): string {
  const name = ALIASES[lang.toLowerCase()] ?? lang.toLowerCase();
  if (name && hljs.getLanguage(name)) {
    return hljs.highlight(code, { language: name, ignoreIllegals: true }).value;
  }
  return escapeHtml(code);
}
