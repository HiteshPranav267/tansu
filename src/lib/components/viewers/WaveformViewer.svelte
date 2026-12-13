<script lang="ts">
  // VCD waveform viewer: signal list on the left, traces on a canvas.
  // Click = cursor · Shift+click = second cursor · drag = pan · Ctrl+wheel = zoom · Shift+wheel = pan.
  import { ZoomIn, ZoomOut, Maximize2 } from "@lucide/svelte";
  import { api, type Vcd } from "../../api";
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { formatSI } from "../../si";
  import { AXIS, ROW, draw, formatValue, valueAt, type Radix } from "./wave-draw";

  let {
    notebook,
    src,
    load = api.readVcd,
  }: {
    notebook: string;
    src: string;
    /** Where the signals come from: a VCD by default, or a logic capture. */
    load?: (notebook: string, rel: string) => Promise<Vcd>;
  } = $props();

  let vcd = $state<Vcd | null>(null);
  let error = $state<string | null>(null);
  let t0 = $state(0);
  let t1 = $state(1);
  let cursor = $state<number | null>(null);
  let cursorB = $state<number | null>(null);
  let selected = $state(0);
  let radix = $state<Radix>("hex");
  let width = $state(600);
  let canvas = $state<HTMLCanvasElement | null>(null);

  $effect(() => {
    const [n, s] = [notebook, src];
    error = null;
    load(n, s)
      .then((v) => {
        vcd = v;
        t0 = 0;
        t1 = Math.max(v.end, 1);
        cursor = null;
        cursorB = null;
      })
      .catch((e) => (error = String(e)));
  });

  const signals = $derived(vcd?.signals ?? []);
  const height = $derived(AXIS + signals.length * ROW);

  // Redraw whenever anything visible changes (including the theme).
  $effect(() => {
    if (!canvas || !vcd) return;
    void app.theme;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const p = palette();
    draw({
      ctx,
      width,
      signals,
      t0,
      t1,
      end: vcd.end,
      cursor,
      cursorB,
      label: seconds,
      selected,
      radix,
      colors: { ink: p.ink, muted: p.muted, grid: p.grid, accent: p.accent, warning: p.warning, paper: p.paper, font: p.fontCode },
    });
  });

  /** Ticks → "12.5 ns", from the dump's timescale ("10ns", "1 ps"). */
  const tick = $derived.by(() => {
    const m = vcd?.timescale.match(/^(\d*)\s*(fs|ps|ns|us|ms|s)$/);
    const unit = { fs: 1e-15, ps: 1e-12, ns: 1e-9, us: 1e-6, ms: 1e-3, s: 1 }[m?.[2] ?? "ns"] ?? 1e-9;
    return (Number(m?.[1]) || 1) * unit;
  });
  const seconds = (t: number) => formatSI(+(t * tick).toPrecision(9), "s", 6);

  const timeAt = (px: number) => t0 + (px / width) * (t1 - t0);

  function zoom(factor: number, centre = (t0 + t1) / 2) {
    if (!vcd) return;
    const span = Math.min(Math.max((t1 - t0) * factor, 2), vcd.end * 4 || 10);
    const ratio = (centre - t0) / (t1 - t0);
    t0 = centre - span * ratio;
    t1 = t0 + span;
  }

  function fit() {
    t0 = 0;
    t1 = Math.max(vcd?.end ?? 1, 1);
  }

  function pan(dt: number) {
    t0 += dt;
    t1 += dt;
  }

  function onWheel(e: WheelEvent) {
    if (e.ctrlKey) {
      e.preventDefault();
      zoom(e.deltaY > 0 ? 1.25 : 0.8, timeAt(e.offsetX));
    } else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      e.preventDefault();
      pan(((e.shiftKey ? e.deltaY : e.deltaX) / width) * (t1 - t0));
    }
    // A plain vertical wheel scrolls the notebook as usual.
  }

  let drag: { x: number; t0: number; moved: boolean } | null = null;
  function onDown(e: PointerEvent) {
    drag = { x: e.clientX, t0, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    if (Math.abs(dx) > 3) drag.moved = true;
    if (drag.moved) {
      const span = t1 - t0;
      t0 = drag.t0 - (dx / width) * span;
      t1 = t0 + span;
    }
  }
  function onUp(e: PointerEvent) {
    if (drag && !drag.moved) {
      const at = Math.round(timeAt(e.offsetX));
      if (e.shiftKey && cursor !== null) cursorB = at;
      else [cursor, cursorB] = [at, null];
      const row = Math.floor((e.offsetY - AXIS) / ROW);
      if (row >= 0 && row < signals.length) selected = row;
    }
    drag = null;
  }

  // Last part of the name, plus its scope when two signals share it (tb.clk / dut.clk).
  const labels = $derived.by(() => {
    const last = signals.map((s) => s.name.split(".").pop() ?? s.name);
    const count = new Map<string, number>();
    for (const l of last) count.set(l, (count.get(l) ?? 0) + 1);
    return signals.map((s, i) => {
      if ((count.get(last[i]) ?? 0) < 2) return last[i];
      const parts = s.name.split(".");
      return parts.slice(-2).join(".");
    });
  });
</script>

<div class="wave">
  <div class="bar">
    <span class="label">Waveform · {src.split("/").pop()}</span>
    {#if vcd}
      <span class="readout label">
        {#if cursor === null}Click to place cursor
        {:else if cursorB === null}T = {seconds(cursor)} · Shift+click to measure
        {:else}ΔT = {seconds(Math.abs(cursorB - cursor))}{#if cursorB !== cursor}&nbsp;· {formatSI(1 / (Math.abs(cursorB - cursor) * tick), "Hz")}{/if}{/if}
      </span>
      <span class="tools">
        <select bind:value={radix} aria-label="Number format">
          <option value="hex">HEX</option>
          <option value="dec">DEC</option>
          <option value="bin">BIN</option>
        </select>
        <button title="Zoom in (Ctrl+wheel)" aria-label="Zoom in" onclick={() => zoom(0.5, cursor ?? undefined)}><ZoomIn size={14} strokeWidth={1.5} /></button>
        <button title="Zoom out" aria-label="Zoom out" onclick={() => zoom(2, cursor ?? undefined)}><ZoomOut size={14} strokeWidth={1.5} /></button>
        <button title="Fit" aria-label="Fit whole dump" onclick={fit}><Maximize2 size={13} strokeWidth={1.5} /></button>
      </span>
    {/if}
  </div>

  {#if error}
    <p class="err">{error}</p>
  {:else if !vcd}
    <p class="muted">Reading waveform…</p>
  {:else if signals.length === 0}
    <p class="muted">The dump has no signals.</p>
  {:else}
    <div class="body">
      <ul class="names" style="padding-top: {AXIS}px">
        {#each signals as s, i (s.name)}
          <li class:sel={i === selected} title="{s.name} · {s.kind} [{s.width}]">
            <button onclick={() => (selected = i)}>
              <span class="n">{labels[i]}</span>
              <span class="v">{cursor !== null ? formatValue(s, valueAt(s, cursor), radix) : ""}</span>
            </button>
          </li>
        {/each}
      </ul>
      <div class="plot" bind:clientWidth={width}>
        <canvas
          bind:this={canvas}
          style="width: {width}px; height: {height}px"
          onwheel={onWheel}
          onpointerdown={onDown}
          onpointermove={onMove}
          onpointerup={onUp}
          aria-label="Waveform traces"
        ></canvas>
      </div>
    </div>
    {#if vcd.truncated}<p class="muted">Large dump: only the first two million changes are shown.</p>{/if}
  {/if}
</div>

<style>
  .wave {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .readout {
    text-transform: none;
    margin-left: auto;
    color: var(--accent);
  }
  .tools {
    display: flex;
    gap: 2px;
    align-items: center;
  }
  .tools button {
    width: 24px;
    height: 22px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }
  .tools button:hover {
    color: var(--ink);
  }
  select {
    height: 22px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .body {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr);
    border: 1px solid var(--hairline);
    max-height: 440px;
    overflow: auto;
    background: var(--surface);
  }
  .names {
    list-style: none;
    margin: 0;
    padding-left: 0;
    border-right: 1px solid var(--hairline);
  }
  .names li {
    height: 26px;
  }
  .names button {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-ligatures: none;
    color: var(--ink);
    text-align: left;
  }
  .names .n {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .names .v {
    color: var(--text-muted);
    font-size: 11px;
  }
  .names li.sel button {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .plot {
    min-width: 0;
  }
  canvas {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  .muted {
    font-size: 12px;
    color: var(--text-muted);
    margin: 0;
  }
  .err {
    font-size: 12px;
    color: var(--error);
    margin: 0;
  }
</style>
