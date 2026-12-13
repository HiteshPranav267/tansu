<script lang="ts">
  // Phasor arithmetic: each line's value in polar and rectangular form, and
  // the named ones on a diagram.
  import { app } from "../../stores/app.svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { palette } from "../../render/colors";
  import { phasorSvg } from "../../render/plots";
  import { arrows, phasorRows } from "../../tools/phasor-view";
  import { evaluate } from "../../tools/phasors";

  let { source, session }: { source: string; session?: NotebookSession } = $props();

  const lines = $derived(evaluate(source, (n) => {
    const v = session?.params.list().find((p) => p.name === n)?.value;
    return typeof v === "boolean" ? undefined : v;
  }));
  const rows = $derived(phasorRows(source, lines));
  const svg = $derived.by(() => {
    void app.theme;
    const a = arrows(lines);
    return a.length ? phasorSvg(a, palette()) : "";
  });
</script>

<div class="phasor">
  <table>
    <tbody>
      {#each rows as r, i (i)}
        <tr>
          <td>{r.name}</td>
          {#if r.error}<td class="err" colspan="2">{r.error}</td>
          {:else}<td>{r.polar}</td><td class="rect">{r.rect}</td>{/if}
        </tr>
      {/each}
    </tbody>
  </table>
  <!-- Built here from numbers; names are escaped. -->
  {#if svg}<div class="svg">{@html svg}</div>{/if}
</div>

<style>
  .phasor {
    display: flex;
    flex-wrap: wrap;
    gap: 16px 32px;
    align-items: flex-start;
  }
  table {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    font-variant-ligatures: none;
    user-select: text;
  }
  td {
    padding: 2px 20px 2px 0;
    color: var(--ink);
  }
  td:first-child,
  .rect {
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  .svg {
    flex: 1 1 300px;
    max-width: 420px;
  }
  .svg :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }
</style>
