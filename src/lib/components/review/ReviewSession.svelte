<script lang="ts">
  // A review sitting, full screen. Space flips the card, 1–4 grade it, Esc ends.
  import { X } from "@lucide/svelte";
  import { app } from "../../stores/app.svelte";
  import { intervalLabel, review, type Grade } from "../../stores/review.svelte";
  import Petals from "../Petals.svelte";
  import sprig from "../../assets/sprig.svg";
  import CardText from "./CardText.svelte";

  const GRADES: { n: Grade; label: string }[] = [
    { n: 1, label: "Again" },
    { n: 2, label: "Hard" },
    { n: 3, label: "Good" },
    { n: 4, label: "Easy" },
  ];

  const s = $derived(review.session);
  const card = $derived(s?.queue[0] ?? null);

  let root = $state<HTMLElement | null>(null);
  // Take the focus, so keys don't reach the notebook behind.
  $effect(() => root?.focus());

  function onKey(e: KeyboardEvent) {
    if (!s) return;
    if (e.key === "Tab") return; // the buttons stay reachable
    // Nothing else gets through: no shortcuts, no typing behind the card.
    e.stopPropagation();
    if (e.ctrlKey || e.altKey || e.metaKey) {
      if (e.key.toLowerCase() !== "c") e.preventDefault(); // copying is fine
      return;
    }
    if (e.key === "Escape") return review.close();
    // A focused button handles Enter and Space itself.
    const onButton = (e.target as HTMLElement).closest("button") !== null;
    if (e.key === " " || e.key === "Enter") {
      if (onButton) return;
      e.preventDefault();
      if (card) review.flip();
      else review.close();
    } else if (/^[1-4]$/.test(e.key) && !e.repeat) {
      review.grade(Number(e.key) as Grade);
    }
  }

  async function openNotebook() {
    if (!card) return;
    const { path, section } = card;
    review.close();
    await app.selectNotebook(path, section);
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if s}
  <div class="session" bind:this={root} tabindex="-1" role="dialog" aria-modal="true" aria-label="Flashcard review">
    <header>
      <span class="label">{s.done} of {s.total} done</span>
      <div class="bar"><i style="width: {s.total ? (s.done / s.total) * 100 : 100}%"></i></div>
      <button class="close" onclick={() => review.close()} title="End review (Esc)" aria-label="End review">
        <X size={18} strokeWidth={1.5} />
      </button>
    </header>

    {#if card}
      <div class="stage">
        <!-- A new element per showing, so the next answer never flashes by mid-turn. -->
        {#key `${card.id}:${s.done}:${card.wrong}`}
          <div class="card" class:flipped={s.flipped}>
            <div class="face" aria-hidden={s.flipped}>
              <span class="side">Q</span>
              <div class="content"><CardText text={card.question} path={card.path} /></div>
            </div>
            <div class="face back" aria-hidden={!s.flipped} inert={!s.flipped}>
              <span class="side">A</span>
              <div class="content">
                <div class="asked"><CardText text={card.question} path={card.path} /></div>
                <CardText text={card.answer} path={card.path} />
              </div>
            </div>
          </div>
        {/key}
        <button class="source" onclick={openNotebook} title="End the review and open this notebook">
          {card.title}{card.section ? ` · ${card.section}` : ""}
        </button>
      </div>

      <div class="controls">
        {#if s.error}
          <p class="err" role="alert">{s.error} <button class="btn" onclick={() => review.skip()}>Skip card</button></p>
        {/if}
        {#if s.flipped}
          <div class="keys">
            {#each GRADES as g, i (g.n)}
              <button class="key g{g.n}" disabled={s.busy} onclick={() => review.grade(g.n)}>
                <kbd>{g.n}</kbd>
                <span class="name">{g.label}</span>
                <span class="next">{intervalLabel(card.intervals[i])}</span>
              </button>
            {/each}
          </div>
        {:else}
          <button class="btn show" onclick={() => review.flip()}>Show answer <kbd>Space</kbd></button>
        {/if}
        {#if s.wrong && !s.flipped}
          <div class="why">
            <span>What went wrong on the last one?</span>
            {#each review.mistakeTypes as t (t)}
              <button onclick={() => review.tagMistake(t)}>{t}</button>
            {/each}
          </div>
        {/if}
      </div>
    {:else}
      <div class="finished">
        <Petals />
        <img src={sprig} alt="" />
        <p class="jp" lang="ja">今日はここまで。</p>
        <p class="en">{s.total ? "All cards reviewed. That's it for today." : "No cards are due here."}</p>
        <button class="btn" onclick={() => review.close()}>Close</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .session {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 48px;
    padding: 0 16px 0 20px;
    flex: none;
  }
  .bar {
    flex: 1;
    height: 1px;
    background: var(--hairline-strong);
  }
  .bar i {
    display: block;
    height: 2px;
    margin-top: -0.5px;
    background: var(--accent);
    transition: width var(--dur) var(--ease);
  }
  .close {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    color: var(--text-muted);
  }
  .close:hover {
    color: var(--accent);
  }

  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 8px 24px;
    perspective: 1800px;
  }
  .card {
    position: relative;
    width: min(760px, 100%);
    height: min(440px, 100%);
    transform-style: preserve-3d;
    transition: transform 200ms var(--ease);
  }
  .card.flipped {
    transform: rotateY(180deg);
  }
  .face {
    position: absolute;
    inset: 0;
    display: flex;
    overflow: auto;
    padding: 44px 52px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    backface-visibility: hidden;
  }
  .back {
    transform: rotateY(180deg);
  }
  .side {
    position: absolute;
    top: 14px;
    left: 18px;
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 500;
    color: var(--accent);
  }
  /* `margin: auto` centres short cards and still lets long ones scroll. */
  .content {
    margin: auto;
    width: 100%;
  }
  .content :global(.prose) {
    font-size: 20px;
    line-height: 1.6;
    max-width: none;
  }
  .content .asked {
    margin-bottom: 18px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--hairline);
  }
  .content .asked :global(.prose) {
    font-size: 14px;
    color: var(--text-muted);
  }
  .source {
    flex: none;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  .source:hover {
    color: var(--accent);
  }

  .controls {
    flex: none;
    min-height: 150px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 12px 24px 28px;
  }
  .show {
    height: 40px;
    padding: 0 20px;
  }
  kbd {
    font-family: var(--font-ui);
    font-size: 10px;
    color: var(--text-muted);
  }
  .keys {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 120px));
    gap: 10px;
  }
  /* Like keys on an instrument: a thick lower edge that closes when pressed. */
  .key {
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 8px 4px 9px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-bottom: 3px solid var(--tone);
    border-radius: var(--radius);
    transition: transform var(--dur-fast) var(--ease);
  }
  .key:hover {
    background: var(--surface-inset);
  }
  .key:active {
    transform: translateY(2px);
    border-bottom-width: 1px;
    margin-bottom: 2px;
  }
  .key:disabled {
    cursor: default;
  }
  .g1 {
    --tone: var(--error);
  }
  .g2 {
    --tone: var(--warning);
  }
  .g3 {
    --tone: var(--success);
  }
  .g4 {
    --tone: var(--subject-2);
  }
  .name {
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 500;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
  }
  .next {
    font-size: 12px;
    color: var(--text-muted);
  }
  .why {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .why span {
    margin-right: 4px;
  }
  .why button {
    padding: 2px 9px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    color: var(--ink);
  }
  .why button:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .err {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--error);
  }

  .finished {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding-bottom: 60px;
  }
  .finished img {
    width: 150px;
    margin-bottom: 20px;
  }
  .jp {
    margin: 0;
    font-family: var(--font-jp);
    font-weight: 500;
    font-size: 30px;
    letter-spacing: 0.12em;
  }
  .en {
    margin: 8px 0 24px;
    color: var(--text-muted);
  }
</style>
