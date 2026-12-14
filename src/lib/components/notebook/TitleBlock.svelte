<script lang="ts">
  // Engineering title block, bottom-right of the sheet. Fades while typing.
  // The REV cell opens the notebook's earlier versions.
  import { History } from "@lucide/svelte";
  import { app } from "../../stores/app.svelte";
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

</script>

<div class="wrap {mode}" class:typing={typing && mode === "corner"}>
  <table class="tb">
    <tbody>
      <tr><th>Title</th><td colspan="3" class="title">{session.title}</td></tr>
      <tr>
        <th>Sheet</th><td>{sheet}</td>
        <th>Rev</th>
        <td>
          <button class="rev" onclick={() => (app.historyOpen = true)} title="Earlier versions">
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
</style>
