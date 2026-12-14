<script lang="ts">
  // The thin "+" line between cells. Click to pick a cell type.
  import { Plus } from "@lucide/svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import KindPicker from "./KindPicker.svelte";

  let {
    session,
    index,
    textOnly = false,
    always = false,
  }: { session: NotebookSession; index: number; textOnly?: boolean; always?: boolean } = $props();

  let open = $state(false);

  function pick(lang: string) {
    open = false;
    session.insert(index, lang);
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
    <div class="pop"><KindPicker {pick} close={() => (open = false)} /></div>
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
  .pop {
    position: absolute;
    top: 18px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 4;
  }
</style>
