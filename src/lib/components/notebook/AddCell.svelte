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
      {#each CELL_KINDS as k (k.lang)}
        <button
          role="menuitem"
          onclick={() => {
            open = false;
            session.insert(index, k.lang);
          }}
        >
          <span class="k-tag">{k.tag}</span>{k.label}
        </button>
      {/each}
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
    display: grid;
    grid-template-columns: repeat(3, 150px);
    gap: 2px;
    padding: 4px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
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
