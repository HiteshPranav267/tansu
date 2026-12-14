<script lang="ts">
  // The frame around every cell: a gutter with the type tag and status dot,
  // and a small toolbar that appears on hover.
  import type { Snippet } from "svelte";
  import { ArrowUp, ArrowDown, Trash2, Shapes } from "@lucide/svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { CELL_KINDS } from "../../notebook/kinds";

  let {
    session,
    uid,
    tag,
    active,
    allowTypeChange = true,
    status = "idle",
    children,
  }: {
    session: NotebookSession;
    uid: string;
    tag: string;
    active: boolean;
    allowTypeChange?: boolean;
    /** Run state of a code cell; text cells stay "idle". */
    status?: "idle" | "queued" | "running" | "ok" | "error";
    children: Snippet;
  } = $props();

  let picking = $state(false);
  let el: HTMLElement;
  const selected = $derived(session.selectedUid === uid);

  // Undo, moving and the arrow keys may act on a cell that is off the screen.
  $effect(() => {
    if (session.reveal?.uid === uid) el.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="cell" class:active class:selected bind:this={el}>
  <button class="gutter" tabindex="-1" aria-label="Select cell" title="Select cell" onclick={() => session.select(uid)}>
    <span class="tag">{tag}</span>
    <span class="dot {status}" title={status[0].toUpperCase() + status.slice(1)}></span>
  </button>

  <div class="body">
    {@render children()}
  </div>

  <div class="toolbar">
    <button title="Move up" aria-label="Move cell up" onclick={() => session.move(uid, -1)}>
      <ArrowUp size={13} strokeWidth={1.5} />
    </button>
    <button title="Move down" aria-label="Move cell down" onclick={() => session.move(uid, 1)}>
      <ArrowDown size={13} strokeWidth={1.5} />
    </button>
    {#if allowTypeChange}
      <button title="Change type" aria-label="Change cell type" onclick={() => (picking = !picking)}>
        <Shapes size={13} strokeWidth={1.5} />
      </button>
    {/if}
    <button title="Delete cell" aria-label="Delete cell" onclick={() => session.remove(uid)}>
      <Trash2 size={13} strokeWidth={1.5} />
    </button>

    {#if picking}
      <div class="menu" role="menu">
        {#each CELL_KINDS as k (k.lang)}
          <button
            role="menuitem"
            onclick={() => {
              session.changeType(uid, k.lang);
              picking = false;
            }}
          >
            <span class="k-tag">{k.tag}</span>{k.label}
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .cell {
    position: relative;
    display: grid;
    grid-template-columns: 56px minmax(0, 1fr);
    margin: 0 -56px 0 -56px;
    padding-right: 56px;
  }

  .gutter {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
    padding: 12px 12px 0 0;
    cursor: pointer;
  }
  .tag {
    font-family: var(--font-ui);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: var(--label-tracking);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .cell.selected .tag {
    color: var(--accent);
  }
  .dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--hairline-strong);
  }
  .dot.queued {
    background: var(--text-muted);
  }
  .dot.running {
    background: var(--warning);
    animation: blink 900ms steps(2, jump-none) infinite;
  }
  .dot.ok {
    background: var(--success);
  }
  .dot.error {
    background: var(--error);
  }
  @keyframes blink {
    50% {
      opacity: 0.25;
    }
  }

  .body {
    min-width: 0;
    border-left: 1px solid transparent;
    transition: border-color var(--dur-fast) var(--ease);
  }
  .cell:hover .body {
    border-left-color: var(--hairline);
  }
  .cell.selected .body {
    border-left-color: var(--accent);
  }
  /* Selected but not being edited: the cell keys work on it. */
  .cell.selected:not(.active) .body {
    background: color-mix(in srgb, var(--accent-soft) 45%, transparent);
  }

  .toolbar {
    position: absolute;
    top: 4px;
    right: 60px;
    display: flex;
    gap: 1px;
    padding: 2px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--dur-fast) var(--ease);
    z-index: 3;
  }
  .cell:hover .toolbar,
  .toolbar:focus-within {
    opacity: 1;
    pointer-events: auto;
  }
  .toolbar > button {
    width: 24px;
    height: 22px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border-radius: var(--radius);
  }
  .toolbar > button:hover {
    color: var(--ink);
    background: var(--surface-inset);
  }

  .menu {
    position: absolute;
    top: 28px;
    right: 0;
    width: 190px;
    padding: 4px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 26px;
    padding: 0 8px;
    font-size: 13px;
    text-align: left;
    border-radius: var(--radius);
  }
  .menu button:hover {
    background: var(--accent-soft);
  }
  .k-tag {
    width: 36px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    color: var(--text-muted);
  }
</style>
