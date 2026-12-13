<script lang="ts">
  // Register map: one bit-field diagram per register with its table, and the
  // header, package and documentation made from it.
  import { app } from "../../stores/app.svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { ACCESS, cHeader, hex, markdown, parseRegMap, resetOf, svPackage } from "../../digital/regmap";
  import { palette } from "../../render/colors";
  import { registerSvg } from "../../render/plots";
  import GeneratedFiles from "./GeneratedFiles.svelte";

  let { source, session }: { source: string; session?: NotebookSession } = $props();

  const map = $derived(parseRegMap(source));
  const colours = $derived.by(() => {
    void app.theme;
    return palette();
  });
  const files = $derived.by(() => {
    if (map.problems.length || !map.registers.length) return [];
    const n = map.name.toLowerCase();
    return [
      { name: `${n}_regs.h`, text: cHeader(map) },
      { name: `${n}_regs_pkg.sv`, text: svPackage(map) },
      { name: `${n}_regs.md`, text: markdown(map) },
    ];
  });
</script>

<div class="map">
  {#each map.problems as p (p)}<p class="err">{p}</p>{/each}
  {#if map.registers.length}
    <p class="head"><b>{map.name}</b> base {hex(map.base, 8)}, {map.width}-bit registers</p>
  {/if}
  {#each map.registers as r, i (i)}
    <section>
      <header>
        <span class="off">{hex(r.offset)}</span><b>{r.name}</b>
        <span title={ACCESS[r.access]}>{r.access}</span><span>reset {hex(resetOf(r), map.width / 4)}</span>
        <span class="text">{r.text}</span>
      </header>
      <!-- Drawn here; names are escaped. -->
      <div class="svg">{@html registerSvg(r, map.width, colours)}</div>
      {#if r.fields.length}
        <table>
          <tbody>
            {#each r.fields as f (f.name)}
              <tr>
                <td>{f.hi === f.lo ? f.hi : `${f.hi}:${f.lo}`}</td><td class="name">{f.name}</td>
                <td title={ACCESS[f.access]}>{f.access}</td><td>{hex(f.reset, 1)}</td><td class="text">{f.text}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/each}
  {#if files.length}<GeneratedFiles {files} notebook={session?.format === "tansu" ? session.path : null} />{/if}
</div>

<style>
  .map {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .head {
    color: var(--text-muted);
  }
  p {
    margin: 0;
    font-size: 13px;
  }
  .err {
    color: var(--error);
  }
  b {
    font-weight: 500;
    color: var(--ink);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin-bottom: 6px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--text-muted);
  }
  .off {
    color: var(--accent);
  }
  .text {
    font-family: var(--font-body);
    font-size: 13px;
  }
  .svg :global(svg) {
    display: block;
    width: 100%;
    max-width: 760px;
    height: auto;
  }
  table {
    margin-top: 4px;
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--text-muted);
    user-select: text;
  }
  td {
    padding: 2px 18px 2px 0;
  }
  .name {
    color: var(--ink);
  }
</style>
