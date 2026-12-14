<script lang="ts">
  // Right panel (Ctrl+J): Outline, Backlinks, Flashcards and Properties of the open notebook.
  import { X } from "@lucide/svelte";
  import { api, type Backlink } from "../../api";
  import { app, type RightTab } from "../../stores/app.svelte";
  import { headings } from "../../render/markdown";
  import FlashcardsTab from "./FlashcardsTab.svelte";
  import { countWords } from "../../text";

  const tabs: { id: RightTab; label: string }[] = [
    { id: "outline", label: "Outline" },
    { id: "backlinks", label: "Backlinks" },
    { id: "cards", label: "Cards" },
    { id: "properties", label: "Info" },
  ];

  const s = $derived(app.session);

  // Headings straight from the cells being edited, so the outline is always live.
  const outline = $derived.by(() =>
    s ? s.cells.flatMap((e) => (e.cell.kind === "text" ? headings(e.cell.source) : [])) : [],
  );
  const minLevel = $derived(Math.min(...outline.map((h) => h.level), 6));

  let links = $state<Backlink[]>([]);
  $effect(() => {
    const path = s?.path;
    void app.indexVersion;
    if (!path) {
      links = [];
      return;
    }
    api.backlinks(path).then((b) => (links = b)).catch(() => (links = []));
  });

  const words = $derived(
    s ? s.cells.reduce((n, e) => n + (e.cell.kind === "text" ? countWords(e.cell.source) : 0), 0) : 0,
  );
  const props = $derived.by((): [string, string][] => {
    if (!s) return [];
    const rows: [string, string][] = [
      ["Title", s.title],
      ["Path", s.path],
      ["Format", s.format === "tansu" ? "Tansu notebook" : "Markdown"],
      ["Workspace", s.front.workspace ?? s.path.split("/")[0]],
    ];
    if (s.front.due) rows.push(["Due", s.front.due]);
    if (s.meta?.revision) rows.push(["Revision", `REV ${String(s.meta.revision).padStart(2, "0")}`]);
    if (s.meta?.created) rows.push(["Created", s.meta.created.slice(0, 10)]);
    if (s.meta?.modified) rows.push(["Modified", s.meta.modified.replace("T", " ").slice(0, 16)]);
    rows.push(["Cells", String(s.cells.length)], ["Words", String(words)]);
    return rows;
  });
</script>

<aside class="right">
  <div class="tabs" role="tablist">
    {#each tabs as t (t.id)}
      <button role="tab" aria-selected={app.rightTab === t.id} class:on={app.rightTab === t.id} onclick={() => (app.rightTab = t.id)}>
        {t.label}
      </button>
    {/each}
    {#if app.narrow}
      <button class="close" aria-label="Close" onclick={() => (app.rightOpen = false)}><X size={18} strokeWidth={1.5} /></button>
    {/if}
  </div>

  <div class="scroll">
    {#if !s}
      <p class="hint">Open a notebook to see its outline and links.</p>
    {:else if app.rightTab === "outline"}
      {#if outline.length}
        <ol class="outline">
          {#each outline as h, i (i)}
            <li style="padding-left: {(h.level - minLevel) * 12}px">
              <button onclick={() => app.scrollToHeading(h.text)} class:top={h.level === minLevel}>{h.text}</button>
            </li>
          {/each}
        </ol>
      {:else}
        <p class="hint">No headings yet. Lines starting with # appear here.</p>
      {/if}
    {:else if app.rightTab === "backlinks"}
      {#if links.length}
        <ul class="links">
          {#each links as b (b.path)}
            <li>
              <button onclick={() => app.selectNotebook(b.path)}>
                <span class="t">{b.title}</span>
                <span class="c">{b.context}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="hint">No other notebook links here yet. Write [[{s.title}]] somewhere to link it.</p>
      {/if}
    {:else if app.rightTab === "cards"}
      <FlashcardsTab path={s.path} />
    {:else}
      <dl class="props">
        {#each props as [k, v] (k)}
          <dt class="label">{k}</dt>
          <dd>{v}</dd>
        {/each}
        {#if s.front.tags.length}
          <dt class="label">Tags</dt>
          <dd class="tags">{#each s.front.tags as t (t)}<span>#{t}</span>{/each}</dd>
        {/if}
      </dl>
    {/if}
  </div>
</aside>

<style>
  .right {
    width: 300px;
    flex: none;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--hairline);
    background: var(--paper);
    min-height: 0;
  }
  .tabs {
    height: var(--topbar-h);
    display: flex;
    border-bottom: 1px solid var(--hairline);
    flex: none;
  }
  .tabs button {
    flex: 1;
    font-family: var(--font-ui);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .tabs .close {
    flex: none;
    width: 46px;
    display: grid;
    place-items: center;
  }
  .tabs button:hover {
    color: var(--ink);
  }
  .tabs button.on {
    color: var(--accent);
    box-shadow: inset 0 -1px 0 var(--accent);
  }
  .scroll {
    flex: 1;
    overflow: auto;
    padding: 10px 12px 16px;
  }
  .hint {
    color: var(--text-muted);
    font-size: 13px;
  }
  ol,
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .outline button {
    width: 100%;
    text-align: left;
    padding: 3px 6px;
    font-size: 13px;
    color: var(--text-muted);
    border-radius: var(--radius);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .outline button.top {
    color: var(--ink);
  }
  .outline button:hover {
    background: var(--surface-inset);
    color: var(--accent);
  }
  .links button {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 7px 8px;
    text-align: left;
    border-radius: var(--radius);
    border-left: 1px solid var(--hairline-strong);
    margin-bottom: 6px;
  }
  .links button:hover {
    background: var(--surface-inset);
    border-left-color: var(--accent);
  }
  .links .t {
    font-size: 13px;
    font-weight: 500;
    color: var(--ink);
  }
  .links .c {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .props {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 7px 12px;
    margin: 0;
    align-items: baseline;
  }
  dd {
    margin: 0;
    font-size: 13px;
    color: var(--ink);
    word-break: break-word;
    user-select: text;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .tags span {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--accent);
  }
</style>
