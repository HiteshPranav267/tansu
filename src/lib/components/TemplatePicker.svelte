<script lang="ts">
  // "New notebook": pick Blank or a template, then name it. Each template is
  // drawn as a small drawing sheet showing its headings.
  import { api, localToday, type TemplateInfo } from "../api";
  import { app } from "../stores/app.svelte";

  const folder = $derived(app.templateFolder);
  let templates = $state<TemplateInfo[]>([]);
  let chosen = $state<string>("blank");
  let name = $state("");
  let busy = $state(false);
  let err = $state<string | null>(null);
  let input = $state<HTMLInputElement | null>(null);

  const BLANK: TemplateInfo = {
    id: "blank",
    name: "Blank",
    description: "An empty notebook.",
    origin: "builtin",
    defaultName: "",
    outline: [],
  };
  const all = $derived([BLANK, ...templates]);

  // Load the list each time the picker opens.
  $effect(() => {
    const f = folder;
    if (!f) return;
    chosen = "blank";
    name = "";
    err = null;
    busy = false;
    api
      .listTemplates(f.split("/")[0], localToday())
      .then((t) => (templates = t))
      .catch((e) => (err = String(e)));
    queueMicrotask(() => input?.focus());
  });

  function pick(t: TemplateInfo) {
    // Keep a name the user typed; otherwise suggest the template's.
    const suggested = all.find((x) => x.id === chosen)?.defaultName ?? "";
    if (!name.trim() || name === suggested) name = t.defaultName;
    chosen = t.id;
  }

  function close() {
    app.templateFolder = null;
  }

  async function create(e?: Event) {
    e?.preventDefault();
    const f = folder;
    if (!f || busy || !name.trim()) return;
    busy = true;
    try {
      const path =
        chosen === "blank"
          ? await api.createNotebook(f, name.trim())
          : await api.createFromTemplate(f, name.trim(), chosen, localToday());
      close();
      await app.refreshTree();
      await app.selectNotebook(path);
    } catch (x) {
      err = String(x);
      busy = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      close();
    }
  }
</script>

{#if folder}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={close}></div>
  <div class="picker" role="dialog" aria-modal="true" aria-label="New notebook" tabindex="-1" onkeydown={onKey}>
    <form onsubmit={create}>
      <header>
        <span class="label">New notebook</span>
        <span class="where">{folder}</span>
      </header>
      <div class="grid" role="listbox" aria-label="Templates">
        {#each all as t (t.id)}
          <button
            type="button"
            role="option"
            aria-selected={chosen === t.id}
            class="card"
            class:sel={chosen === t.id}
            onclick={() => pick(t)}
            ondblclick={() => {
              pick(t);
              void create();
            }}
          >
            <span class="sheet" aria-hidden="true">
              {#each t.outline.slice(0, 5) as h, i (i)}
                <span class="h">{h}</span>
                <span class="rule" class:short={i % 2 === 1}></span>
              {/each}
              <span class="tb"></span>
            </span>
            <span class="name">{t.name}</span>
            <span class="desc">{t.description}</span>
            {#if t.origin !== "builtin"}<span class="origin">{t.origin}</span>{/if}
          </button>
        {/each}
      </div>
      <label class="field">
        <span class="label">Name</span>
        <input bind:this={input} bind:value={name} spellcheck="false" placeholder="Notebook name" />
      </label>
      {#if err}<p class="err">{err}</p>{/if}
      <footer>
        <button type="button" class="btn" onclick={close}>Cancel</button>
        <button type="submit" class="btn primary" disabled={busy || !name.trim()}>Create</button>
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
  .picker {
    position: fixed;
    top: 8vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(760px, 94vw);
    max-height: 84vh;
    overflow: auto;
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
    gap: 14px;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .where {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    text-align: left;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--ink);
    transition: border-color var(--dur-fast) var(--ease);
  }
  .card:hover {
    border-color: var(--hairline-strong);
  }
  .card.sel {
    border-color: var(--accent);
    background: var(--surface);
  }
  /* A tiny drawing sheet: frame, heading labels, text rules, a title block. */
  .sheet {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 4px;
    height: 100px;
    padding: 7px 8px 18px;
    overflow: hidden;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    outline: 1px solid var(--hairline);
    outline-offset: -4px;
  }
  .h {
    flex: none;
    line-height: 9px;
    font-family: var(--font-ui);
    font-size: 7px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .card.sel .h {
    color: var(--accent);
  }
  .rule {
    height: 1px;
    background: var(--hairline);
    flex: none;
  }
  .rule.short {
    width: 60%;
  }
  .tb {
    position: absolute;
    right: 6px;
    bottom: 5px;
    width: 46%;
    height: 9px;
    border: 1px solid var(--hairline-strong);
  }
  .name {
    font-family: var(--font-ui);
    font-size: 12px;
    font-weight: 500;
  }
  .desc {
    font-size: 11.5px;
    line-height: 1.35;
    color: var(--text-muted);
  }
  .origin {
    font-family: var(--font-ui);
    font-size: 9.5px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--accent);
  }
  .field {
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
