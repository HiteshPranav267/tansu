<script lang="ts">
  // Right panel: the open notebook's flashcards and when each is next due.
  import { app } from "../../stores/app.svelte";
  import { review } from "../../stores/review.svelte";
  import CardText from "../review/CardText.svelte";

  let { path }: { path: string } = $props();

  const cards = $derived(review.cards.filter((c) => c.path === path));
  const due = $derived(cards.filter((c) => c.isDue).length);

  function when(iso: string | null, isDue: boolean): string {
    if (!iso) return "new";
    if (isDue) return "due";
    return new Date(`${iso}T00:00:00`).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "2-digit" });
  }
</script>

{#if cards.length}
  <button class="btn" disabled={!due} onclick={() => review.start({ kind: "note", name: path })}>
    {due ? `Review ${due} due` : "Nothing due"}
  </button>
  <ul>
    {#each cards as c (c.id)}
      <li>
        <CardText text={c.question} path={c.path} />
        <p>
          <span class:due={c.isDue}>{when(c.due, c.isDue)}</span>
          {#if c.section}<button onclick={() => app.scrollToHeading(c.section!)}>{c.section}</button>{/if}
        </p>
      </li>
    {/each}
  </ul>
{:else}
  <p class="hint">No flashcards here. Write one in a text cell, and it shows up after saving:</p>
  <code>Q: question :: A: answer</code>
{/if}

<style>
  .btn {
    width: 100%;
    justify-content: center;
  }
  .btn:disabled {
    cursor: default;
    color: var(--text-muted);
    border-color: var(--hairline);
  }
  ul {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
  }
  li {
    padding: 8px 2px;
    border-bottom: 1px solid var(--hairline);
  }
  li :global(.prose) {
    font-size: 13px;
    line-height: 1.5;
  }
  li p {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    margin: 4px 0 0;
    font-family: var(--font-ui);
    font-size: 10.5px;
    color: var(--text-muted);
  }
  li p button {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li p button:hover {
    color: var(--accent);
  }
  .due {
    color: var(--warning);
  }
  .hint {
    font-size: 13px;
    color: var(--text-muted);
  }
  code {
    font-size: 12px;
    user-select: text;
  }
</style>
