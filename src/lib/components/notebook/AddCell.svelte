<script lang="ts">
  // The thin "+" line between cells. Click to pick a cell type.
  import { Plus } from "@lucide/svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { CELL_KINDS } from "../../notebook/kinds";

  let {
    session,
    index,
    textOnly = false,
    always = false,
  }: { session: NotebookSession; index: number; textOnly?: boolean; always?: boolean } = $props();

  let open = $state(false);
  let query = $state("");
  const groups = [...new Set(CELL_KINDS.map((k) => k.group))];
  const shown = $derived(
    CELL_KINDS.filter((k) => `${k.label} ${k.lang} ${k.group}`.toLowerCase().includes(query.trim().toLowerCase())),
  );

  function pick(lang: string) {
    open = false;
    query = "";
    session.insert(index, lang);
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && shown.length) pick(shown[0].lang);
    else if (e.key === "Escape") open = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div class="add" class:always class:open>
  <span class="line"></span>
  <button
    class="plus"
    title="Insert cell"
    aria-label="Insert cell"
    onclick={() => (textOnly ? session.insert(index, "") : (open = !open))}
  >
    <Plus size={12} strokeWidth={1.5} />
  </button>
  <span class="line"></span>

  {#if open}
    <div class="picker" role="menu">
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={query} onkeydown={onKey} autofocus placeholder="Filter" aria-label="Filter cell types" spellcheck="false" />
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
  {/if}
</div>

<style>
  .add {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 14px;
    margin-left: 8px;
    opacity: 0;
    transition: opacity var(--dur-fast) var(--ease);
  }
  .add:hover,
  .add.open,
  .add.always,
  .add:focus-within {
    opacity: 1;
  }
  .line {
    flex: 1;
    border-top: 1px dashed var(--hairline-strong);
  }
  .plus {
    width: 20px;
    height: 14px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .plus:hover {
    color: var(--accent);
    border-color: var(--accent);
  }
  .picker {
    position: absolute;
    top: 18px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 4;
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
