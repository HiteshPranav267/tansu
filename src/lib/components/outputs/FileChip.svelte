<script lang="ts">
  // A data file a run produced (VCD, CSV, SPICE raw…). Its viewer arrives
  // with the engineering cells; until then it shows as a labelled chip.
  import { FileBox } from "@lucide/svelte";

  let { kind, path }: { kind: string; path: string } = $props();
  const name = $derived(path.split("/").pop() ?? path);
</script>

<div class="chip">
  <FileBox size={14} strokeWidth={1.5} />
  <span class="label">{kind}</span>
  <span class="name">{name}</span>
</div>

<style>
  .chip {
    display: inline-flex;
    align-self: flex-start;
    align-items: center;
    gap: 8px;
    padding: 4px 10px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .name {
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--ink);
  }
</style>
