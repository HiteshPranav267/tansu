<script lang="ts">
  // The list of cell types with a filter box, used by the "+" lines and the toolbar.
  import { takeFocus } from "../../focus";
  import { CELL_KINDS } from "../../notebook/kinds";

  let { pick, close }: { pick: (lang: string) => void; close: () => void } = $props();

  let query = $state("");
  const groups = [...new Set(CELL_KINDS.map((k) => k.group))];
  const shown = $derived(
    CELL_KINDS.filter((k) => `${k.label} ${k.lang} ${k.group}`.toLowerCase().includes(query.trim().toLowerCase())),
  );

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && shown.length) pick(shown[0].lang);
    else if (e.key === "Escape") close();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div class="picker" role="menu">
  <input bind:value={query} onkeydown={onKey} use:takeFocus placeholder="Filter" aria-label="Filter cell types" spellcheck="false" />
  <div class="kinds">
    {#each groups as g (g)}
      {@const kinds = shown.filter((k) => k.group === g)}
      {#if kinds.length && g}<span class="label g">{g}</span>{/if}
      {#each kinds as k (k.lang)}
        <button role="menuitem" onclick={() => pick(k.lang)}><span class="k-tag">{k.tag}</span>{k.label}</button>
      {/each}
    {/each}
    {#if !shown.length}<span class="none">Nothing matches.</span>{/if}
  </div>
</div>

<style>
  .picker {
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
  }
  .picker input {
    width: 100%;
    height: 26px;
    padding: 0 8px;
    font-size: 13px;
    color: var(--ink);
    background: var(--paper);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .picker input:focus {
    outline: none;
    border-color: var(--accent);
  }
  .kinds {
    display: grid;
    grid-template-columns: repeat(3, 178px);
    gap: 1px 2px;
    max-height: 380px;
    margin-top: 6px;
    overflow-y: auto;
  }
  .g {
    grid-column: 1 / -1;
    padding: 8px 8px 2px;
  }
  .none {
    padding: 6px 8px;
    font-size: 13px;
    color: var(--text-muted);
  }
  .picker button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 8px;
    font-size: 13px;
    text-align: left;
    border-radius: var(--radius);
  }
  .picker button:hover {
    background: var(--accent-soft);
  }
  .k-tag {
    width: 34px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    color: var(--text-muted);
  }
</style>
