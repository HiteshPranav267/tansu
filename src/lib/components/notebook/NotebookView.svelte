<script lang="ts">
  // The notebook sheet: header tag, cells with "+" inserters, title block.
  import { Columns2, Paperclip, PlayCircle, Square, RotateCcw } from "@lucide/svelte";
  import { isPhone } from "../../bridge";
  import { addPastedFiles } from "../../stores/attach";
  import { app } from "../../stores/app.svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { renderAll } from "../../render/markdown";
  import { findNotebook } from "../../tree";
  import { tagFor } from "../../notebook/kinds";
  import TextCell from "./TextCell.svelte";
  import CodeCell from "./CodeCell.svelte";
  import AddCell from "./AddCell.svelte";
  import TitleBlock from "./TitleBlock.svelte";
  import CellFrame from "./CellFrame.svelte";
  import { cellKeys } from "./keys";

  let { session }: { session: NotebookSession } = $props();

  const isMd = $derived(session.format === "markdown");
  const tags = $derived(session.front.tags.length ? session.front.tags : (session.meta?.tags ?? []));
  const workspaceName = $derived(session.path.split("/")[0]);
  const sheet = $derived.by(() => {
    const ws = app.tree?.workspaces.find((w) => w.name === workspaceName);
    return String(findNotebook(ws, session.path)?.sheet ?? 1).padStart(2, "0");
  });

  // Render every text cell in order so equation / figure numbers run across cells.
  const html = $derived.by(() => {
    const texts = session.cells.filter((c) => c.cell.kind === "text");
    const out = renderAll(
      texts.map((c) => c.cell.source),
      session.resolveAsset,
      session.path,
    );
    return new Map(texts.map((c, i) => [c.uid, out[i]]));
  });

  // The hidden file input; the "Add file" button clicks it.
  let picker: HTMLInputElement;

  async function addPicked() {
    const files = Array.from(picker.files ?? []);
    picker.value = ""; // so the same file can be picked again
    await addPastedFiles(session, files);
  }

  const runs = $derived(session.runs);
  const hasCode = $derived(session.cells.some((c) => c.cell.kind === "code"));
  const busy = $derived(!!runs.running || runs.queue.length > 0);
  const kernels = $derived(Object.values(runs.kernels));

  function cellStatus(id: string): "idle" | "queued" | "running" | "ok" | "error" {
    if (runs.running === id) return "running";
    if (runs.queue.includes(id)) return "queued";
    const r = runs.results[id];
    if (!r || r.status === "missing") return "idle";
    return r.status === "ok" ? "ok" : "error";
  }

  /** `PY [3]`: the type tag plus the kernel's execution counter. */
  function codeTag(lang: string, id: string): string {
    const n = runs.results[id]?.executionCount;
    if (runs.running === id) return `${tagFor(lang)} [*]`;
    return n ? `${tagFor(lang)} [${n}]` : tagFor(lang);
  }

  function onCanvasClick(e: MouseEvent) {
    // Clicking empty paper leaves edit mode.
    if (e.target === e.currentTarget || (e.target as HTMLElement).classList.contains("page")) {
      session.select(null);
    }
  }
</script>

<svelte:window
  onkeydown={(e) => cellKeys.down(session, e)}
  oncopy={(e) => cellKeys.copy(session, e)}
  oncut={(e) => cellKeys.copy(session, e, true)}
  onpaste={(e) => cellKeys.paste(session, e)}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="canvas grid-canvas" onclick={onCanvasClick}>
  <article class="page">
    <div class="head">
      <p class="label tag">Sheet {sheet} / {workspaceName}{#if isMd}&nbsp;· Markdown file{/if}</p>
      {#if hasCode && !isMd && !isPhone}
        <span class="runbar">
          {#each kernels as k (k.engine)}
            <span class="label kernel {k.state}" title={k.label}>{k.engine} · {k.state}</span>
            <button class="split" title="Restart {k.engine} kernel" onclick={() => runs.restart(k.engine)}>
              <RotateCcw size={13} strokeWidth={1.5} />
            </button>
          {/each}
          {#if busy}
            <button class="split" title="Stop running cells" onclick={() => runs.interrupt()}>
              <Square size={12} strokeWidth={1.5} /> Stop
            </button>
          {:else}
            <button class="split" title="Run every code cell in order" onclick={() => runs.runAll()}>
              <PlayCircle size={14} strokeWidth={1.5} /> Run all
            </button>
          {/if}
        </span>
      {/if}
      <button class="attach" title="Add images or PDFs to this notebook" onclick={() => picker.click()}>
        <Paperclip size={13} strokeWidth={1.5} /> Add file
      </button>
      <input bind:this={picker} type="file" accept="image/*,application/pdf,.csv,.txt" multiple hidden onchange={addPicked} />
      <button
        class="split"
        class:on={app.split}
        title="Split source and preview (Ctrl+E)"
        aria-pressed={app.split}
        onclick={() => (app.split = !app.split)}
      >
        <Columns2 size={14} strokeWidth={1.5} /> Split
      </button>
    </div>
    {#if tags.length}
      <p class="label tags">
        {#each tags as t (t)}
          <span>#{t}</span>
        {/each}
      </p>
    {/if}

    {#if session.conflict}
      <div class="conflict" role="alert">
        <span class="label">Changed on disk</span>
        <span>Another program changed this notebook since you opened it.</span>
        <button class="btn" onclick={() => session.reloadFromDisk()}>Load disk version</button>
        <button class="btn primary" onclick={() => session.keepMine()}>Keep mine</button>
      </div>
    {/if}

    {#if session.cells.length === 0}
      <AddCell {session} index={0} textOnly={isMd} always />
    {/if}

    {#each session.cells as entry, i (entry.uid)}
      {#if session.isGlue(i)}
        <!-- blank lines between code fences: nothing to show -->
      {:else}
      {#if !isMd}<AddCell {session} index={i} />{/if}
      {@const c = entry.cell}
      <CellFrame
        {session}
        uid={entry.uid}
        tag={c.kind === "text" ? "TXT" : codeTag(c.lang, c.id)}
        status={c.kind === "code" ? cellStatus(c.id) : "idle"}
        active={session.activeUid === entry.uid}
        allowTypeChange={!isMd}
      >
        {#if c.kind === "text"}
          <TextCell {session} uid={entry.uid} source={c.source} html={html.get(entry.uid) ?? ""} />
        {:else}
          <CodeCell {session} uid={entry.uid} lang={c.lang} id={c.id} attrs={c.attrs} source={c.source} />
        {/if}
      </CellFrame>
      {/if}
    {/each}
    {#if session.cells.length > 0 && !isMd}
      <AddCell {session} index={session.cells.length} />
    {/if}
    <TitleBlock {session} {sheet} mode="inline" />
  </article>

  {#if session.lastDeleted}
    <div class="toast" role="status">
      <span>Cell deleted.</span>
      <button class="label" onclick={() => session.undoRemove()}>Undo</button>
      <button class="label" onclick={() => (session.lastDeleted = null)}>Dismiss</button>
    </div>
  {/if}
</div>
<TitleBlock {session} {sheet} mode="corner" />

<style>
  .canvas {
    flex: 1;
    overflow: auto;
    min-height: 0;
    padding: 40px 64px 160px; /* room for the 56px cell gutters on both sides */
  }
  .page {
    max-width: 780px;
    margin: 0 auto;
  }
  .runbar {
    margin-left: auto;
    margin-right: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .kernel.busy,
  .kernel.starting {
    color: var(--warning);
  }
  .kernel.idle {
    color: var(--success);
  }
  .kernel.dead {
    color: var(--error);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  .tag {
    margin: 0;
    color: var(--accent);
  }
  .tags {
    display: flex;
    gap: 12px;
    margin: 0 0 12px;
  }
  .split,
  .attach {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .attach {
    margin-left: auto;
    margin-right: 6px;
  }
  .runbar ~ .attach {
    margin-left: 0;
  }
  /* A finger needs more than 24px. */
  :global(html.phone) .attach {
    height: 34px;
  }
  .split.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  .conflict {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 10px 12px;
    margin: 8px 0 16px;
    background: var(--surface);
    border: 1px solid var(--warning);
    border-radius: var(--radius);
    font-size: 13px;
  }
  .conflict .label {
    color: var(--warning);
  }
  .toast {
    position: sticky;
    bottom: 16px;
    margin: 24px auto 0;
    width: max-content;
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 8px 14px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    font-size: 13px;
  }
  .toast button:hover {
    color: var(--accent);
  }
</style>
