<script lang="ts">
  // Bottom readout, like the display strip on an instrument.
  import { app } from "../stores/app.svelte";
  import { vaultNotebookCount } from "../tree";
  import { countWords } from "../text";

  const notebooks = $derived(app.tree ? vaultNotebookCount(app.tree) : 0);
  const words = $derived(app.notebook ? countWords(app.notebook.source) : null);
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
  </div>
  <div class="group">
    <span class="cell">Words {words ?? "—"}</span>
    <span class="cell">Cells —</span>
    <span class="cell">Kernel —</span>
    <span class="cell due">Cards due —</span>
    <span class="cell">Ln — Col —</span>
  </div>
</footer>

<style>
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
  .dev {
    color: var(--warning);
  }
  .due {
    color: var(--warning);
  }
</style>
