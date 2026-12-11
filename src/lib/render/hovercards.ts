// Hover cards for citations ([@key] → the entry in references.bib) and
// component cards ([[part:LM358]] → pinout, key specs, datasheet). They use
// the same small card as the formula library (.lib-card).

import { convertFileSrc } from "@tauri-apps/api/core";
import { api, type PartCard, type Reference } from "../api";
import { escapeHtml } from "./env";

let card: HTMLElement | null = null;
let token = 0;

// references.bib is re-read at most every few seconds, so edits show up.
let refs: { at: number; byKey: Map<string, Reference> } | null = null;
async function references(): Promise<Map<string, Reference>> {
  if (!refs || Date.now() - refs.at > 5000) {
    const list = await api.getReferences().catch(() => [] as Reference[]);
    refs = { at: Date.now(), byKey: new Map(list.map((r) => [r.key, r])) };
  }
  return refs.byKey;
}

const parts = new Map<string, { at: number; card: PartCard | null }>();
async function part(name: string): Promise<PartCard | null> {
  const hit = parts.get(name);
  if (hit && Date.now() - hit.at < 5000) return hit.card;
  const c = await api.partCard(name).catch(() => null);
  parts.set(name, { at: Date.now(), card: c });
  return c;
}

/** Where a part's image is: relative to its bundle (or a .md file's folder). */
function partImage(c: PartCard): string | null {
  if (!c.image) return null;
  const base = c.path.endsWith(".tansu") ? c.path : c.path.split("/").slice(0, -1).join("/");
  return convertFileSrc(base ? `${base}/${c.image}` : c.image, "vault");
}

function refHtml(key: string, r: Reference | undefined): string {
  if (!r) return `<p class="lc-key">${escapeHtml(key)}</p><p class="lc-desc">Not in references.bib at the vault root.</p>`;
  const f = r.fields;
  const where = [f.journal ?? f.booktitle ?? f.publisher, f.year].filter(Boolean).join(", ");
  return (
    `<p class="lc-key">${escapeHtml(key)}<span>${escapeHtml(r.kind.toUpperCase())}</span></p>` +
    (f.title ? `<p class="lc-title">${escapeHtml(f.title)}</p>` : "") +
    (f.author ? `<p class="lc-name">${escapeHtml(f.author.replace(/\s+and\s+/g, "; "))}</p>` : "") +
    (where ? `<p class="lc-desc">${escapeHtml(where)}</p>` : "") +
    (f.doi ? `<p class="lc-src">doi:${escapeHtml(f.doi)}</p>` : "")
  );
}

function partHtml(name: string, c: PartCard | null): string {
  if (!c) {
    return `<p class="lc-key">${escapeHtml(name)}<span>PART</span></p><p class="lc-desc">No component card yet. Make a notebook with <code>part: ${escapeHtml(name)}</code> in its front matter.</p>`;
  }
  const img = partImage(c);
  const rows = c.specs
    .slice(0, 8)
    .map((r, i) => `<tr>${r.map((x) => (i === 0 ? `<th>${escapeHtml(x)}</th>` : `<td>${escapeHtml(x)}</td>`)).join("")}</tr>`)
    .join("");
  return (
    `<p class="lc-key">${escapeHtml(c.title)}<span>PART</span></p>` +
    (img ? `<img class="lc-img" src="${escapeHtml(img)}" alt="">` : "") +
    (c.summary ? `<p class="lc-desc">${escapeHtml(c.summary)}</p>` : "") +
    (rows ? `<table class="lc-specs">${rows}</table>` : "") +
    (c.datasheet ? `<p class="lc-src">Datasheet · ${escapeHtml(c.datasheet.split("/").pop() ?? "")}</p>` : "") +
    `<p class="lc-src">Click to open</p>`
  );
}

function place(el: HTMLElement, ref: HTMLElement) {
  document.body.appendChild(el);
  const r = ref.getBoundingClientRect();
  el.style.left = `${Math.max(8, Math.min(window.innerWidth - el.offsetWidth - 8, r.left))}px`;
  const below = r.bottom + 6;
  el.style.top = `${below + el.offsetHeight > window.innerHeight - 8 ? Math.max(8, r.top - el.offsetHeight - 6) : below}px`;
}

async function show(ref: HTMLElement, html: () => Promise<string>) {
  const mine = ++token;
  const body = await html();
  if (mine !== token || !ref.isConnected) return;
  hideHoverCard();
  card = document.createElement("div");
  card.className = "lib-card";
  card.setAttribute("role", "tooltip");
  card.innerHTML = body;
  place(card, ref);
}

export function showCiteCard(el: HTMLElement) {
  const keys = (el.dataset.keys ?? "").split(",").filter(Boolean);
  void show(el, async () => {
    const all = await references();
    return keys.map((k) => refHtml(k, all.get(k))).join('<hr class="lc-sep">');
  });
}

export function showPartCard(el: HTMLElement) {
  const name = el.dataset.src ?? "";
  void show(el, async () => partHtml(name, await part(name)));
}

/** Clicking a part chip opens its component card notebook. */
export async function partPath(name: string): Promise<string | null> {
  return (await part(name))?.path ?? null;
}

export function hideHoverCard() {
  token++;
  card?.remove();
  card = null;
}
