// `> [!def] Optional title` blockquotes become callouts with a designator tab
// like a component label on a schematic: DEF-1, TRAP-2, ...

import type { MarkdownIt, StateCore } from "markdown-it";
import { asEnv, escapeHtml } from "./env";

export const CALLOUT_TYPES = ["note", "def", "formula", "trap", "result", "todo"] as const;

function calloutRule(state: StateCore) {
  const tokens = state.tokens;
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].type !== "blockquote_open") continue;
    // blockquote_open, paragraph_open, inline
    const inline = tokens[i + 2];
    if (!inline || inline.type !== "inline") continue;
    const m = inline.content.match(/^\[!(\w+)\][ \t]*([^\n]*)\n?/);
    if (!m) continue;
    const type = m[1].toLowerCase();
    tokens[i].meta = { callout: type, title: m[2].trim() };
    inline.content = inline.content.slice(m[0].length);
    if (!inline.content.trim()) {
      // marker was the whole first paragraph: drop that empty paragraph
      tokens[i + 1].hidden = true;
      tokens[i + 3].hidden = true;
    }
  }
}

export function calloutPlugin(md: MarkdownIt) {
  md.core.ruler.before("inline", "callouts", calloutRule);
  const open = md.renderer.rules.blockquote_open;
  md.renderer.rules.blockquote_open = (tokens, i, opts, envAny, self) => {
    const env = asEnv(envAny);
    const meta = tokens[i].meta as { callout?: string; title?: string } | null;
    if (!meta?.callout) {
      return open ? open(tokens, i, opts, env, self) : self.renderToken(tokens, i, opts);
    }
    const type = meta.callout;
    env.callouts[type] = (env.callouts[type] ?? 0) + 1;
    const known = (CALLOUT_TYPES as readonly string[]).includes(type) ? type : "note";
    const tag = `${type.toUpperCase()}-${env.callouts[type]}`;
    const title = meta.title ? `<span class="callout-title">${md.renderInline(meta.title, env)}</span>` : "";
    return `<div class="callout callout-${known}"><span class="callout-tab">${escapeHtml(tag)}</span>${title}`;
  };
  const close = md.renderer.rules.blockquote_close;
  md.renderer.rules.blockquote_close = (tokens, i, opts, env, self) => {
    // find the matching open to see if it was a callout
    let depth = 0;
    for (let j = i - 1; j >= 0; j--) {
      if (tokens[j].type === "blockquote_close") depth++;
      if (tokens[j].type === "blockquote_open") {
        if (depth === 0) return tokens[j].meta?.callout ? "</div>\n" : close ? close(tokens, i, opts, env, self) : self.renderToken(tokens, i, opts);
        depth--;
      }
    }
    return self.renderToken(tokens, i, opts);
  };
}
