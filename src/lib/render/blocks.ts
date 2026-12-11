// Block-level extras: task checkboxes and inline flashcards.
//
//   - [ ] Send report @due(2027-02-14)     → a checkbox that edits the source line
//   Q: What causes metastability? :: A: …  → a small Q/A card

import type { MarkdownIt, StateCore, Token } from "markdown-it";

function tasks(state: StateCore) {
  const tokens = state.tokens;
  for (let i = 2; i < tokens.length; i++) {
    const t = tokens[i];
    if (t.type !== "inline" || tokens[i - 2]?.type !== "list_item_open") continue;
    // `[ ]` then text, or a bare `[ ]` (a template's empty placeholder).
    const m = t.content.match(/^\[([ xX])\](?:[ \t]+|$)/);
    if (!m) continue;
    t.content = t.content.slice(m[0].length);
    const done = m[1] !== " ";
    const line = t.map?.[0] ?? -1;
    tokens[i - 2].attrJoin("class", done ? "task done" : "task");
    t.meta = { task: { done, line } };
  }
}

const FLASHCARD = /^Q:\s*([\s\S]+?)\s*::\s*A:\s*([\s\S]+)$/;

function flashcards(state: StateCore) {
  const tokens = state.tokens;
  const out: Token[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const open = tokens[i];
    const inline = tokens[i + 1];
    const m = open.type === "paragraph_open" && inline?.type === "inline" && inline.content.match(FLASHCARD);
    if (!m) {
      out.push(open);
      continue;
    }
    const html = (s: string) => {
      const t = new state.Token("html_block", "", 0);
      t.content = s;
      return t;
    };
    const part = (text: string) => {
      const t = new state.Token("inline", "", 0);
      t.content = text;
      t.map = inline.map;
      t.children = [];
      return t;
    };
    out.push(
      html('<div class="flashcard"><div class="fc-row"><span class="fc-tag">Q</span><div class="fc-text">'),
      part(m[1]),
      html('</div></div><div class="fc-row answer"><span class="fc-tag">A</span><div class="fc-text">'),
      part(m[2]),
      html("</div></div></div>\n"),
    );
    i += 2; // skip inline + paragraph_close
  }
  state.tokens = out;
}

export function blocksPlugin(md: MarkdownIt) {
  md.core.ruler.before("inline", "tasks", tasks);
  md.core.ruler.before("inline", "flashcards", flashcards);
  // After inline parsing, put a checkbox in front of each task's text.
  md.core.ruler.after("inline", "task_box", (state) => {
    for (const t of state.tokens) {
      const task = t.meta?.task as { done: boolean; line: number } | undefined;
      if (t.type !== "inline" || !task || !t.children) continue;
      const box = new state.Token("html_inline", "", 0);
      box.content = `<input type="checkbox" class="task-box" data-line="${task.line}"${task.done ? " checked" : ""}> `;
      t.children.unshift(box);
    }
  });
}
