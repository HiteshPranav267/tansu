<script lang="ts">
  // Sidebar search: full text across the vault, optionally narrowed to a tag.
  import { takeFocus } from "../../focus";
  import { api, type SearchHit } from "../../api";
  import { app } from "../../stores/app.svelte";

  let query = $state("");
  let tag = $state<string | null>(null);
  let hits = $state<SearchHit[]>([]);
  let tags = $state<[string, number][]>([]);
  let searching = $state(false);

  // Reload tags whenever the index changes.
  $effect(() => {
    void app.indexVersion;
    api.listTags().then((t) => (tags = t)).catch(() => (tags = []));
  });

  $effect(() => {
    const text = query.trim();
    const t0 = tag;
    void app.indexVersion;
    if (!text && !t0) {
      hits = [];
      return;
    }
    searching = true;
    const t = setTimeout(async () => {
      try {
        hits = await api.search(text, t0, 50);
      } catch (e) {
        app.error = String(e);
      } finally {
        searching = false;
      }
    }, 150);
    return () => clearTimeout(t);
  });
</script>

<div class="panel">
  <input class="q" bind:value={query} placeholder="Search the vault" spellcheck="false" use:takeFocus aria-label="Search" />

  {#if tags.length}
    <div class="tags">
      {#each tags as [name, count] (name)}
        <button class="tag" class:on={tag === name} onclick={() => (tag = tag === name ? null : name)}>
          #{name}<span>{count}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if !app.indexReady}
    <p class="hint">Building the search index…</p>
  {:else if query.trim() || tag}
    <p class="label count">{searching ? "Searching" : `${hits.length} result${hits.length === 1 ? "" : "s"}`}</p>
    <ul>
      {#each hits as h (h.path)}
        <li>
          <button class:sel={app.selectedPath === h.path} onclick={() => app.selectNotebook(h.path)}>
            <span class="t">{h.title}</span>
            <span class="p label">{h.path.replace(/\.tansu$|\.md$/i, "")}</span>
            {#if h.snippet}<span class="s">{@html h.snippet}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="hint">Words, code, headings and asset names are all searched. The last word matches as a prefix and forgives typos.</p>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .q {
    height: 30px;
    padding: 0 8px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: 13px;
  }
  .q:focus {
    outline: none;
    border-color: var(--accent);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .tag {
    font-family: var(--font-ui);
    font-size: 11px;
    padding: 2px 6px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .tag span {
    margin-left: 5px;
    opacity: 0.7;
  }
  .tag:hover {
    color: var(--ink);
  }
  .tag.on {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .count {
    margin: 0 2px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li button {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 7px 8px;
    text-align: left;
    border-radius: var(--radius);
    color: var(--ink);
  }
  li button:hover {
    background: var(--surface-inset);
  }
  li button.sel {
    background: var(--accent-soft);
  }
  .t {
    font-size: 13px;
    font-weight: 500;
  }
  .p {
    font-size: 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .s {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .s :global(b) {
    color: var(--ink);
    background: var(--accent-soft);
    font-weight: 600;
  }
  .hint {
    color: var(--text-muted);
    font-size: 13px;
    margin: 4px 2px;
  }
</style>
