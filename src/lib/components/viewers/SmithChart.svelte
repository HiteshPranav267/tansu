<script lang="ts">
  // Reflection coefficients on a Smith chart (normalised impedance grid).
  // Moving over the chart reads out the nearest point of any trace.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { formatSI } from "../../si";

  let {
    freq,
    z0,
    traces,
  }: { freq: number[]; z0: number; traces: { name: string; re: number[]; im: number[] }[] } = $props();

  const R = 180;
  const C = R + 20;
  const x = (re: number) => C + re * R;
  const y = (im: number) => C - im * R;

  const colours = $derived.by(() => {
    void app.theme;
    const p = palette();
    return [p.accent, p.ink, ...p.series.slice(1)];
  });

  /** Arc of constant reactance, from the edge of the chart to the open point (1, 0). */
  function reactance(v: number): string {
    const d = v * v + 1;
    const [ex, ey] = [(v * v - 1) / d, (2 * v) / d];
    const r = Math.abs(R / v);
    return `M${x(1)},${y(0)}A${r},${r} 0 0 ${v > 0 ? 1 : 0} ${x(ex)},${y(ey)}`;
  }

  const path = (t: { re: number[]; im: number[] }) =>
    t.re.map((r, i) => `${i ? "L" : "M"}${x(r).toFixed(2)},${y(t.im[i]).toFixed(2)}`).join("");

  let hover = $state<{ k: number; i: number } | null>(null);
  function onMove(e: MouseEvent) {
    const box = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    const px = ((e.clientX - box.left) / box.width) * 2 * C;
    const py = ((e.clientY - box.top) / box.height) * 2 * C;
    let best = 400; // within 20 px
    hover = null;
    traces.forEach((t, k) =>
      t.re.forEach((r, i) => {
        const d = (x(r) - px) ** 2 + (y(t.im[i]) - py) ** 2;
        if (d < best) [best, hover] = [d, { k, i }];
      }),
    );
  }

  const read = $derived.by(() => {
    if (!hover) return null;
    const t = traces[hover.k];
    const [g, h] = [t.re[hover.i], t.im[hover.i]];
    const d = (1 - g) ** 2 + h * h;
    const mag = Math.hypot(g, h);
    return {
      name: t.name,
      at: formatSI(freq[hover.i], "Hz", 5),
      r: (z0 * (1 - g * g - h * h)) / d,
      x: (z0 * 2 * h) / d,
      vswr: mag < 1 ? (1 + mag) / (1 - mag) : Infinity,
    };
  });
</script>

<figure>
  <svg viewBox="0 0 {2 * C} {2 * C}" role="img" aria-label="Smith chart of {traces.map((t) => t.name).join(', ')}" onmousemove={onMove} onmouseleave={() => (hover = null)}>
    <defs><clipPath id="smith-edge"><circle cx={C} cy={C} r={R} /></clipPath></defs>
    <g class="grid" clip-path="url(#smith-edge)">
      <line x1={x(-1)} x2={x(1)} y1={C} y2={C} />
      {#each [0.2, 0.5, 1, 2, 5] as r (r)}
        <circle cx={x(r / (r + 1))} cy={C} r={R / (r + 1)} />
      {/each}
      {#each [0.2, 0.5, 1, 2, 5, -0.2, -0.5, -1, -2, -5] as v (v)}<path d={reactance(v)} />{/each}
    </g>
    <circle class="edge" cx={C} cy={C} r={R} />
    {#each [0.2, 0.5, 1, 2, 5] as r (r)}
      <text x={x((r - 1) / (r + 1)) + 3} y={C - 3}>{r}</text>
    {/each}
    {#each [0.5, 1, 2, -0.5, -1, -2] as v (v)}
      {@const d = v * v + 1}
      <text x={x(((v * v - 1) / d) * 1.06)} y={y(((2 * v) / d) * 1.06) + 3} text-anchor="middle">{v > 0 ? "+" : "−"}j{Math.abs(v)}</text>
    {/each}
    {#each traces as t, k (t.name)}
      <path class="trace" d={path(t)} stroke={colours[k % colours.length]} />
      <circle cx={x(t.re[0])} cy={y(t.im[0])} r="3" fill={colours[k % colours.length]} />
    {/each}
    {#if hover}
      <circle class="dot" cx={x(traces[hover.k].re[hover.i])} cy={y(traces[hover.k].im[hover.i])} r="5" />
    {/if}
  </svg>
  <figcaption>
    {#each traces as t, k (t.name)}<span class="key"><i style:background={colours[k % colours.length]}></i>{t.name}</span>{/each}
    {#if read}
      <span class="read">{read.name} @ {read.at}</span>
      <span class="read">Z = {formatSI(read.r, null)} {read.x < 0 ? "−" : "+"} j{formatSI(Math.abs(read.x), null)} Ω</span>
      <span class="read">VSWR {Number.isFinite(read.vswr) ? read.vswr.toFixed(2) : "∞"}</span>
    {:else}
      <span>Dot: lowest frequency. Grid: impedance ÷ {formatSI(z0, "Ω")}.</span>
    {/if}
  </figcaption>
</figure>

<style>
  figure {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    align-items: flex-start;
  }
  svg {
    width: 400px;
    max-width: 100%;
    font-family: var(--font-ui);
  }
  .grid {
    fill: none;
    stroke: var(--hairline);
  }
  .edge {
    fill: none;
    stroke: var(--hairline-strong);
  }
  text {
    font-size: 9px;
    fill: var(--text-muted);
  }
  .trace {
    fill: none;
    stroke-width: 1.6;
  }
  .dot {
    fill: none;
    stroke: var(--ink);
    stroke-width: 1.5;
  }
  figcaption {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 12px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--text-muted);
    max-width: 240px;
  }
  .key {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink);
  }
  .key i {
    width: 12px;
    height: 2px;
  }
  .read {
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
</style>
