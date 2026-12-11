// The Markdown renderer for text cells.

import MarkdownIt from "markdown-it";
import { mathPlugin } from "./math";
import { calloutPlugin } from "./callouts";
import { linksPlugin } from "./links";
import { blocksPlugin } from "./blocks";
import { highlight } from "./highlight";
import { asEnv, escapeHtml, freshCounters, type RenderEnv } from "./env";

// `html: false`: raw HTML in notes is shown as text, so a note can never run script.
export const md = new MarkdownIt({ html: false, linkify: false, typographer: false, breaks: false });

md.use(mathPlugin).use(calloutPlugin).use(linksPlugin).use(blocksPlugin);

md.renderer.rules.fence = (tokens, i) => {
  const t = tokens[i];
  const lang = t.info.trim().split(/\s+/)[0] ?? "";
  const tag = lang ? `<span class="code-lang">${escapeHtml(lang.toUpperCase())}</span>` : "";
  return `<pre class="code-block">${tag}<code>${highlight(t.content.replace(/\n$/, ""), lang)}</code></pre>\n`;
};

export function slugify(text: string): string {
  return text
    .toLowerCase()
    .replace(/<[^>]+>/g, "")
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .trim()
    .replace(/\s+/g, "-");
}

md.renderer.rules.heading_open = (tokens, i, opts, _env, self) => {
  const inline = tokens[i + 1];
  if (inline?.type === "inline") tokens[i].attrSet("id", slugify(inline.content));
  return self.renderToken(tokens, i, opts);
};

// Images become numbered figures: "FIG 2 — caption".
md.renderer.rules.image = (tokens, i, _opts, envAny) => {
  const env = asEnv(envAny);
  const t = tokens[i];
  const src = String(t.attrGet("src") ?? "");
  const alt = t.content;
  const n = ++env.fig;
  const url = /^(https?:|data:)/.test(src) ? src : env.resolveAsset(src);
  const caption = `<span class="fig-cap">FIG ${n}${alt ? ` — ${escapeHtml(alt)}` : ""}</span>`;
  return `<span class="fig"><img src="${escapeHtml(url)}" alt="${escapeHtml(alt)}" loading="lazy">${caption}</span>`;
};

// Links never navigate the app window; clicks are handled by the cell.
md.renderer.rules.link_open = (tokens, i, opts, _env, self) => {
  const href = tokens[i].attrGet("href") ?? "";
  tokens[i].attrSet("data-href", href);
  tokens[i].attrSet("href", "#");
  tokens[i].attrJoin("class", "ext-link");
  return self.renderToken(tokens, i, opts);
};

/** Render for export (no cache, MathML maths). Counters run across sources. */
export function renderForExport(sources: string[], resolveAsset: (src: string) => string): string[] {
  const env: RenderEnv = { ...freshCounters(), resolveAsset, mathml: true };
  return sources.map((src) => md.render(src, env));
}

type Counters = ReturnType<typeof freshCounters>;
const cache = new Map<string, { html: string; after: Counters }>();

/** Render a sequence of text-cell sources, numbering across all of them. */
export function renderAll(
  sources: string[],
  resolveAsset: (src: string) => string,
  cacheKey = "",
): string[] {
  let counters = freshCounters();
  const out: string[] = [];
  for (const src of sources) {
    const key = `${cacheKey}\u0000${JSON.stringify(counters)}\u0000${src}`;
    let hit = cache.get(key);
    if (!hit) {
      const env: RenderEnv = {
        eq: counters.eq,
        fig: counters.fig,
        callouts: { ...counters.callouts },
        resolveAsset,
      };
      const html = md.render(src, env);
      hit = { html, after: { eq: env.eq, fig: env.fig, callouts: env.callouts } };
      if (cache.size > 500) cache.clear();
      cache.set(key, hit);
    }
    out.push(hit.html);
    counters = hit.after;
  }
  return out;
}

/** Headings in a source, for the outline. */
export function headings(src: string): { level: number; text: string; slug: string }[] {
  return md
    .parse(src, {})
    .flatMap((t, i, all) =>
      t.type === "heading_open"
        ? [{ level: Number(t.tag.slice(1)), text: all[i + 1].content, slug: slugify(all[i + 1].content) }]
        : [],
    );
}
