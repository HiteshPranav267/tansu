<script lang="ts">
  // A `calc` cell: each line evaluated by the Rust unit calculator, results
  // printed beside the lines like a calculator tape. Parameters and the
  // vault's constants/formulas are available by name.
  import { api, type CalcLine } from "../../api";
  import type { NotebookSession } from "../../stores/session.svelte";

  let { source, session }: { source: string; session?: NotebookSession } = $props();

  let results = $state<CalcLine[]>([]);
  let failed = $state<string | null>(null);

  $effect(() => {
    const src = source;
    const params = session ? session.params.list() : [];
    // Small debounce: typing doesn't send a request per keystroke.
    const t = setTimeout(() => {
      api
        .calcEval(src, params)
        .then((r) => ((results = r), (failed = null)))
        .catch((e) => (failed = String(e)));
    }, 80);
    return () => clearTimeout(t);
  });

  const lines = $derived(source.split("\n"));
  const byLine = $derived(new Map(results.map((r) => [r.line, r])));
</script>

{#if failed}<p class="err">{failed}</p>{/if}
<div class="tape" role="table" aria-label="Calculation">
  {#each lines as text, i (i)}
    {@const r = byLine.get(i)}
    {#if text.trim()}
      <div class="row" role="row" class:comment={!r}>
        <span class="src" role="cell">{text}</span>
        {#if r?.error}
          <span class="res err" role="cell">{r.error}</span>
        {:else if r}
          <span class="res" role="cell"><span class="eq">=</span>{r.value}</span>
        {:else}
          <span role="cell"></span>
        {/if}
      </div>
    {/if}
  {/each}
</div>

<style>
  .tape {
    display: grid;
    grid-template-columns: minmax(0, max-content) 1fr;
    column-gap: 28px;
    row-gap: 3px;
    font-family: var(--font-code);
    font-size: 13px;
    font-variant-ligatures: none;
  }
  .row {
    display: contents;
  }
  .src {
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink);
  }
  .comment .src {
    color: var(--text-muted);
  }
  .res {
    font-variant-numeric: tabular-nums;
    color: var(--ink);
    user-select: text;
  }
  .eq {
    color: var(--text-muted);
    margin-right: 8px;
  }
  .res.err,
  .err {
    color: var(--error);
    font-size: 12px;
  }
  p.err {
    margin: 0 0 6px;
  }
</style>
