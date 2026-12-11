<script lang="ts">
  // A small right-click menu. Whoever opens it sets `app.menu`.
  import { app } from "../stores/app.svelte";

  let el = $state<HTMLElement | null>(null);
  const m = $derived(app.menu);

  // Keep the menu on screen near the window edges.
  const pos = $derived.by(() => {
    if (!m) return { x: 0, y: 0 };
    const w = 200;
    const h = m.items.length * 28 + 10;
    return { x: Math.min(m.x, window.innerWidth - w - 8), y: Math.min(m.y, window.innerHeight - h - 8) };
  });

  $effect(() => {
    if (m) el?.querySelector("button")?.focus();
  });

  async function pick(run: () => void | Promise<void>) {
    app.menu = null;
    try {
      await run();
    } catch (e) {
      app.error = String(e);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (!m) return;
    const btns = [...(el?.querySelectorAll("button") ?? [])];
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") app.menu = null;
    else if (e.key === "ArrowDown") btns[(i + 1) % btns.length]?.focus();
    else if (e.key === "ArrowUp") btns[(i - 1 + btns.length) % btns.length]?.focus();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKey} onblur={() => (app.menu = null)} />

{#if m}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="catch" onclick={() => (app.menu = null)} oncontextmenu={(e) => { e.preventDefault(); app.menu = null; }}></div>
  <div class="menu" role="menu" bind:this={el} style="left: {pos.x}px; top: {pos.y}px">
    {#each m.items as item (item.label)}
      <button role="menuitem" onclick={() => pick(item.run)}>{item.label}</button>
    {/each}
  </div>
{/if}

<style>
  .catch {
    position: fixed;
    inset: 0;
    z-index: 50;
  }
  .menu {
    position: fixed;
    z-index: 51;
    min-width: 180px;
    padding: 4px 0;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
  }
  button {
    display: block;
    width: 100%;
    height: 28px;
    padding: 0 12px;
    text-align: left;
    font-size: 13px;
    color: var(--ink);
  }
  button:hover,
  button:focus-visible {
    background: var(--surface-inset);
    color: var(--accent);
    outline: none;
  }
</style>
