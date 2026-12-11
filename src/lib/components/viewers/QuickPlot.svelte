<script lang="ts">
  // A quick line / bar / scatter plot of a table's numeric columns, drawn as
  // plain SVG with hairline axes. First numeric column is x (or the row number).
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import type { Table } from "../../parsers/csv";

  let { table, numeric, kind }: { table: Table; numeric: boolean[]; kind: "line" | "bar" | "scatter" } = $props();

  const W = 640;
  const H = 240;
  const M = { l: 52, r: 12, t: 12, b: 30 };

  const cols = $derived(numeric.map((n, i) => (n ? i : -1)).filter((i) => i >= 0));
  const xCol = $derived(cols.length > 1 ? cols[0] : -1);
  const yCols = $derived((xCol >= 0 ? cols.slice(1) : cols).slice(0, 5));
  const rows = $derived(table.rows.slice(0, 5000));

  const xs = $derived(rows.map((r, i) => (xCol >= 0 ? Number(r[xCol]) : i)));
  const series = $derived(yCols.map((c) => rows.map((r) => (r[c]?.trim() ? Number(r[c]) : NaN))));

  function extent(vals: number[]): [number, number] {
    const f = vals.filter(Number.isFinite);
    if (!f.length) return [0, 1];
    let lo = Math.min(...f);
    let hi = Math.max(...f);
    if (lo === hi) [lo, hi] = [lo - 1, hi + 1];
    return [lo, hi];
  }

  /** Round tick steps: 1, 2, 5 × 10^n. */
  function ticks([lo, hi]: [number, number], n = 5): number[] {
    const raw = (hi - lo) / n;
    const mag = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
    const out: number[] = [];
    for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(+v.toPrecision(12));
    return out;
  }

  const xr = $derived(extent(xs));
  const yr = $derived.by(() => {
    const [lo, hi] = extent(series.flat());
    return kind === "bar" ? ([Math.min(0, lo), Math.max(0, hi)] as [number, number]) : ([lo, hi] as [number, number]);
  });
  const sx = (v: number) => M.l + ((v - xr[0]) / (xr[1] - xr[0])) * (W - M.l - M.r);
  const sy = (v: number) => H - M.b - ((v - yr[0]) / (yr[1] - yr[0])) * (H - M.t - M.b);
  const fmt = (v: number) => (Math.abs(v) >= 1e4 || (Math.abs(v) < 1e-3 && v !== 0) ? v.toExponential(1) : String(v));

  const colours = $derived.by(() => {
    void app.theme;
    const p = palette();
    return [p.ink, p.accent, ...p.series.slice(1)];
  });

  // Lines are drawn in x order, whatever order the rows are in.
  const order = $derived(xs.map((_, i) => i).sort((a, b) => xs[a] - xs[b]));

  function path(ys: number[]): string {
    let d = "";
    let pen = false;
    order.forEach((i) => {
      const y = ys[i];
      if (!Number.isFinite(y) || !Number.isFinite(xs[i])) {
        pen = false;
        return;
      }
      d += `${pen ? "L" : "M"}${sx(xs[i]).toFixed(1)},${sy(y).toFixed(1)}`;
      pen = true;
    });
    return d;
  }

  const barW = $derived(Math.max(1, ((W - M.l - M.r) / Math.max(rows.length, 1)) * 0.8 / Math.max(yCols.length, 1)));
</script>

{#if yCols.length === 0}
  <p class="none">No numeric columns to plot.</p>
{:else}
  <svg viewBox="0 0 {W} {H}" role="img" aria-label="Plot of {yCols.map((c) => table.header[c]).join(', ')}">
    {#each ticks(yr) as t (t)}
      <line class="grid" x1={M.l} x2={W - M.r} y1={sy(t)} y2={sy(t)} />
      <text class="tick" x={M.l - 6} y={sy(t) + 3} text-anchor="end">{fmt(t)}</text>
    {/each}
    {#each ticks(xr, 6) as t (t)}
      <text class="tick" x={sx(t)} y={H - M.b + 14} text-anchor="middle">{fmt(t)}</text>
    {/each}
    <line class="axis" x1={M.l} x2={W - M.r} y1={H - M.b} y2={H - M.b} />
    <line class="axis" x1={M.l} x2={M.l} y1={M.t} y2={H - M.b} />

    {#each series as ys, s (s)}
      {#if kind === "line"}
        <path d={path(ys)} fill="none" stroke={colours[s % colours.length]} stroke-width="1.4" />
      {:else if kind === "scatter"}
        {#each ys as y, i (i)}
          {#if Number.isFinite(y) && Number.isFinite(xs[i])}
            <circle cx={sx(xs[i])} cy={sy(y)} r="2.4" fill={colours[s % colours.length]} />
          {/if}
        {/each}
      {:else}
        {#each ys as y, i (i)}
          {#if Number.isFinite(y) && Number.isFinite(xs[i])}
            <rect
              x={sx(xs[i]) - (barW * yCols.length) / 2 + s * barW}
              y={Math.min(sy(y), sy(0))}
              width={barW}
              height={Math.abs(sy(y) - sy(0))}
              fill={colours[s % colours.length]}
            />
          {/if}
        {/each}
      {/if}
    {/each}
    <text class="label-x" x={W - M.r} y={H - 4} text-anchor="end">{xCol >= 0 ? table.header[xCol] : "row"}</text>
  </svg>
  <p class="legend">
    {#each yCols as c, s (c)}
      <span><i style="background: {colours[s % colours.length]}"></i>{table.header[c]}</span>
    {/each}
  </p>
{/if}

<style>
  svg {
    width: 100%;
    height: auto;
    display: block;
  }
  .grid {
    stroke: var(--grid);
  }
  .axis {
    stroke: var(--hairline-strong);
  }
  .tick,
  .label-x {
    font-family: var(--font-code);
    font-size: 10px;
    fill: var(--text-muted);
  }
  .legend {
    display: flex;
    gap: 14px;
    margin: 2px 0 0 52px;
    font-family: var(--font-code);
    font-size: 11px;
    color: var(--text-muted);
  }
  .legend i {
    display: inline-block;
    width: 10px;
    height: 2px;
    margin-right: 5px;
    vertical-align: middle;
  }
  .none {
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
