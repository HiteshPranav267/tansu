<script lang="ts">
  // A CSV file next to the notebook, shown as a table with a quick plot.
  import { api } from "../../api";
  import { parseCsv, type Table } from "../../parsers/csv";
  import TableView from "./TableView.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let table = $state<Table | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readAssetText(n, s)
      .then((t) => ((table = parseCsv(t)), (error = null)))
      .catch((e) => (error = String(e)));
  });
</script>

{#if error}<p class="err">{error}</p>
{:else if table}<TableView {table} caption={src.split("/").pop()} />
{:else}<p class="muted">Reading {src}…</p>{/if}

<style>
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
</style>
