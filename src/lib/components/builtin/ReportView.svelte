<script lang="ts">
  // What a calculator worked out: a list of values, plots, tables and
  // generated code.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { plotSvg } from "../../render/plots";
  import type { Report } from "../../tools/core";
  import SeriesPlot from "../viewers/SeriesPlot.svelte";
  import GeneratedFiles from "./GeneratedFiles.svelte";

  let { report, notebook = null }: { report: Report; notebook?: string | null } = $props();

  const colours = $derived.by(() => {
    void app.theme; // redraw in the new colours
    return palette();
  });
</script>

<div class="report">
  {#if report.rows?.length}
    <dl>
      {#each report.rows as r, i (i)}
        <dt>{r.name}</dt>
        <dd class:warn={r.warn}>{r.value}</dd>
        <dd class="note" class:warn={r.warn}>{r.note ?? ""}</dd>
      {/each}
    </dl>
  {/if}
  {#each report.tables ?? [] as t (t.title)}
    <div class="table">
      <span class="label">{t.title}</span>
      <table>
        <thead><tr>{#each t.header as h (h)}<th>{h}</th>{/each}</tr></thead>
        <tbody>{#each t.rows as row, i (i)}<tr>{#each row as c, k (k)}<td>{c}</td>{/each}</tr>{/each}</tbody>
      </table>
    </div>
  {/each}
  {#each report.plots ?? [] as p (p.title)}
    <div class="plot">
      <span class="label">{p.title}</span>
      {#if p.kind === "line"}
        <SeriesPlot x={p.x} series={p.series} logX={p.logX} xUnit={p.xUnit} yUnit={p.yUnit} yLabel={p.yLabel} height={p.height ?? 220} />
      {:else}
        <!-- Built here from numbers; every label is escaped. -->
        <div class="svg">{@html plotSvg(p, colours)}</div>
      {/if}
    </div>
  {/each}
  {#if report.files?.length}<GeneratedFiles files={report.files} {notebook} />{/if}
  {#each report.notes ?? [] as n (n)}<p class="foot">{n}</p>{/each}
</div>

<style>
  .report {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content max-content minmax(0, 1fr);
    gap: 3px 20px;
    margin: 0;
    font-size: 13px;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-family: var(--font-code);
    font-variant-numeric: tabular-nums;
    font-variant-ligatures: none;
    color: var(--ink);
    user-select: text;
  }
  .note {
    font-family: var(--font-body);
    color: var(--text-muted);
  }
  .warn {
    color: var(--warning);
  }
  .plot,
  .table {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-x: auto;
  }
  .svg :global(svg) {
    display: block;
    max-width: 100%;
    height: auto;
  }
  table {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    width: max-content;
    user-select: text;
  }
  th,
  td {
    text-align: left;
    padding: 3px 18px 3px 0;
    border-bottom: 1px solid var(--hairline);
  }
  th {
    font-weight: 400;
    color: var(--text-muted);
  }
  .foot {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
