<script lang="ts">
  // Sidebar of the review view: decks by workspace and tag, with cards due.
  import { inDeck, review, type Deck } from "../../stores/review.svelte";

  interface Row {
    deck: Deck;
    name: string;
    due: number;
    total: number;
  }

  function row(deck: Deck, name: string): Row {
    const cards = review.cards.filter((c) => inDeck(c, deck));
    return { deck, name, due: cards.filter((c) => c.isDue).length, total: cards.length };
  }

  const groups = $derived.by(() => {
    const names = (of: string[]) => [...new Set(of)].sort((a, b) => a.localeCompare(b));
    return [
      { title: "Decks", rows: [row({ kind: "all" }, "All cards")] },
      {
        title: "Workspaces",
        rows: names(review.cards.map((c) => c.workspace)).map((n) => row({ kind: "workspace", name: n }, n)),
      },
      {
        title: "Tags",
        rows: names(review.cards.flatMap((c) => c.tags)).map((n) => row({ kind: "tag", name: n }, `#${n}`)),
      },
    ].filter((g) => g.rows.length);
  });
</script>

{#if review.error}
  <p class="hint">{review.error}</p>
{:else if !review.data}
  <p class="hint">Indexing…</p>
{:else if review.cards.length === 0}
  <p class="hint">Cards are collected from every notebook. Write <code>Q: … :: A: …</code> in a text cell to make one.</p>
{:else}
  {#each groups as g (g.title)}
    <section>
      <h3 class="label">{g.title} <span>due / all</span></h3>
      {#each g.rows as r (r.name)}
        <button
          class="deck"
          disabled={r.due === 0}
          title={r.due ? `Review ${r.due} due` : "Nothing due"}
          onclick={() => review.start(r.deck)}
        >
          <span class="name">{r.name}</span>
          <span class="count"><b class:some={r.due > 0}>{r.due}</b> / {r.total}</span>
        </button>
      {/each}
    </section>
  {/each}
{/if}

<style>
  section {
    margin-bottom: 14px;
  }
  h3 {
    margin: 4px 4px 4px;
    display: flex;
    justify-content: space-between;
  }
  h3 span {
    font-size: 9.5px;
    font-weight: 400;
    text-transform: none;
    letter-spacing: 0;
  }
  .deck {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    padding: 5px 4px;
    border-top: 1px solid var(--hairline);
    text-align: left;
    font-size: 13px;
  }
  .deck:disabled {
    cursor: default;
    color: var(--text-muted);
  }
  .deck:not(:disabled):hover .name {
    color: var(--accent);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    flex: none;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  b {
    font-weight: 500;
  }
  b.some {
    color: var(--warning);
  }
  .hint {
    margin: 6px 4px;
    font-size: 13px;
    color: var(--text-muted);
  }
</style>
