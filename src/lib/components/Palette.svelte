<script lang="ts">
  // Ctrl+K: one box for notebooks, headings, full text and commands.
  // Typing ">" first shows only commands, "#" only headings.
  import { takeFocus } from "../focus";
  import { FileText, Hash, TextSearch, CornerDownLeft, ChevronRight } from "@lucide/svelte";
  import { api, type SearchHit } from "../api";
  import { app } from "../stores/app.svelte";
  import { commands } from "../commands";
  import { fuzzyFilter } from "../fuzzy";

  type Item =
    | { kind: "note"; key: string; title: string; sub: string; path: string }
    | { kind: "heading"; key: string; title: string; sub: string; path: string; heading: string }
    | { kind: "text"; key: string; title: string; sub: string; path: string; snippet: string }
    | { kind: "cmd"; key: string; title: string; sub: string; run: () => void | Promise<void> };

  let query = $state("");
  let active = $state(0);
  let hits = $state<SearchHit[]>([]);
  let listEl = $state<HTMLElement | null>(null);

  const mode = $derived(query.startsWith(">") ? "cmd" : query.startsWith("#") ? "heading" : "all");
  const q = $derived(mode === "all" ? query.trim() : query.slice(1).trim());

  // Full-text search runs in Rust; wait a beat after typing stops.
  $effect(() => {
    const text = q;
    if (mode !== "all" || text.length < 2) {
      hits = [];
      return;
    }
    const t = setTimeout(async () => {
      try {
        hits = await api.search(text, null, 12);
      } catch {
        hits = [];
      }
    }, 120);
    return () => clearTimeout(t);
  });

  const items = $derived.by((): Item[] => {
    const out: Item[] = [];
    if (mode === "all") {
      for (const n of fuzzyFilter(q, app.notes, (n) => `${n.title} ${n.path.replace(/\.tansu$|\.md$/i, "")}`, q ? 8 : 10)) {
        out.push({ kind: "note", key: `n:${n.path}`, title: n.title, sub: n.path.replace(/\.tansu$|\.md$/i, ""), path: n.path });
      }
    }
    if (mode === "heading" || (mode === "all" && q.length >= 2)) {
      const all = app.notes.flatMap((n) => n.headings.map((h) => ({ n, h })));
      for (const { n, h } of fuzzyFilter(q, all, (x) => x.h.text, mode === "heading" ? 40 : 5)) {
        out.push({ kind: "heading", key: `h:${n.path}#${h.slug}`, title: h.text, sub: n.title, path: n.path, heading: h.text });
      }
    }
    if (mode === "all") {
      const shown = new Set(out.map((i) => ("path" in i ? i.path : "")));
      for (const h of hits.filter((h) => !shown.has(h.path)).slice(0, 8)) {
        out.push({ kind: "text", key: `t:${h.path}`, title: h.title, sub: h.path, path: h.path, snippet: h.snippet });
      }
    }
    if (mode === "cmd" || (mode === "all" && q)) {
      const avail = commands.filter((c) => !c.when || c.when());
      for (const c of fuzzyFilter(q, avail, (c) => c.label, mode === "cmd" ? 50 : 4)) {
        out.push({ kind: "cmd", key: `c:${c.id}`, title: c.label, sub: c.keys ?? "", run: c.run });
      }
    }
    return out;
  });

  $effect(() => {
    void items.length;
    active = 0;
  });

  function close() {
    app.paletteOpen = false;
  }

  async function choose(item: Item | undefined) {
    if (!item) return;
    close();
    try {
      if (item.kind === "cmd") await item.run();
      else await app.selectNotebook(item.path, item.kind === "heading" ? item.heading : null);
    } catch (e) {
      app.error = String(e);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") close();
    else if (e.key === "ArrowDown") active = Math.min(active + 1, items.length - 1);
    else if (e.key === "ArrowUp") active = Math.max(active - 1, 0);
    else if (e.key === "Enter") choose(items[active]);
    else return;
    e.preventDefault();
    e.stopPropagation();
    queueMicrotask(() => listEl?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  const group: Record<Item["kind"], string> = { note: "Notebooks", heading: "Headings", text: "Full text", cmd: "Commands" };
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={close}></div>
<div class="palette" role="dialog" aria-label="Command palette">
  <div class="field">
    <ChevronRight size={14} strokeWidth={1.5} />
    <input
      bind:value={query}
      onkeydown={onKey}
      use:takeFocus
      spellcheck="false"
      placeholder="Search notebooks and text   >  commands   #  headings"
      aria-label="Search or run command"
    />
    {#if !app.indexReady}<span class="label idx">Indexing…</span>{/if}
  </div>

  <div class="list" bind:this={listEl} role="listbox">
    {#each items as item, i (item.key)}
      {#if i === 0 || items[i - 1].kind !== item.kind}
        <div class="group label">{group[item.kind]}</div>
      {/if}
      <button
        class="item"
        class:on={i === active}
        role="option"
        aria-selected={i === active}
        onmousemove={() => (active = i)}
        onclick={() => choose(item)}
      >
        <span class="ic">
          {#if item.kind === "note"}<FileText size={14} strokeWidth={1.5} />
          {:else if item.kind === "heading"}<Hash size={14} strokeWidth={1.5} />
          {:else if item.kind === "text"}<TextSearch size={14} strokeWidth={1.5} />
          {:else}<CornerDownLeft size={14} strokeWidth={1.5} />{/if}
        </span>
        <span class="main">
          <span class="title">{item.title}</span>
          {#if item.kind === "text"}
            <!-- Rust escapes the text and only adds <b> around matches. -->
            <span class="snip">{@html item.snippet}</span>
          {/if}
        </span>
        <span class="sub" class:keys={item.kind === "cmd"}>{item.sub}</span>
      </button>
    {:else}
      <p class="empty">{q ? "Nothing matches." : "Type to search."}</p>
    {/each}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    z-index: 30;
  }
  .palette {
    position: fixed;
    top: 12vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(640px, 92vw);
    max-height: 66vh;
    z-index: 31;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    animation: drop var(--dur) var(--ease);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translate(-50%, -4px);
    }
  }
  .field {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border-bottom: 1px solid var(--hairline);
    color: var(--accent);
  }
  input {
    flex: 1;
    height: 42px;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 15px;
    outline: none;
  }
  input::placeholder {
    color: var(--text-muted);
    font-size: 13px;
  }
  .idx {
    color: var(--warning);
  }
  .list {
    overflow: auto;
    padding: 4px 0 8px;
  }
  .group {
    padding: 10px 14px 4px;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 14px;
    text-align: left;
    color: var(--ink);
    border-left: 2px solid transparent;
  }
  .item.on {
    background: var(--surface-inset);
    border-left-color: var(--accent);
  }
  .ic {
    display: grid;
    color: var(--text-muted);
    flex: none;
  }
  .item.on .ic {
    color: var(--accent);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title,
  .snip,
  .sub {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .title {
    font-size: 14px;
  }
  .snip {
    font-size: 12px;
    color: var(--text-muted);
  }
  .snip :global(b) {
    color: var(--ink);
    font-weight: 600;
    background: var(--accent-soft);
  }
  .sub {
    flex: none;
    max-width: 40%;
    font-size: 12px;
    color: var(--text-muted);
  }
  .sub.keys {
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
  }
  .empty {
    margin: 14px;
    color: var(--text-muted);
    font-size: 13px;
  }
</style>
