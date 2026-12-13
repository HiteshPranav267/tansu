<script lang="ts">
  // `[[sparam:assets/x.s2p]]`: magnitude, phase and a Smith chart from a
  // Touchstone file.
  import { api, type Touchstone } from "../../api";
  import { unwrapPhase } from "../../plotmath";
  import { formatSI } from "../../si";
  import SeriesPlot from "./SeriesPlot.svelte";
  import SmithChart from "./SmithChart.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let data = $state.raw<Touchstone | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<string[]>([]);
  let view = $state<"db" | "phase" | "smith">("db");

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readTouchstone(n, s)
      .then((t) => {
        data = t;
        error = null;
        // Two ports: S11 and S21 tell the story. More: the first row.
        picked = t.ports === 2 ? [`${t.parameter}11`, `${t.parameter}21`] : t.params.slice(0, 4).map((p) => p.name);
      })
      .catch((e) => (error = String(e)));
  });

  const shown = $derived(data?.params.filter((p) => picked.includes(p.name)) ?? []);
  // Reflections only: S21 has no meaning on a Smith chart.
  const reflections = $derived(data?.params.filter((_, i) => Math.floor(i / data!.ports) === i % data!.ports) ?? []);
  // A sweep over more than two decades reads better on a log axis.
  const logX = $derived(!!data && data.freq[0] > 0 && data.freq[data.freq.length - 1] / data.freq[0] > 100);

  const db = (re: number[], im: number[]) => re.map((r, i) => 20 * Math.log10(Math.hypot(r, im[i]) || 1e-15));
  const phase = (re: number[], im: number[]) => unwrapPhase(re.map((r, i) => (Math.atan2(im[i], r) * 180) / Math.PI));

  function toggle(name: string) {
    picked = picked.includes(name) ? picked.filter((p) => p !== name) : [...picked, name];
  }
</script>

{#if error}<p class="msg err">{error}</p>
{:else if !data}<p class="msg">Reading {src}…</p>
{:else}
  <div class="sp">
    <header>
      <span class="label">{src.split("/").pop()} · {data.ports}-port · {data.freq.length} points · Z0 {formatSI(data.z0, "Ω")}</span>
      <span class="views" role="radiogroup" aria-label="View">
        {#each [["db", "Mag"], ["phase", "Phase"], ["smith", "Smith"]] as [id, label] (id)}
          {#if id !== "smith" || data.parameter === "S"}
            <button role="radio" aria-checked={view === id} class:on={view === id} onclick={() => (view = id as typeof view)}>{label}</button>
          {/if}
        {/each}
      </span>
    </header>
    {#if view === "smith"}
      <SmithChart freq={data.freq} z0={data.z0} traces={reflections} />
    {:else}
      <div class="chips">
        {#each data.params as p (p.name)}
          <button class:on={picked.includes(p.name)} onclick={() => toggle(p.name)}>{p.name}</button>
        {/each}
      </div>
      <SeriesPlot
        x={data.freq}
        {logX}
        xUnit="Hz"
        yUnit={view === "db" ? "dB" : "°"}
        yLabel={view === "db" ? "dB" : "phase °"}
        series={shown.map((p) => ({ name: p.name, y: view === "db" ? db(p.re, p.im) : phase(p.re, p.im) }))}
      />
    {/if}
  </div>
{/if}

<style>
  .sp {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .msg {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  .label {
    text-transform: none;
  }
  .views {
    display: flex;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .views button {
    height: 22px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .views button + button {
    border-left: 1px solid var(--hairline);
  }
  .views .on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chips button {
    font-family: var(--font-code);
    font-size: 11px;
    padding: 0 6px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .chips .on {
    color: var(--ink);
    border-color: var(--hairline-strong);
    background: var(--surface-inset);
  }
</style>
