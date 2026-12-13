<script lang="ts">
  // `[[scope:assets/x.csv]]`: an oscilloscope capture with cursors and the
  // usual measurements (over the part between the cursors, when both are set).
  import { api } from "../../api";
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { indexAt, measure, parseScope, type ScopeCapture } from "../../parsers/scope";
  import { formatSI } from "../../si";
  import TracePlot from "./TracePlot.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();

  // `$state.raw`: big arrays stay plain, without Svelte's change tracking.
  let cap = $state.raw<ScopeCapture | null>(null);
  let error = $state<string | null>(null);
  let off = $state<Record<string, boolean>>({});
  let a = $state<number | null>(null);
  let b = $state<number | null>(null);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readAssetText(n, s, 64 * 1024 * 1024)
      .then((text) => ((cap = parseScope(text)), (error = null)))
      .catch((e) => (error = (e as Error).message ?? String(e)));
  });

  const colours = $derived.by(() => {
    void app.theme;
    const p = palette();
    return [p.ink, p.accent, ...p.series.slice(1)];
  });
  const shown = $derived(cap?.traces.map((tr, i) => ({ tr, i })).filter(({ tr }) => !off[tr.name]) ?? []);
  const span = $derived.by<[number, number]>(() => {
    if (!cap) return [0, 0];
    if (a === null || b === null) return [0, cap.t.length - 1];
    return [indexAt(cap.t, Math.min(a, b)), indexAt(cap.t, Math.max(a, b))];
  });
  const at = (y: Float64Array, time: number) => y[indexAt(cap!.t, time)];
</script>

{#if error}<p class="msg err">{error}</p>
{:else if !cap}<p class="msg">Reading {src}…</p>
{:else}
  <div class="scope">
    <header>
      <span class="label">Scope · {src.split("/").pop()}</span>
      <span class="label read">
        {#if a === null}Click for cursor A
        {:else if b === null}A = {formatSI(a, "s", 5)} · Shift+click for B
        {:else}Δt = {formatSI(Math.abs(b - a), "s", 5)}{#if a !== b}&nbsp;· 1/Δt = {formatSI(1 / Math.abs(b - a), "Hz", 5)}{/if}{/if}
      </span>
    </header>
    <TracePlot t={cap.t} traces={shown.map((s) => s.tr)} bind:a bind:b />
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>Channel</th><th>Vpp</th><th>Min</th><th>Max</th><th>Mean</th><th>RMS</th><th>Freq</th>
            {#if a !== null}<th>At A</th>{/if}
            {#if a !== null && b !== null}<th>B − A</th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each cap.traces as tr, i (i)}
            {@const m = measure(cap.t, tr.y, span[0], span[1])}
            {@const k = shown.findIndex((s) => s.i === i)}
            <tr class:off={off[tr.name]}>
              <td>
                <button onclick={() => (off[tr.name] = !off[tr.name])} aria-pressed={!off[tr.name]} title="Show / hide">
                  <i style:background={k < 0 ? "transparent" : colours[k % colours.length]}></i>{tr.name}
                </button>
              </td>
              {#each [m.vpp, m.min, m.max, m.mean, m.rms] as v, j (j)}<td>{formatSI(v, tr.unit)}</td>{/each}
              <td>{m.freq ? formatSI(m.freq, "Hz") : "–"}</td>
              {#if a !== null}<td>{formatSI(at(tr.y, a), tr.unit)}</td>{/if}
              {#if a !== null && b !== null}<td>{formatSI(at(tr.y, b) - at(tr.y, a), tr.unit)}</td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="msg">
      {cap.t.length.toLocaleString("en")} samples{#if a !== null && b !== null}&nbsp;· measured between the cursors{/if}
    </p>
  </div>
{/if}

<style>
  .scope {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .read {
    color: var(--accent);
    text-transform: none;
  }
  .msg {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 2px 14px 2px 0;
    border-bottom: 1px solid var(--hairline);
    text-align: right;
    white-space: nowrap;
  }
  th {
    font-weight: 400;
    color: var(--text-muted);
  }
  th:first-child,
  td:first-child {
    text-align: left;
  }
  td button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font: inherit;
  }
  td i {
    width: 12px;
    height: 2px;
    outline: 1px solid var(--hairline);
  }
  .off {
    color: var(--text-muted);
  }
</style>
