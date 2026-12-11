<script lang="ts">
  // A Markdown cell: rendered when idle, CodeMirror when being edited.
  // With split view on, the live preview sits beside the editor.
  import type { NotebookSession } from "../../stores/session.svelte";
  import { app } from "../../stores/app.svelte";
  import CellEditor from "./CellEditor.svelte";
  import { embeds } from "../../render/embeds";

  let {
    session,
    uid,
    source,
    html,
  }: { session: NotebookSession; uid: string; source: string; html: string } = $props();

  const editing = $derived(session.activeUid === uid);

  function onPreviewClick(e: MouseEvent) {
    const el = e.target as HTMLElement;
    if (el.closest(".embed-host, .param-inline")) return; // viewers and controls handle their own clicks
    const box = el.closest<HTMLInputElement>("input.task-box");
    if (box) {
      e.preventDefault();
      session.toggleTask(uid, Number(box.dataset.line));
      return;
    }
    const wiki = el.closest<HTMLElement>("a.wikilink");
    if (wiki) {
      e.preventDefault();
      app.followLink(wiki.dataset.target ?? "", session.path, wiki.dataset.heading ?? null);
      return;
    }
    if (el.closest("a")) {
      e.preventDefault(); // external links never navigate the app window
      return;
    }
    if (!editing) session.activate(uid, "end");
  }
</script>

{#if editing}
  <div class="editing" class:split={app.split}>
    <div class="src">
      <CellEditor {session} {uid} doc={source} lang="markdown" placeholder="Write Markdown, $maths$, > [!def] callouts…" />
    </div>
    {#if app.split}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        class="prose live"
        onclick={onPreviewClick}
        use:embeds={{ html, notebook: session.path, resolve: session.resolveAsset, session }}
      >
        {@html html}
      </div>
    {/if}
  </div>
{:else}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="prose rendered"
    onclick={onPreviewClick}
    use:embeds={{ html, notebook: session.path, resolve: session.resolveAsset, session }}
  >
    {#if source.trim()}
      {@html html}
    {:else}
      <p class="empty">Empty text cell. Click to write.</p>
    {/if}
  </div>
{/if}

<style>
  .rendered {
    padding: 6px 0 6px 18px;
    cursor: text;
    min-height: 32px;
  }
  .editing {
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    margin: 4px 0 4px 8px;
  }
  .editing.split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }
  .editing.split .live {
    border-left: 1px solid var(--hairline);
    padding: 8px 16px;
    font-size: 14px;
    max-height: 70vh;
    overflow: auto;
  }
  .empty {
    color: var(--text-muted);
    font-style: italic;
    margin: 4px 0;
  }
</style>
