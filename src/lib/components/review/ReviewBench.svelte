<script lang="ts">
  // The review bench: cards due, this week's tasks, notebooks going cold, and
  // the last 12 weeks. The mistake log is its second tab.
  import { onMount } from "svelte";
  import { api, localToday, type TaskItem } from "../../api";
  import { app } from "../../stores/app.svelte";
  import { review } from "../../stores/review.svelte";
  import Heatmap from "./Heatmap.svelte";
  import MistakeLog from "./MistakeLog.svelte";
  import SevenSeg from "./SevenSeg.svelte";

  // Opening a notebook changes the bench too, without changing the index.
  onMount(() => void (app.indexReady && review.load()));

  const SHOWN = 6;
  const fresh = $derived(review.due.filter((c) => !c.due).length);
  const stale = $derived(review.data?.stale ?? []);

  let tasks = $state<TaskItem[]>([]);
  $effect(() => {
    void app.indexVersion;
    if (!app.indexReady) return;
    api
      .listTasks()
      .then((t) => (tasks = t))
      .catch((e) => (app.error = String(e)));
  });

  const today = $derived.by(() => {
    void review.data;
    return localToday();
  });
  /** Open tasks due up to this Sunday, overdue ones included. */
  const week = $derived.by(() => {
    const d = new Date(`${today}T00:00:00`);
    d.setDate(d.getDate() + ((7 - d.getDay()) % 7));
    const end = localToday(d);
    return tasks.filter((t) => !t.done && t.due && t.due <= end).sort((a, b) => a.due!.localeCompare(b.due!));
  });

  const shortDate = (iso: string) =>
    new Date(`${iso}T00:00:00`).toLocaleDateString("en-GB", { day: "2-digit", month: "short" });
</script>

<div class="wrap">
  <div class="page">
    <header>
      <h1>Review</h1>
      <div class="tabs" role="tablist">
        {#each [["bench", "Bench"], ["mistakes", "Mistake log"]] as const as [id, label] (id)}
          <button role="tab" aria-selected={review.tab === id} class:on={review.tab === id} onclick={() => (review.tab = id)}>
            {label}
          </button>
        {/each}
      </div>
    </header>

    {#if review.error}
      <p class="err" role="alert">{review.error}</p>
    {:else if !review.data}
      <p class="hint">Indexing…</p>
    {:else if review.tab === "mistakes"}
      <MistakeLog />
    {:else}
      <div class="bench">
        <section class="due">
          <h2 class="label">Cards due</h2>
          <SevenSeg value={review.due.length} />
          {#if review.due.length}
            <p class="hint">{fresh ? `${fresh} new, ${review.due.length - fresh} to repeat` : "All seen before"}</p>
            <button class="btn primary" onclick={() => review.start()}>Start review</button>
          {:else if review.cards.length}
            <p class="hint">Nothing due today. {review.cards.length} cards in the vault.</p>
          {:else}
            <p class="hint">No cards yet. Write one in any text cell:</p>
            <code>Q: question :: A: answer</code>
          {/if}
        </section>

        <section>
          <h2 class="label">Last 12 weeks</h2>
          <Heatmap from={review.data.from} activity={review.data.activity} />
        </section>

        <section>
          <h2 class="label">Tasks this week <span>{week.length}</span></h2>
          {#if week.length}
            <ul>
              {#each week.slice(0, SHOWN) as t (`${t.path}:${t.line}`)}
                <li>
                  <button onclick={() => app.selectNotebook(t.path, t.section)} title="Open {t.title}">
                    <span class="what">{t.text}</span>
                    <span class="when" class:late={t.due! < today}>{t.due! < today ? "late " : ""}{shortDate(t.due!)}</span>
                  </button>
                </li>
              {/each}
            </ul>
            {#if week.length > SHOWN}
              <button class="more" onclick={() => app.showRail("tasks")}>All tasks</button>
            {/if}
          {:else}
            <p class="hint">Nothing due this week.</p>
          {/if}
        </section>

        <section>
          <h2 class="label">Not opened in 14 days <span>{stale.length}</span></h2>
          {#if stale.length}
            <ul class="cold">
              {#each stale as n (n.path)}
                <li>
                  <button onclick={() => app.selectNotebook(n.path)} title={n.path}>
                    <span class="what">{n.title}</span>
                    <span class="when">{n.days} days</span>
                  </button>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="hint">Every notebook has been opened lately.</p>
          {/if}
        </section>
      </div>
    {/if}
  </div>
</div>

<style>
  .wrap {
    flex: 1;
    overflow: auto;
    min-height: 0;
  }
  .page {
    max-width: 920px;
    margin: 0 auto;
    padding: 36px 32px 60px;
  }
  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 20px;
  }
  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 500;
  }
  .tabs {
    display: flex;
    gap: 20px;
  }
  .tabs button {
    padding: 4px 0;
    font-family: var(--font-ui);
    font-size: 11px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    border-bottom: 1px solid transparent;
  }
  .tabs button.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  /* Boxes on a drawing sheet: shared hairlines, no gaps. */
  .bench {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(330px, 1fr));
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    background: var(--hairline);
    gap: 1px;
  }
  section {
    padding: 18px 20px 22px;
    background: var(--surface);
    min-width: 0;
  }
  h2 {
    margin: 0 0 14px;
    display: flex;
    justify-content: space-between;
  }
  .due {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .due .hint {
    margin: 14px 0;
  }
  code {
    font-size: 13px;
    user-select: text;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .cold {
    max-height: 220px;
    overflow: auto;
  }
  li {
    border-top: 1px solid var(--hairline);
  }
  li:first-child {
    border-top: 0;
  }
  li button {
    display: flex;
    width: 100%;
    gap: 12px;
    align-items: baseline;
    justify-content: space-between;
    padding: 6px 0;
    text-align: left;
  }
  li button:hover .what,
  .more:hover {
    color: var(--accent);
  }
  .what {
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .when,
  .more {
    flex: none;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  .when.late {
    color: var(--error);
  }
  .more {
    margin-top: 10px;
  }
  .hint {
    margin: 0;
    font-size: 13px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
</style>
