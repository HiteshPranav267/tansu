<script lang="ts">
  // A code / special cell: language tag, Run button, and the editor on an inset panel.
  import { Play } from "@lucide/svelte";
  import type { NotebookSession } from "../../stores/session.svelte";
  import CellEditor from "./CellEditor.svelte";

  let {
    session,
    uid,
    lang,
    id,
    attrs,
    source,
  }: {
    session: NotebookSession;
    uid: string;
    lang: string;
    id: string;
    attrs: [string, string][];
    source: string;
  } = $props();
</script>

<div class="code" class:active={session.activeUid === uid}>
  <header>
    <span class="lang">{lang}</span>
    <span class="id">#{id}</span>
    {#each attrs as [k, v] (k)}<span class="attr">{k}{v ? `=${v}` : ""}</span>{/each}
    <button class="run" disabled title="Running cells arrives in phase 3">
      <Play size={12} strokeWidth={1.5} /> Run
    </button>
  </header>
  <CellEditor {session} {uid} doc={source} {lang} placeholder="Code" />
</div>

<style>
  .code {
    margin: 6px 0 6px 8px;
    background: var(--surface-inset);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .code.active {
    border-color: var(--hairline-strong);
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 28px;
    padding: 0 6px 0 12px;
    border-bottom: 1px solid var(--hairline);
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .lang {
    color: var(--ink);
    font-weight: 500;
  }
  .id,
  .attr {
    text-transform: none;
  }
  .run {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .run:disabled {
    opacity: 0.6;
    cursor: default;
  }
</style>
