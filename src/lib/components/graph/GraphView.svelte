<script lang="ts">
  // Links between notebooks, drawn like a circuit board (see graph/layout.ts).
  // Pointing at a notebook lights up its net: its traces and what they reach.
  import { Minus, Plus } from "@lucide/svelte";
  import { CHIP_W, HEAD_H, layout, netOf, type LinkGraph } from "../../graph/layout";
  import { app } from "../../stores/app.svelte";
  import { vault } from "../../stores/vault.svelte";
  import { subjectColour } from "../../tree";

  let { graph }: { graph: LinkGraph | null } = $props();

  let width = $state(0);
  let zoom = $state(1);
  let hover = $state<number | null>(null);

  const open = $derived(graph && app.selectedPath ? graph.notes.indexOf(app.selectedPath) : -1);
  const columns = $derived(Math.max(1, Math.floor((width / zoom - 40) / (CHIP_W + 80))));
  const board = $derived(
    graph && layout(graph, (p) => !vault.hidden.has(p.split("/")[0]), columns, vault.linkedOnly),
  );
  const net = $derived(graph && hover !== null ? netOf(graph, hover) : null);
  const lit = (a: number, b: number) => hover !== null && (a === hover || b === hover);

  const setZoom = (z: number) => (zoom = Math.min(2, Math.max(0.4, Math.round(z * 10) / 10)));

  function onWheel(e: WheelEvent) {
    if (!e.ctrlKey) return;
    e.preventDefault();
    setZoom(zoom - Math.sign(e.deltaY) * 0.1);
  }
  function onKey(e: KeyboardEvent, path: string) {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    app.selectNotebook(path);
  }
  const short = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);
</script>

<div class="graph grid-canvas">
  <div class="pane" bind:clientWidth={width} onwheel={onWheel}>
    {#if board && board.chips.length}
      <svg
        width={board.width * zoom}
        height={board.height * zoom}
        viewBox="0 0 {board.width} {board.height}"
        role="group"
        aria-label="Links between notebooks"
        class:dim={hover !== null}
      >
        {#each board.traces as t (`${t.a}-${t.b}`)}
          {#if !lit(t.a, t.b)}<path class="trace" d={t.d} />{/if}
        {/each}
        <!-- The lit net goes on top of the others. -->
        {#each board.traces as t (`${t.a}-${t.b}`)}
          {#if lit(t.a, t.b)}<path class="trace lit" d={t.d} />{/if}
        {/each}

        {#each board.chips as c (c.folder)}
          <rect class="chip" x={c.x} y={c.y} width={c.w} height={c.h} rx="1" />
          <path class="notch" d="M{c.x + c.w / 2 - 7} {c.y}a7 7 0 0 0 14 0" />
          <text class="part" x={c.x + 16} y={c.y + HEAD_H / 2 + 5}>
            <tspan fill="var(--subject-{subjectColour(c.title.split(' / ')[0])})">●</tspan>
            {short(c.title, 24)}
          </text>
          {#each c.pins as p (p.note)}
            <g
              class="pin"
              class:open={p.note === open}
              class:lit={net?.has(p.note)}
              class:wired={p.degree > 0}
              role="button"
              tabindex="0"
              aria-label="{p.name}, {p.degree} {p.degree === 1 ? 'link' : 'links'}"
              onclick={() => app.selectNotebook(p.path)}
              onkeydown={(e) => onKey(e, p.path)}
              onpointerenter={() => (hover = p.note)}
              onpointerleave={() => (hover = null)}
              onfocus={() => (hover = p.note)}
              onblur={() => (hover = null)}
            >
              <title>{p.path}</title>
              <rect class="hit" x={c.x + 1} y={p.y - 11} width={c.w - 2} height="22" />
              <rect class="pad" x={c.x - 4} y={p.y - 4} width="8" height="8" rx="1" />
              <rect class="pad" x={c.x + c.w - 4} y={p.y - 4} width="8" height="8" rx="1" />
              <text x={c.x + 16} y={p.y + 4}>{short(p.name, 27)}</text>
              {#if p.degree}<text class="deg" x={c.x + c.w - 14} y={p.y + 4}>{p.degree}</text>{/if}
            </g>
          {/each}
        {/each}
      </svg>
    {:else}
      <p class="none">{graph ? "Nothing to show. Link notebooks with [[their name]]." : "Reading links…"}</p>
    {/if}
  </div>
  <div class="zoom">
    <button aria-label="Zoom out" title="Zoom out (Ctrl + wheel)" onclick={() => setZoom(zoom - 0.1)}><Minus size={14} strokeWidth={1.5} /></button>
    <button class="label" title="Reset zoom" onclick={() => setZoom(1)}>{Math.round(zoom * 100)} %</button>
    <button aria-label="Zoom in" title="Zoom in (Ctrl + wheel)" onclick={() => setZoom(zoom + 0.1)}><Plus size={14} strokeWidth={1.5} /></button>
  </div>
</div>

<style>
  .graph {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .pane {
    position: absolute;
    inset: 0;
    overflow: auto;
  }
  svg {
    display: block;
    margin: 0 auto;
  }
  .trace {
    fill: none;
    stroke: var(--muted);
    stroke-width: 1.5;
    opacity: 0.55;
    transition: opacity var(--dur-fast) var(--ease);
  }
  .dim .trace {
    opacity: 0.15;
  }
  .trace.lit,
  .dim .trace.lit {
    stroke: var(--accent);
    stroke-width: 2;
    opacity: 1;
  }
  .chip {
    fill: var(--surface);
    stroke: var(--ink);
  }
  .notch {
    fill: var(--paper);
    stroke: var(--ink);
  }
  .part {
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    fill: var(--text-muted);
  }
  .pin {
    cursor: pointer;
    outline: none;
    transition: opacity var(--dur-fast) var(--ease);
  }
  .pin text {
    font-family: var(--font-body);
    font-size: 13px;
    fill: var(--ink);
  }
  .pin .deg {
    font-family: var(--font-code);
    font-size: 11px;
    text-anchor: end;
    fill: var(--text-muted);
  }
  .dim .pin:not(.lit) {
    opacity: 0.35;
  }
  .hit {
    fill: transparent;
  }
  .pin:hover .hit,
  .pin:focus-visible .hit,
  .pin.open .hit {
    fill: var(--accent-soft);
  }
  .pad {
    fill: var(--surface);
    stroke: var(--muted);
  }
  .wired .pad {
    fill: var(--muted);
  }
  .pin.lit .pad {
    fill: var(--accent);
    stroke: var(--accent);
  }
  .none {
    margin: 22vh auto 0;
    text-align: center;
    font-size: 14px;
    color: var(--text-muted);
  }
  .zoom {
    position: absolute;
    right: 20px;
    bottom: 16px;
    display: flex;
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  .zoom button {
    display: grid;
    place-items: center;
    height: 28px;
    min-width: 30px;
    color: var(--text-muted);
  }
  .zoom button:hover {
    color: var(--accent);
  }
  .zoom .label {
    min-width: 54px;
  }
</style>
