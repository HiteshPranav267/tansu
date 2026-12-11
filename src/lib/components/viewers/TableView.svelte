<script lang="ts">
  // A CSV table: click a header to sort, toggle a quick plot of numeric columns.
  import { Table2, ChartLine, ChartColumn, ChartScatter } from "@lucide/svelte";
  import { numericColumns, type Table } from "../../parsers/csv";
  import QuickPlot from "./QuickPlot.svelte";

  let { table, caption = "" }: { table: Table; caption?: string } = $props();

  type View = "table" | "line" | "bar" | "scatter";
  let view = $state<View>("table");
  let sortCol = $state(-1);
  let sortDir = $state<1 | -1>(1);
  let showAll = $state(false);

  const numeric = $derived(numericColumns(table));
  const sorted = $derived.by(() => {
    if (sortCol < 0) return table.rows;
    const c = sortCol;
    const num = numeric[c];
    return [...table.rows].sort((a, b) => {
      const x = a[c] ?? "";
      const y = b[c] ?? "";
      return (num ? Number(x) - Number(y) : x.localeCompare(y, undefined, { numeric: true })) * sortDir;
    });
  });
  const LIMIT = 200;
  const shown = $derived(showAll ? sorted : sorted.slice(0, LIMIT));

  function sortBy(c: number) {
    if (sortCol === c) sortDir = sortDir === 1 ? -1 : 1;
    else {
      sortCol = c;
      sortDir = 1;
    }
  }

  const views: { id: View; label: string; icon: typeof Table2 }[] = [
    { id: "table", label: "Table", icon: Table2 },
    { id: "line", label: "Line plot", icon: ChartLine },
    { id: "bar", label: "Bar plot", icon: ChartColumn },
    { id: "scatter", label: "Scatter plot", icon: ChartScatter },
  ];
</script>

<div class="tv">
  <div class="bar">
    <span class="label">{caption || "Table"} · {table.rows.length} rows × {table.header.length} cols</span>
    <span class="views" role="radiogroup" aria-label="View">
      {#each views as v (v.id)}
        {@const Icon = v.icon}
        <button role="radio" aria-checked={view === v.id} class:on={view === v.id} title={v.label} onclick={() => (view = v.id)}>
          <Icon size={14} strokeWidth={1.5} />
        </button>
      {/each}
    </span>
  </div>

  {#if view === "table"}
    <div class="scroll">
      <table>
        <thead>
          <tr>
            {#each table.header as h, c (c)}
              <th class:num={numeric[c]} onclick={() => sortBy(c)} aria-sort={sortCol === c ? (sortDir === 1 ? "ascending" : "descending") : "none"}>
                {h}{#if sortCol === c}<span class="dir">{sortDir === 1 ? "▲" : "▼"}</span>{/if}
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each shown as r, i (i)}
            <tr>
              {#each table.header as _, c (c)}<td class:num={numeric[c]}>{r[c] ?? ""}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if sorted.length > LIMIT && !showAll}
      <button class="more label" onclick={() => (showAll = true)}>Show all {sorted.length} rows</button>
    {/if}
  {:else}
    <QuickPlot {table} {numeric} kind={view} />
  {/if}
</div>

<style>
  .tv {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .views {
    display: flex;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .views button {
    width: 26px;
    height: 22px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }
  .views button + button {
    border-left: 1px solid var(--hairline);
  }
  .views button.on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .scroll {
    max-height: 360px;
    overflow: auto;
    border: 1px solid var(--hairline);
  }
  table {
    border-collapse: collapse;
    width: 100%;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    font-variant-ligatures: none;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface-inset);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    user-select: none;
  }
  th,
  td {
    padding: 3px 10px;
    border-bottom: 1px solid var(--hairline);
    white-space: nowrap;
    color: var(--ink);
  }
  .num {
    text-align: right;
  }
  .dir {
    margin-left: 4px;
    font-size: 8px;
    color: var(--accent);
  }
  tbody tr:hover td {
    background: var(--surface-inset);
  }
  .more {
    align-self: flex-start;
    color: var(--accent);
  }
</style>
