<script lang="ts">
  // A SPICE `.raw` file: transient / DC sweeps as lines, AC analysis as a
  // Bode plot (magnitude in dB + phase), operating points as a small table.
  import { api, type RawPlot, type RawVar } from "../../api";
  import { formatSI } from "../../si";
  import SeriesPlot from "./SeriesPlot.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let plots = $state<RawPlot[] | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<Record<string, boolean>>({});

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readSpiceRaw(n, s)
      .then((p) => ((plots = p), (error = null)))
      .catch((e) => (error = String(e)));
  });

  const UNIT: Record<string, string> = { time: "s", frequency: "Hz", voltage: "V", current: "A" };
  const unitOf = (v: RawVar) => UNIT[v.kind] ?? "";

  /** Signals on show: picked ones, or the first four voltages by default. */
  function visible(p: RawPlot, pi: number): RawVar[] {
    const ys = p.vars.slice(1);
    const chosen = ys.filter((v) => picked[`${pi}:${v.name}`]);
    if (chosen.length) return chosen;
    const volts = ys.filter((v) => v.kind === "voltage");
    return (volts.length ? volts : ys).slice(0, 4);
  }

  function toggle(pi: number, name: string, p: RawPlot) {
    const key = `${pi}:${name}`;
    const shownNow = visible(p, pi).some((v) => v.name === name);
    // First click on a default view starts an explicit selection.
    if (!Object.keys(picked).some((k) => k.startsWith(`${pi}:`) && picked[k])) {
      for (const v of visible(p, pi)) picked[`${pi}:${v.name}`] = true;
    }
    picked[key] = !shownNow;
  }

  const mag = (v: RawVar) => v.re.map((r, i) => 20 * Math.log10(Math.hypot(r, v.im?.[i] ?? 0) || 1e-300));
  function phase(v: RawVar): number[] {
    const out: number[] = [];
    let prev = 0;
    let offset = 0;
    v.re.forEach((r, i) => {
      let deg = (Math.atan2(v.im?.[i] ?? 0, r) * 180) / Math.PI;
      // Unwrap: no 360° jumps between neighbouring points.
      if (i > 0) {
        while (deg + offset - prev > 180) offset -= 360;
        while (deg + offset - prev < -180) offset += 360;
      }
      prev = deg + offset;
      out.push(prev);
    });
    return out;
  }
</script>

{#if error}<p class="msg err">{error}</p>
{:else if !plots}<p class="msg">Reading {src}…</p>
{:else}
  {#each plots as p, pi (pi)}
    <section class="spice">
      <header><span class="label">{p.name || "Plot"}</span><span>{p.points} points</span><span class="file">{src.split("/").pop()}</span></header>
      {#if p.points <= 1}
        <table>
          <tbody>
            {#each p.vars as v (v.name)}
              <tr><td>{v.name}</td><td>{formatSI(v.re[0], unitOf(v) || null)}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else}
        {@const xv = p.vars[0]}
        {@const shown = visible(p, pi)}
        <div class="chips">
          {#each p.vars.slice(1) as v (v.name)}
            <button class:on={shown.includes(v)} onclick={() => toggle(pi, v.name, p)}>{v.name}</button>
          {/each}
        </div>
        {#if p.complex}
          <SeriesPlot x={xv.re} logX series={shown.map((v) => ({ name: v.name, y: mag(v) }))} xUnit="Hz" yUnit="dB" yLabel="|H| dB" />
          <SeriesPlot x={xv.re} logX height={170} series={shown.map((v) => ({ name: v.name, y: phase(v) }))} xUnit="Hz" yUnit="°" yLabel="phase °" />
        {:else}
          <SeriesPlot
            x={xv.re}
            logX={xv.kind === "frequency"}
            series={shown.map((v) => ({ name: v.name, y: v.re }))}
            xUnit={unitOf(xv)}
            yUnit={shown.every((v) => unitOf(v) === unitOf(shown[0])) ? unitOf(shown[0] ?? xv) : ""}
          />
        {/if}
      {/if}
    </section>
  {/each}
{/if}

<style>
  .msg {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  .spice + .spice {
    margin-top: 14px;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: baseline;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    margin-bottom: 6px;
  }
  header .label {
    color: var(--ink);
  }
  .file {
    margin-left: auto;
    text-transform: none;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: 6px;
  }
  .chips button {
    font-family: var(--font-code);
    font-size: 11px;
    padding: 0 6px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .chips button.on {
    color: var(--ink);
    border-color: var(--hairline-strong);
    background: var(--surface-inset);
  }
  table {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
  }
  td {
    padding: 2px 16px 2px 0;
    border-bottom: 1px solid var(--hairline);
  }
</style>
