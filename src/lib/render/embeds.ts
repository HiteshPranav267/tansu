// Svelte action: turn `[[vcd:…]]`, `[[csv:…]]`, `[[pdf:…]]` chips in rendered
// Markdown into live viewers. Runs after each render of the cell's HTML.
//
// Svelte note: an "action" is a function called with a DOM node when it
// appears (`use:embeds={...}`); `update` runs when the parameter changes and
// `destroy` when the node goes away.

import { mount, unmount } from "svelte";
import { viewers } from "../components/viewers/registry";
import ParamControl from "../components/builtin/ParamControl.svelte";
import ParamRef from "../components/builtin/ParamRef.svelte";
import type { NotebookSession } from "../stores/session.svelte";
import { hideLibCard, showLibCard } from "./libcard";
import { hideHoverCard, partPath, showCiteCard, showPartCard } from "./hovercards";
import { app } from "../stores/app.svelte";

const PART = '.embed-chip[data-kind="part"]';

export interface EmbedParams {
  html: string; // only used to know when to re-scan
  notebook: string;
  resolve: (path: string) => string;
  /** For inline parameters ({{R = slider(…)}}) and {{R}} values. */
  session?: NotebookSession;
}

export function embeds(node: HTMLElement, params: EmbedParams) {
  let mounted: ReturnType<typeof mount>[] = [];

  function clear() {
    for (const m of mounted) unmount(m);
    mounted = [];
  }

  function scan(p: EmbedParams) {
    clear();
    // Wait for {@html} to be in the DOM.
    queueMicrotask(() => {
      for (const chip of node.querySelectorAll<HTMLElement>(".embed-chip[data-kind]")) {
        const Viewer = viewers[chip.dataset.kind ?? ""];
        if (!Viewer) continue;
        const host = document.createElement("div");
        host.className = "embed-host";
        chip.replaceWith(host);
        mounted.push(mount(Viewer, { target: host, props: { notebook: p.notebook, src: chip.dataset.src ?? "", resolve: p.resolve } }));
      }
      const session = p.session;
      if (!session) return;
      for (const el of node.querySelectorAll<HTMLElement>(".param-inline[data-param]")) {
        el.textContent = "";
        mounted.push(mount(ParamControl, { target: el, props: { params: session.params, name: el.dataset.param ?? "", inline: true } }));
      }
      // {{R}} where R is a parameter: show its live value instead of a card.
      for (const el of node.querySelectorAll<HTMLElement>(".libref[data-key]")) {
        if (!session.params.decl(el.dataset.key ?? "")) continue;
        el.textContent = "";
        el.classList.add("is-param");
        mounted.push(mount(ParamRef, { target: el, props: { params: session.params, name: el.dataset.key ?? "" } }));
      }
    });
  }

  // Hover cards (library, citations, parts), delegated: one listener per cell.
  const over = (e: MouseEvent) => {
    const t = e.target as HTMLElement;
    const ref = t.closest<HTMLElement>(".libref:not(.is-param)");
    if (ref) void showLibCard(ref);
    const cite = t.closest<HTMLElement>(".cite");
    if (cite) showCiteCard(cite);
    const part = t.closest<HTMLElement>(PART);
    if (part) showPartCard(part);
  };
  const out = (e: MouseEvent) => {
    const t = e.target as HTMLElement;
    if (t.closest(".libref")) hideLibCard();
    if (t.closest(`.cite, ${PART}`)) hideHoverCard();
  };
  // A part chip opens its component card notebook.
  const click = async (e: MouseEvent) => {
    const part = (e.target as HTMLElement).closest<HTMLElement>(PART);
    if (!part) return;
    e.stopPropagation();
    hideHoverCard();
    const path = await partPath(part.dataset.src ?? "");
    if (path) await app.selectNotebook(path);
  };
  node.addEventListener("mouseover", over);
  node.addEventListener("mouseout", out);
  node.addEventListener("click", click);

  scan(params);
  return {
    update(p: EmbedParams) {
      scan(p);
    },
    destroy() {
      clear();
      hideLibCard();
      hideHoverCard();
      node.removeEventListener("mouseover", over);
      node.removeEventListener("mouseout", out);
      node.removeEventListener("click", click);
    },
  };
}
