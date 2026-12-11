// The hover card for {{q}}-style references to the formula & constants
// library: name, value or formula, description. One card at a time, placed
// under the reference.

import { library } from "../stores/library.svelte";
import { escapeHtml } from "./env";

let card: HTMLElement | null = null;
let token = 0;

export async function showLibCard(ref: HTMLElement) {
  const mine = ++token;
  await library.ensure();
  if (mine !== token || !ref.isConnected) return;
  const key = ref.dataset.key ?? "";
  const e = library.get(key);
  hideLibCard();
  card = document.createElement("div");
  card.className = "lib-card";
  card.setAttribute("role", "tooltip");
  if (!e) {
    card.innerHTML = `<p class="lc-key">${escapeHtml(key)}</p><p class="lc-desc">Not in the library. Add it to .tansu/library.toml.</p>`;
  } else {
    const head = e.kind === "formula" ? `${e.key}(${e.args.join(", ")})` : e.key;
    const body =
      e.kind === "formula"
        ? `<p class="lc-val">= ${escapeHtml(e.sourceText)}</p>`
        : e.error
          ? `<p class="lc-err">${escapeHtml(e.error)}</p>`
          : `<p class="lc-val">= ${escapeHtml(e.value ?? "")}</p>${e.value !== e.sourceText ? `<p class="lc-src">${escapeHtml(e.sourceText)}</p>` : ""}`;
    card.innerHTML =
      `<p class="lc-key">${escapeHtml(head)}<span>${e.kind === "formula" ? "FORMULA" : "CONSTANT"}${e.origin === "vault" ? " · VAULT" : ""}</span></p>` +
      (e.name ? `<p class="lc-name">${escapeHtml(e.name)}</p>` : "") +
      body +
      (e.description ? `<p class="lc-desc">${escapeHtml(e.description)}</p>` : "");
  }
  document.body.appendChild(card);
  const r = ref.getBoundingClientRect();
  const w = card.offsetWidth;
  card.style.left = `${Math.max(8, Math.min(window.innerWidth - w - 8, r.left))}px`;
  card.style.top = `${r.bottom + 6}px`;
}

export function hideLibCard() {
  token++;
  card?.remove();
  card = null;
}
