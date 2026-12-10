<script lang="ts">
  // Engineering title block, bottom-right of the sheet. Fades while typing.
  // The REV cell opens the list of autosave snapshots.
  import { History } from "@lucide/svelte";
  import { api } from "../../api";
  import type { SnapshotInfo } from "../../notebook/types";
  import type { NotebookSession } from "../../stores/session.svelte";

  // "corner": pinned bottom-right of the window (only when there's room beside the page).
  // "inline": at the end of the notebook, right-aligned (narrower windows).
  let {
    session,
    sheet,
    mode,
  }: { session: NotebookSession; sheet: string; mode: "corner" | "inline" } = $props();

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(t);
  });
  const typing = $derived(now - session.typingAt < 1500);

  const workspace = $derived(session.front.workspace ?? session.path.split("/")[0]);
  const date = $derived(fmtDate(session.meta?.modified));

  function fmtDate(iso?: string | null): string {
    const d = iso ? new Date(iso) : new Date();
    return d.toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" }).toUpperCase();
  }

  let open = $state(false);
  let snaps = $state<SnapshotInfo[]>([]);
  let confirming = $state<string | null>(null);

  async function toggle() {
    open = !open;
    confirming = null;
    if (open) snaps = await api.listSnapshots(session.path).catch(() => []);
  }

  function fmtTime(iso: string): string {
    return new Date(iso).toLocaleString("en-GB", {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    });
  }
</script>

<div class="wrap {mode}" class:typing={typing && mode === "corner"}>
  {#if open}
    <div class="snaps">
      <header class="label">Snapshots</header>
      {#if snaps.length === 0}
        <p class="none">No snapshots yet. One is kept before a save, at most every 5 minutes.</p>
      {/if}
      {#each snaps as s (s.id)}
        <div class="snap">
          <span>{fmtTime(s.at)}</span>
          <span class="size">{(s.bytes / 1024).toFixed(1)} KB</span>
          {#if confirming === s.id}
            <button
              class="restore yes"
              onclick={async () => {
                open = false;
                await session.restore(s.id);
              }}>Confirm</button
            >
          {:else}
            <button class="restore" onclick={() => (confirming = s.id)}>Restore</button>
          {/if}
        </div>
      {/each}
      {#if confirming}
        <p class="none">The current text is kept as a snapshot first.</p>
      {/if}
    </div>
  {/if}

  <table class="tb">
    <tbody>
      <tr><th>Title</th><td colspan="3" class="title">{session.title}</td></tr>
      <tr>
        <th>Sheet</th><td>{sheet}</td>
        <th>Rev</th>
        <td>
          <button class="rev" onclick={toggle} title="Snapshots">
            {session.meta?.revision ?? "—"}
            <History size={11} strokeWidth={1.5} />
          </button>
        </td>
      </tr>
      <tr><th>Dept</th><td>{workspace}</td><th>Date</th><td>{date}</td></tr>
    </tbody>
  </table>
</div>

<style>
  .wrap {
    position: relative;
    z-index: 5;
    transition: opacity var(--dur) var(--ease);
  }
  .wrap.corner {
    position: absolute;
    right: 24px;
    bottom: 20px;
    display: none;
  }
  .wrap.inline {
    width: max-content;
    margin: 56px 0 0 auto;
  }
  /* Enough room beside the 780px page: pin it to the corner instead. */
  @container main (min-width: 1460px) {
    .wrap.corner {
      display: block;
    }
    .wrap.inline {
      display: none;
    }
  }
  .wrap.typing {
    opacity: 0.15;
  }
  .wrap.typing:hover {
    opacity: 1;
  }
  .tb {
    border-collapse: collapse;
    background: var(--surface);
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    border: 1px solid var(--ink);
  }
  th,
  td {
    border: 1px solid var(--ink);
    padding: 4px 8px;
    text-align: left;
    white-space: nowrap;
  }
  th {
    color: var(--text-muted);
    font-weight: 500;
  }
  .title {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink);
  }
  .rev {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font: inherit;
    letter-spacing: inherit;
    color: var(--accent);
  }
  .snaps {
    position: absolute;
    right: 0;
    bottom: calc(100% + 6px);
    width: 300px;
    max-height: 320px;
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    padding: 8px;
  }
  .snaps header {
    margin-bottom: 6px;
  }
  .snap {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 28px;
    font-size: 12px;
  }
  .size {
    color: var(--text-muted);
    font-size: 11px;
  }
  .restore {
    margin-left: auto;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .restore:hover,
  .restore.yes {
    color: var(--accent);
  }
  .none {
    color: var(--text-muted);
    font-size: 12px;
    margin: 4px 0;
  }
</style>
