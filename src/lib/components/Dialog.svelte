<script lang="ts">
  // One small modal for "name this" and "pick a folder" questions.
  // The store holds what to ask (`app.dialog`); this only draws it.
  import { app } from "../stores/app.svelte";

  const d = $derived(app.dialog);
  let value = $state("");
  let busy = $state(false);
  let err = $state<string | null>(null);
  let input = $state<HTMLInputElement | null>(null);

  // Reset the form each time a new dialog opens.
  $effect(() => {
    if (!d) return;
    value = d.kind === "prompt" ? d.value : (d.options[0] ?? "");
    err = null;
    busy = false;
    queueMicrotask(() => input?.select());
  });

  async function submit(e?: Event) {
    e?.preventDefault();
    if (!d || busy || !value.trim()) return;
    busy = true;
    try {
      await d.run(value.trim());
      app.dialog = null;
    } catch (x) {
      err = String(x);
      busy = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      app.dialog = null;
    }
  }
</script>

{#if d}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => (app.dialog = null)}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={d.title} tabindex="-1" onkeydown={onKey}>
  <form onsubmit={submit}>
    <header class="label">{d.title}</header>
    {#if d.kind === "prompt"}
      <label>
        <span class="label">{d.label}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:this={input} bind:value autofocus spellcheck="false" />
      </label>
    {:else}
      <div class="options" role="listbox">
        {#each d.options as o (o)}
          <button
            type="button"
            role="option"
            aria-selected={value === o}
            class:sel={value === o}
            onclick={() => (value = o)}
            ondblclick={() => submit()}>{o}</button
          >
        {/each}
      </div>
    {/if}
    {#if err}<p class="err">{err}</p>{/if}
    <footer>
      <button type="button" class="btn" onclick={() => (app.dialog = null)}>Cancel</button>
      <button type="submit" class="btn primary" disabled={busy || !value.trim()}>{d.ok}</button>
    </footer>
  </form>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    z-index: 40;
  }
  .dialog {
    position: fixed;
    top: 18vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(420px, 90vw);
    z-index: 41;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    padding: 14px 16px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  header {
    color: var(--ink);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  input {
    height: 30px;
    padding: 0 8px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
  }
  .options {
    max-height: 260px;
    overflow: auto;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .options button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 5px 10px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--ink);
  }
  .options button:hover {
    background: var(--surface-inset);
  }
  .options button.sel {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .err {
    margin: 0;
    color: var(--error);
    font-size: 13px;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
