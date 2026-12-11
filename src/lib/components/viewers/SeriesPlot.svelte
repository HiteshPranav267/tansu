<script lang="ts" module>
  export interface Series {
    name: string;
    y: number[];
  }
</script>

<script lang="ts">
  // Line plot of several series sharing an x axis, as plain SVG with hairline
  // axes. Log x for frequency sweeps. Hover shows the values under the cursor.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { formatSI } from "../../si";

  let {
    x,
    series,
    logX = false,
    xUnit = "",
    yUnit = "",
    yLabel = "",
    height = 220,
  }: {
    x: number[];
    series: Series[];
    logX?: boolean;
    xUnit?: string;
    yUnit?: string;
    yLabel?: string;
    height?: number;
  } = $props();

  const W = 680;
  const M = { l: 58, r: 14, t: 20, b: 28 };
  const H = $derived(height);

  const tx = (v: number) => (logX ? Math.log10(Math.max(v, 1e-300)) : v);

  function extent(vals: number[]): [number, number] {
    let lo = Infinity;
    let hi = -Infinity;
    for (const v of vals) {
      if (!Number.isFinite(v)) continue;
      if (v < lo) lo = v;
      if (v > hi) hi = v;
    }
    if (lo === Infinity) return [0, 1];
    if (lo === hi) return [lo - 1, hi + 1];
    const pad = (hi - lo) * 0.05;
    return [lo - pad, hi + pad];
  }

  const xr = $derived.by(() => {
    const t = x.map(tx).filter(Number.isFinite);
    return t.length ? ([Math.min(...t), Math.max(...t)] as [number, number]) : ([0, 1] as [number, number]);
  });
  const yr = $derived(extent(series.flatMap((s) => s.y)));
  const sx = (v: number) => M.l + ((tx(v) - xr[0]) / (xr[1] - xr[0] || 1)) * (W - M.l - M.r);
  const sy = (v: number) => H - M.b - ((v - yr[0]) / (yr[1] - yr[0])) * (H - M.t - M.b);

  function linTicks([lo, hi]: [number, number], n = 5): number[] {
    const raw = (hi - lo) / n;
    const mag = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
    const out: number[] = [];
    for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(+v.toPrecision(12));
    return out;
  }
  const xTicks = $derived(
    logX
      ? Array.from({ length: Math.floor(xr[1]) - Math.ceil(xr[0]) + 1 }, (_, i) => 10 ** (Math.ceil(xr[0]) + i))
      : linTicks(xr),
  );
  const yTicks = $derived(linTicks(yr));

  // At most ~2 points per pixel column: keep each bucket's min and max so
  // fast edges survive.
  function path(y: number[]): string {
    const n = Math.min(x.length, y.length);
    const cols = (W - M.l - M.r) * 2;
    const per = Math.max(1, Math.floor(n / cols));
    let d = "";
    let pen = false;
    const put = (i: number) => {
      if (!Number.isFinite(y[i]) || !Number.isFinite(tx(x[i]))) {
        pen = false;
        return;
      }
      d += `${pen ? "L" : "M"}${sx(x[i]).toFixed(1)},${sy(y[i]).toFixed(1)}`;
      pen = true;
    };
    for (let b = 0; b < n; b += per) {
      if (per === 1) {
        put(b);
        continue;
      }
      let lo = b;
      let hi = b;
      for (let i = b; i < Math.min(n, b + per); i++) {
        if (y[i] < y[lo]) lo = i;
        if (y[i] > y[hi]) hi = i;
      }
      put(Math.min(lo, hi));
      if (lo !== hi) put(Math.max(lo, hi));
    }
    return d;
  }

  const colours = $derived.by(() => {
    void app.theme;
    const p = palette();
    return [p.ink, p.accent, ...p.series.slice(1)];
  });

  let hover = $state<number | null>(null);
  function onMove(e: MouseEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    if (px < M.l || px > W - M.r) return void (hover = null);
    const t = xr[0] + ((px - M.l) / (W - M.l - M.r)) * (xr[1] - xr[0]);
    // x is sorted for SPICE data: binary search for the nearest point.
    let lo = 0;
    let hi = x.length - 1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (tx(x[mid]) < t) lo = mid;
      else hi = mid;
    }
    hover = Math.abs(tx(x[lo]) - t) < Math.abs(tx(x[hi]) - t) ? lo : hi;
  }
</script>

<figure>
  <svg viewBox="0 0 {W} {H}" role="img" aria-label="Plot of {series.map((s) => s.name).join(', ')}" onmousemove={onMove} onmouseleave={() => (hover = null)}>
    {#each yTicks as t (t)}
      <line class="grid" x1={M.l} x2={W - M.r} y1={sy(t)} y2={sy(t)} />
      <text class="tick" x={M.l - 6} y={sy(t) + 3} text-anchor="end">{formatSI(t, null, 3)}</text>
    {/each}
    {#each xTicks as t (t)}
      <line class="grid" x1={sx(t)} x2={sx(t)} y1={M.t} y2={H - M.b} />
      <text class="tick" x={sx(t)} y={H - M.b + 14} text-anchor="middle">{formatSI(t, null, 3)}</text>
    {/each}
    <line class="axis" x1={M.l} x2={W - M.r} y1={H - M.b} y2={H - M.b} />
    <line class="axis" x1={M.l} x2={M.l} y1={M.t} y2={H - M.b} />
    <text class="unit" x={W - M.r} y={H - 2} text-anchor="end">{xUnit}</text>
    <text class="unit" x={M.l - 6} y="10" text-anchor="end">{yLabel || yUnit}</text>
    {#each series as s, i (s.name)}
      <path d={path(s.y)} fill="none" stroke={colours[i % colours.length]} stroke-width="1.3" />
    {/each}
    {#if hover !== null}
      <line class="cursor" x1={sx(x[hover])} x2={sx(x[hover])} y1={M.t} y2={H - M.b} />
    {/if}
  </svg>
  <figcaption>
    {#each series as s, i (s.name)}
      <span class="key"><i style:background={colours[i % colours.length]}></i>{s.name}{#if hover !== null}<b>{formatSI(s.y[hover], yUnit || null)}</b>{/if}</span>
    {/each}
    {#if hover !== null}<span class="at">@ {formatSI(x[hover], xUnit || null)}</span>{/if}
  </figcaption>
</figure>

<style>
  figure {
    margin: 0;
  }
  svg {
    width: 100%;
    max-width: 760px;
    display: block;
    font-family: var(--font-ui);
  }
  .grid {
    stroke: var(--grid, var(--hairline));
    stroke-width: 1;
  }
  .axis {
    stroke: var(--hairline-strong);
  }
  .cursor {
    stroke: var(--accent);
    stroke-dasharray: 3 3;
  }
  .tick,
  .unit {
    font-size: 10px;
    fill: var(--text-muted);
  }
  figcaption {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 4px;
    font-family: var(--font-code);
    font-size: 11px;
    color: var(--text-muted);
  }
  .key {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .key i {
    width: 12px;
    height: 2px;
  }
  .key b {
    font-weight: 400;
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
</style>
