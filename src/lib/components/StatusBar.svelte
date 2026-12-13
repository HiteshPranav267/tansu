<script lang="ts">
  // Bottom readout, like the display strip on an instrument.
  import { app } from "../stores/app.svelte";
  import { review } from "../stores/review.svelte";
  import { vaultNotebookCount } from "../tree";
  import { countWords } from "../text";

  const s = $derived(app.session);
  const notebooks = $derived(app.tree ? vaultNotebookCount(app.tree) : 0);
  const words = $derived(
    s ? s.cells.reduce((n, c) => n + (c.cell.kind === "text" ? countWords(c.cell.source) : 0), 0) : null,
  );
  // `PY ● IDLE`: the busiest kernel of the open notebook.
  const kernel = $derived.by(() => {
    const ks = s ? Object.values(s.runs.kernels) : [];
    const k = ks.find((x) => x.state === "busy" || x.state === "starting") ?? ks[0];
    return k ? { name: k.engine.slice(0, 2).toUpperCase(), state: k.state } : null;
  });
  const saveLabel = $derived(
    s ? { saved: "Saved", edited: "Edited", saving: "Saving…", error: "Not saved" }[s.saveState] : null,
  );
</script>

<footer class="statusbar">
  <div class="group">
    {#if app.info?.isDev}<span class="cell dev" title="Development build">Dev</span>{/if}
    {#if app.tree}
      <span class="cell">{app.tree.name}</span>
      <span class="cell">{notebooks} notebooks</span>
    {:else}
      <span class="cell">No vault</span>
    {/if}
    {#if saveLabel}
      <span class="cell" class:warn={s?.saveState === "error"}>{saveLabel}</span>
    {/if}
  </div>
  <div class="group">
    <span class="cell">Words {words ?? "—"}</span>
    <span class="cell">Cells {s ? s.cells.filter((_, i) => !s.isGlue(i)).length : "—"}</span>
    {#if kernel}
      <span class="cell kernel {kernel.state}">{kernel.name} <i class="led"></i> {kernel.state}</span>
    {:else}
      <span class="cell">Kernel —</span>
    {/if}
    <button
      class="cell"
      class:due={review.due.length > 0}
      disabled={!review.data}
      title="Show the review bench"
      onclick={() => app.showBench()}
    >
      Cards due {review.data ? review.due.length : "—"}
    </button>
    <span class="cell">Ln {s?.cursor?.line ?? "—"} Col {s?.cursor?.col ?? "—"}</span>
  </div>
</footer>

<style>
  .led {
    display: inline-block;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
    margin: 0 4px;
    vertical-align: 1px;
  }
  .kernel.idle {
    color: var(--success);
  }
  .kernel.busy,
  .kernel.starting {
    color: var(--warning);
  }
  .kernel.dead {
    color: var(--error);
  }
  .statusbar {
    height: var(--statusbar-h);
    display: flex;
    justify-content: space-between;
    border-top: 1px solid var(--hairline);
    background: var(--paper);
    font-family: var(--font-ui);
    font-size: 10.5px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    flex: none;
  }
  .group {
    display: flex;
  }
  button.cell {
    letter-spacing: inherit;
    text-transform: inherit;
  }
  button.cell:not(:disabled):hover {
    color: var(--accent);
  }
  .cell {
    display: flex;
    align-items: center;
    padding: 0 12px;
    white-space: nowrap;
  }
  .group:first-child .cell {
    border-right: 1px solid var(--hairline);
  }
  .group:last-child .cell {
    border-left: 1px solid var(--hairline);
  }
  .dev,
  .due {
    color: var(--warning);
  }
  .warn {
    color: var(--error);
  }
</style>
