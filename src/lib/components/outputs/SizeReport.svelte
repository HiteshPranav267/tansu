<script lang="ts">
  // Flash / RAM use read from a firmware build log.
  import type { SizeRow } from "../../parsers/telemetry";

  let { rows }: { rows: SizeRow[] } = $props();
</script>

<table>
  <tbody>
    {#each rows as r (r.name)}
      <tr>
        <td>{r.name}</td>
        <td class="n">{r.used.toLocaleString("en")} B</td>
        {#if r.of}
          {@const pct = (100 * r.used) / r.of}
          <td class="n">of {r.of.toLocaleString("en")} B</td>
          <td class="meter"><i class:high={pct > 90} style:width="{Math.min(pct, 100)}%"></i></td>
          <td class="n" class:warn={pct > 90}>{pct.toFixed(1)} %</td>
        {/if}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    border-collapse: collapse;
    align-self: flex-start;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  td {
    padding: 2px 14px 2px 0;
  }
  .n {
    text-align: right;
    color: var(--text-muted);
  }
  .warn {
    color: var(--warning);
  }
  .meter {
    width: 160px;
    padding: 0;
    background: linear-gradient(var(--hairline), var(--hairline)) center / 100% 4px no-repeat;
  }
  .meter i {
    display: block;
    height: 4px;
    background: var(--ink);
  }
  .meter i.high {
    background: var(--warning);
  }
</style>
