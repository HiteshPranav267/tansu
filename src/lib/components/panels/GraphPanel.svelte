<script lang="ts">
  // Beside the graph: which workspaces it shows, and links that go nowhere.
  import type { LinkGraph } from "../../graph/layout";
  import { app } from "../../stores/app.svelte";
  import { vault } from "../../stores/vault.svelte";

  let { graph }: { graph: LinkGraph | null } = $props();

  const spaces = $derived([...new Set(graph?.notes.map((p) => p.split("/")[0]) ?? [])]);
  const name = (p: string) => (p.split("/").pop() ?? p).replace(/\.tansu$|\.md$/i, "");

  function toggle(ws: string) {
    const next = new Set(vault.hidden);
    if (!next.delete(ws)) next.add(ws);
    vault.hidden = next;
  }
</script>

{#if graph}
  <p class="sum">{graph.notes.length} notebooks, {graph.links.length} links</p>

  <span class="label">Workspaces</span>
  {#each spaces as ws (ws)}
    <label><input type="checkbox" checked={!vault.hidden.has(ws)} onchange={() => toggle(ws)} /> {ws}</label>
  {/each}
  <label class="apart"><input type="checkbox" bind:checked={vault.linkedOnly} /> Only notebooks with links</label>

  {#if graph.missing.length}
    <span class="label">Open ends</span>
    <p class="hint">Links to notebooks that don't exist.</p>
    {#each graph.missing as [target, from] (target)}
      <div class="open">
        <span>[[{target}]]</span>
        {#each from as p (p)}<button onclick={() => app.selectNotebook(p)}>{name(p)}</button>{/each}
      </div>
    {/each}
  {/if}
{/if}

<style>
  .sum,
  .hint {
    margin: 2px 4px 14px;
    font-size: 13px;
    color: var(--text-muted);
  }
  .hint {
    margin-top: 6px;
    margin-bottom: 8px;
    font-size: 12px;
  }
  .label {
    display: block;
    margin: 0 4px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 4px;
    font-size: 13px;
  }
  .apart {
    margin: 14px 4px 20px;
  }
  .open {
    margin: 0 4px 8px;
    padding-left: 8px;
    border-left: 1px solid var(--warning);
    font-size: 13px;
  }
  .open button {
    display: block;
    font-size: 12px;
    color: var(--text-muted);
    text-align: left;
  }
  .open button:hover {
    color: var(--accent);
  }
</style>
