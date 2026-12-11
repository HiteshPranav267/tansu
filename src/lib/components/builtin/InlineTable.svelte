<script lang="ts">
  // ```table cell: CSV written in the cell itself.
  import { parseCsv } from "../../parsers/csv";
  import TableView from "../viewers/TableView.svelte";

  let { source }: { source: string } = $props();
  const table = $derived(parseCsv(source));
</script>

{#if table.header.length}<TableView {table} />{/if}
