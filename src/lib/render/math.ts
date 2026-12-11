// $inline$ and $$display$$ maths with KaTeX. Display equations are numbered.

import type { MarkdownIt, StateBlock, StateInline } from "markdown-it";
import katex from "katex";
import { asEnv, escapeHtml } from "./env";

/** KaTeX HTML for the app; MathML for exported HTML/DOCX (pandoc reads it). */
export function tex(src: string, display: boolean, mathml = false): string {
  try {
    return katex.renderToString(src, { displayMode: display, throwOnError: false, output: mathml ? "mathml" : "html" });
  } catch {
    return `<code class="math-error">${escapeHtml(src)}</code>`;
  }
}

function inlineMath(state: StateInline, silent: boolean): boolean {
  const src = state.src;
  const start = state.pos;
  if (src[start] !== "$" || src[start + 1] === "$") return false;
  // `$5 and $6` should stay text: no space right after the opening $.
  if (/\s/.test(src[start + 1] ?? " ")) return false;
  let end = start + 1;
  while (end < state.posMax) {
    if (src[end] === "\\") {
      end += 2;
      continue;
    }
    if (src[end] === "$") break;
    end++;
  }
  if (end >= state.posMax || /\s/.test(src[end - 1])) return false;
  if (!silent) {
    const token = state.push("math_inline", "math", 0);
    token.content = src.slice(start + 1, end);
  }
  state.pos = end + 1;
  return true;
}

// A display block: `$$ ... $$` on one line, or `$$` lines around several lines.
function blockMath(state: StateBlock, startLine: number, endLine: number, silent: boolean): boolean {
  let pos = state.bMarks[startLine] + state.tShift[startLine];
  let max = state.eMarks[startLine];
  if (state.src.slice(pos, pos + 2) !== "$$") return false;
  const firstRest = state.src.slice(pos + 2, max).trim();
  if (silent) return true;

  let content: string;
  let next = startLine;
  if (firstRest.endsWith("$$") && firstRest.length > 2) {
    content = firstRest.slice(0, -2);
  } else {
    const lines: string[] = firstRest ? [firstRest] : [];
    let closed = false;
    while (++next < endLine) {
      pos = state.bMarks[next] + state.tShift[next];
      max = state.eMarks[next];
      if (pos < max && state.sCount[next] < state.blkIndent) break;
      const line = state.src.slice(pos, max);
      if (line.trimEnd().endsWith("$$")) {
        lines.push(line.trimEnd().slice(0, -2));
        closed = true;
        break;
      }
      lines.push(line);
    }
    if (!closed) return false;
    content = lines.join("\n");
  }
  state.line = next + 1;
  const token = state.push("math_block", "math", 0);
  token.block = true;
  token.content = content.trim();
  token.map = [startLine, state.line];
  return true;
}

export function mathPlugin(md: MarkdownIt) {
  md.inline.ruler.after("escape", "math_inline", inlineMath);
  md.block.ruler.after("blockquote", "math_block", blockMath, {
    alt: ["paragraph", "reference", "blockquote", "list"],
  });
  md.renderer.rules.math_inline = (tokens, i, _o, envAny) =>
    tex(tokens[i].content, false, asEnv(envAny).mathml === true);
  md.renderer.rules.math_block = (tokens, i, _o, envAny) => {
    const env = asEnv(envAny);
    const body = tokens[i].content;
    const numbered = !/\\(nonumber|notag)\b/.test(body);
    const clean = body.replace(/\\(nonumber|notag)\b/g, "");
    const num = numbered ? `<span class="eq-num">(${++env.eq})</span>` : "";
    return `<div class="eq"><div class="eq-body">${tex(clean, true, env.mathml === true)}</div>${num}</div>\n`;
  };
}
