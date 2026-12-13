<script lang="ts">
  // Sampled traces on a canvas, like a scope screen. Click = cursor A,
  // Shift+click = cursor B, drag = pan, Ctrl+wheel = zoom, double-click = fit.
  import { ZoomIn, ZoomOut, Maximize2 } from "@lucide/svelte";
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { indexAt, type Trace } from "../../parsers/scope";
  import { formatSI } from "../../si";
  import { tickStep } from "./wave-draw";

  let {
    t,
    traces,
    height = 260,
    a = $bindable(null),
    b = $bindable(null),
    view = $bindable(null),
  }: {
    t: Float64Array;
    traces: Trace[];
    height?: number;
    a?: number | null;
    b?: number | null;
    /** Visible time range; null = everything. */
    view?: [number, number] | null;
  } = $props();

  let width = $state(640);
  let canvas = $state<HTMLCanvasElement | null>(null);

  const M = { l: 52, r: 8, t: 8, b: 20 };
  const full = $derived<[number, number]>([t[0], t[t.length - 1] > t[0] ? t[t.length - 1] : t[0] + 1]);
  const range = $derived(view ?? full);
  const plotW = $derived(Math.max(width - M.l - M.r, 10));

  // The voltage scale stays put while panning: it covers the whole capture.
  const yr = $derived.by<[number, number]>(() => {
    let lo = Infinity;
    let hi = -Infinity;
    for (const tr of traces) for (const v of tr.y) if (Number.isFinite(v)) [lo, hi] = [Math.min(lo, v), Math.max(hi, v)];
    if (lo === Infinity) return [-1, 1];
    const pad = (hi - lo) * 0.08 || Math.abs(hi) * 0.1 || 1;
    return [lo - pad, hi + pad];
  });

  const sx = (x: number) => M.l + ((x - range[0]) / (range[1] - range[0])) * plotW;
  const sy = (y: number) => height - M.b - ((y - yr[0]) / (yr[1] - yr[0])) * (height - M.t - M.b);
  const timeAt = (px: number) => range[0] + ((px - M.l) / plotW) * (range[1] - range[0]);

  const colours = $derived.by(() => {
    void app.theme;
    const p = palette();
    return [p.ink, p.accent, ...p.series.slice(1)];
  });

  $effect(() => {
    if (!canvas) return;
    void app.theme;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    const c = canvas.getContext("2d");
    if (!c) return;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.clearRect(0, 0, width, height);
    const p = palette();
    c.font = `10px ${p.fontUi}`;
    c.lineWidth = 1;
    c.textBaseline = "middle";

    const rule = (x0: number, y0: number, x1: number, y1: number) => {
      c.beginPath();
      c.moveTo(Math.round(x0) + 0.5, Math.round(y0) + 0.5);
      c.lineTo(Math.round(x1) + 0.5, Math.round(y1) + 0.5);
      c.stroke();
    };
    c.strokeStyle = p.grid;
    c.fillStyle = p.muted;
    const xs = tickStep(range[1] - range[0], plotW);
    c.textAlign = "center";
    for (let x = Math.ceil(range[0] / xs) * xs; x <= range[1]; x += xs) {
      rule(sx(x), M.t, sx(x), height - M.b);
      c.fillText(formatSI(+x.toPrecision(10), "s", 5), Math.min(Math.max(sx(x), M.l + 10), width - 24), height - M.b / 2);
    }
    const ys = tickStep(yr[1] - yr[0], (height - M.t - M.b) * 2);
    c.textAlign = "right";
    for (let y = Math.ceil(yr[0] / ys) * ys; y <= yr[1]; y += ys) {
      rule(M.l, sy(y), width - M.r, sy(y));
      c.fillText(formatSI(Math.abs(y) < ys * 1e-6 ? 0 : +y.toPrecision(10), null, 4), M.l - 6, sy(y));
    }
    c.strokeStyle = p.hairlineStrong;
    c.strokeRect(M.l + 0.5, M.t + 0.5, plotW, height - M.t - M.b);

    c.save();
    c.beginPath();
    c.rect(M.l, M.t, plotW, height - M.t - M.b);
    c.clip();
    const i0 = Math.max(indexAt(t, range[0]) - 1, 0);
    const i1 = Math.min(indexAt(t, range[1]) + 2, t.length - 1);
    // Many samples per pixel: draw each column's lowest and highest value.
    const per = Math.max(1, Math.floor((i1 - i0) / (plotW * 2)));
    traces.forEach((tr, k) => {
      c.strokeStyle = colours[k % colours.length];
      c.lineWidth = 1.3;
      c.beginPath();
      for (let i = i0; i <= i1; i += per) {
        if (per === 1) {
          c.lineTo(sx(t[i]), sy(tr.y[i]));
          continue;
        }
        let lo = i;
        let hi = i;
        for (let j = i; j < Math.min(i + per, i1 + 1); j++) {
          if (tr.y[j] < tr.y[lo]) lo = j;
          if (tr.y[j] > tr.y[hi]) hi = j;
        }
        const [p0, p1] = lo < hi ? [lo, hi] : [hi, lo];
        c.lineTo(sx(t[p0]), sy(tr.y[p0]));
        c.lineTo(sx(t[p1]), sy(tr.y[p1]));
      }
      c.stroke();
    });
    c.strokeStyle = p.accent;
    c.fillStyle = p.accent;
    c.lineWidth = 1;
    c.textAlign = "left";
    for (const [name, at, dash] of [["A", a, []], ["B", b, [4, 3]]] as [string, number | null, number[]][]) {
      if (at === null) continue;
      c.setLineDash(dash);
      rule(sx(at), M.t, sx(at), height);
      c.setLineDash([]);
      c.fillText(name, sx(at) + 4, M.t + 8);
    }
    c.restore();
  });

  function zoom(k: number, centre = (range[0] + range[1]) / 2) {
    const span = Math.min((range[1] - range[0]) * k, full[1] - full[0]);
    const r = (centre - range[0]) / (range[1] - range[0]);
    place(centre - span * r, span);
  }
  /** Show `span` seconds from `start`, kept inside the capture. */
  function place(start: number, span: number) {
    const s = Math.min(Math.max(start, full[0]), full[1] - span);
    view = span >= (full[1] - full[0]) * 0.999 ? null : [s, s + span];
  }
  function onWheel(e: WheelEvent) {
    if (e.ctrlKey) zoom(e.deltaY > 0 ? 1.25 : 0.8, timeAt(e.offsetX));
    else if (e.shiftKey) place(range[0] + (e.deltaY / plotW) * (range[1] - range[0]), range[1] - range[0]);
    else return; // a plain wheel scrolls the notebook
    e.preventDefault();
  }

  let drag: { x: number; start: number; moved: boolean } | null = null;
  function onDown(e: PointerEvent) {
    drag = { x: e.clientX, start: range[0], moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    if (Math.abs(dx) > 3) drag.moved = true;
    if (drag.moved) place(drag.start - (dx / plotW) * (range[1] - range[0]), range[1] - range[0]);
  }
  function onUp(e: PointerEvent) {
    if (drag && !drag.moved) {
      const at = t[indexAt(t, timeAt(e.offsetX))];
      if (e.shiftKey && a !== null) b = at;
      else [a, b] = [at, null];
    }
    drag = null;
  }
</script>

<div class="trace" bind:clientWidth={width}>
  <div class="tools">
    <button title="Zoom in (Ctrl+wheel)" aria-label="Zoom in" onclick={() => zoom(0.5, a ?? undefined)}><ZoomIn size={14} strokeWidth={1.5} /></button>
    <button title="Zoom out" aria-label="Zoom out" onclick={() => zoom(2, a ?? undefined)}><ZoomOut size={14} strokeWidth={1.5} /></button>
    <button title="Fit" aria-label="Fit whole capture" onclick={() => (view = null)}><Maximize2 size={13} strokeWidth={1.5} /></button>
  </div>
  <canvas
    bind:this={canvas}
    style="width: {width}px; height: {height}px"
    onwheel={onWheel}
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    ondblclick={() => (view = null)}
    aria-label="Traces: {traces.map((s) => s.name).join(', ')}"
  ></canvas>
</div>

<style>
  .trace {
    position: relative;
    min-width: 0;
  }
  canvas {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  .tools {
    position: absolute;
    top: 10px;
    right: 12px;
    display: flex;
    background: var(--surface);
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
</style>
