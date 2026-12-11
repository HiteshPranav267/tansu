<script lang="ts">
  // A `param` cell: one control per declared line, plus "Reset to defaults".
  import type { NotebookSession } from "../../stores/session.svelte";
  import { parseDecl } from "../../params";
  import ParamControl from "./ParamControl.svelte";

  let { source, session }: { source: string; session?: NotebookSession } = $props();

  const lines = $derived(
    source
      .split("\n")
      .map((l) => parseDecl(l))
      .filter((p) => p !== null),
  );
</script>

{#if session}
  <div class="params">
    {#each lines as p, i (i)}
      {#if "decl" in p}
        <ParamControl params={session.params} name={p.decl.name} />
      {:else}
        <p class="err">{p.error}</p>
      {/if}
    {:else}
      <p class="muted">No parameters yet. Write one per line, e.g. <code>R = slider(1k, 100k, 10k, log)</code></p>
    {/each}
    {#if session.params.changed}
      <button class="reset" onclick={() => session.params.reset()}>Reset to defaults</button>
    {/if}
  </div>
{/if}

<style>
  .params {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .err,
  .muted {
    margin: 0;
    font-size: 12px;
  }
  .err {
    color: var(--error);
  }
  .muted {
    color: var(--text-muted);
  }
  .reset {
    margin-top: 2px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    border-bottom: 1px solid var(--hairline-strong);
  }
  .reset:hover {
    color: var(--accent);
  }
</style>
