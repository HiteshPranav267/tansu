<script lang="ts">
  // Traps written in notebooks and wrong answers given a type during review,
  // grouped by that type. A trap's type is its first #tag.
  import { app } from "../../stores/app.svelte";
  import { review } from "../../stores/review.svelte";
  import CardText from "./CardText.svelte";

  interface Entry {
    key: string;
    path: string;
    title: string;
    section: string | null;
    heading: string;
    text: string;
    /** Times answered wrong; 0 for a trap. */
    wrong: number;
  }

  const UNSORTED = "unsorted";

  const groups = $derived.by(() => {
    const by = new Map<string, Entry[]>();
    const add = (type: string, e: Entry) => by.set(type, [...(by.get(type) ?? []), e]);
    for (const { path, title, trap } of review.data?.traps ?? []) {
      add(trap.tags[0] ?? UNSORTED, {
        key: `trap:${path}:${trap.line}`,
        path,
        title,
        section: trap.section,
        // Tags are the group's name already.
        heading: trap.title.replace(/(^|\s)#[\p{L}][\p{L}\p{N}_-]*/gu, "").trim(),
        text: trap.text,
        wrong: 0,
      });
    }
    for (const c of review.cards) {
      if (!c.mistake) continue;
      add(c.mistake, {
        key: `card:${c.id}`,
        path: c.path,
        title: c.title,
        section: c.section,
        heading: c.question,
        text: c.answer,
        wrong: c.wrong,
      });
    }
    // Biggest group first; unsorted always last.
    return [...by].sort(
      ([a, x], [b, y]) => Number(a === UNSORTED) - Number(b === UNSORTED) || y.length - x.length || a.localeCompare(b),
    );
  });
</script>

{#if groups.length === 0}
  <p class="hint">
    Nothing here yet. Write <code>&gt; [!trap] Title #units</code> in a notebook, or pick a type after a wrong answer in a review.
  </p>
{/if}

{#each groups as [type, entries] (type)}
  <section>
    <h2 class="label">{type} <span>{entries.length}</span></h2>
    {#each entries as e (e.key)}
      <article>
        {#if e.heading}<div class="heading"><CardText text={e.heading} path={e.path} /></div>{/if}
        <CardText text={e.text} path={e.path} />
        <p class="meta">
          <button onclick={() => app.selectNotebook(e.path, e.section)}>{e.title}{e.section ? ` · ${e.section}` : ""}</button>
          <span>{e.wrong ? `card, wrong ${e.wrong === 1 ? "once" : `${e.wrong} times`}` : "trap"}</span>
        </p>
      </article>
    {/each}
  </section>
{/each}

<style>
  section {
    margin-bottom: 28px;
  }
  h2 {
    margin: 0;
    padding-bottom: 6px;
    display: flex;
    justify-content: space-between;
    border-bottom: 1px solid var(--hairline-strong);
  }
  article {
    padding: 12px 0;
    border-bottom: 1px solid var(--hairline);
  }
  article :global(.prose) {
    font-size: 14.5px;
    max-width: 720px;
  }
  .heading {
    font-weight: 600;
    margin-bottom: 4px;
  }
  .meta {
    display: flex;
    justify-content: space-between;
    margin: 8px 0 0;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  .meta button:hover {
    color: var(--accent);
  }
  .hint {
    font-size: 14px;
    color: var(--text-muted);
    max-width: 560px;
  }
</style>
