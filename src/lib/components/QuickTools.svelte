<script lang="ts">
  // Quick tools: every calculator as a small form, without needing a cell.
  // "Insert as cell" puts the same inputs into the open notebook.
  import { app } from "../stores/app.svelte";
  import { toolContext, runTool } from "../tools/context";
  import { activeFields, starter, type Report } from "../tools/core";
  import { TOOLS } from "../tools/index";
  import NumFmtCell from "./builtin/NumFmtCell.svelte";
  import ReportView from "./builtin/ReportView.svelte";

  const NUM = "numfmt";
  const groups = [...new Set(TOOLS.map((t) => t.group))];

  // Values typed for each tool, kept while the app is open.
  let values = $state<Record<string, Record<string, string>>>({});
  let number = $state("value = 0x3F80\nwidth = 16\nfrac  = 8");
  let report = $state.raw<Report | null>(null);
  let error = $state<string | null>(null);

  const id = $derived(app.quickTool);
  const tool = $derived(TOOLS.find((t) => t.id === id));
  const raw = $derived(new Map(Object.entries((tool && values[tool.id]) ?? {})));
  const fields = $derived(tool ? activeFields(tool, raw) : []);
  const text = $derived(tool ? starter(tool, raw) : number);

  $effect(() => {
    const [t, src] = [tool, text];
    if (!t) return;
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const r = await runTool(t, src, toolContext(app.session?.path ?? null, app.session?.params.list() ?? []));
        if (live) [report, error] = [r, null];
      } catch (e) {
        if (live) [report, error] = [null, e instanceof Error ? e.message : String(e)];
      }
    }, 80);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });

  function set(key: string, value: string) {
    if (tool) values[tool.id] = { ...values[tool.id], [key]: value };
  }
  const close = () => (app.quickTool = null);

  function insert() {
    const s = app.session;
    if (!s || !id) return;
    const at = s.cells.findIndex((c) => c.uid === s.activeUid);
    s.insert(at < 0 ? s.cells.length : at + 1, id, text);
    close();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    close();
  }
</script>

{#if id}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={close}></div>
  <div class="quick" role="dialog" aria-modal="true" aria-label="Quick tools" tabindex="-1" onkeydown={onKey}>
    <nav aria-label="Tools">
      {#each groups as g (g)}
        <span class="label">{g}</span>
        {#each TOOLS.filter((t) => t.group === g) as t (t.id)}
          <button class:on={t.id === id} aria-current={t.id === id} onclick={() => (app.quickTool = t.id)}>{t.name}</button>
        {/each}
        {#if g === "Quick"}<button class:on={id === NUM} aria-current={id === NUM} onclick={() => (app.quickTool = NUM)}>Number formats</button>{/if}
      {/each}
    </nav>
    <section>
      <div class="body">
        <h2>{tool?.name ?? "Number formats"}</h2>
        {#if tool}
          <div class="form">
            {#each fields as f (`${tool.id}.${f.key}`)}
              <label for="qt-{f.key}">{f.label}</label>
              {#if f.options}
                <select id="qt-{f.key}" value={raw.get(f.key) || f.value} onchange={(e) => set(f.key, e.currentTarget.value)}>
                  {#each f.options as o (o)}<option value={o}>{o}</option>{/each}
                </select>
              {:else}
                <input id="qt-{f.key}" value={raw.get(f.key) ?? f.value} spellcheck="false" autocomplete="off" oninput={(e) => set(f.key, e.currentTarget.value)} />
              {/if}
            {/each}
          </div>
          {#if error}<p class="err">{error}</p>{/if}
          {#if report}<ReportView {report} />{/if}
        {:else}
          <textarea bind:value={number} rows="3" spellcheck="false" aria-label="Number"></textarea>
          <p class="hint">Also: -12, 16'hBEEF, 0b1010, 1.5 as single, -3.25 as q8.8</p>
          <NumFmtCell source={number} onchange={(s) => (number = s)} />
        {/if}
      </div>
      <footer>
        <button class="btn" onclick={close}>Close</button>
        <button class="btn primary" disabled={!app.session || app.session.format !== "tansu"} onclick={insert}>Insert as cell</button>
      </footer>
    </section>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    z-index: 40;
  }
  .quick {
    position: fixed;
    inset: 6vh max(5vw, calc(50vw - 480px));
    z-index: 41;
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    overflow: hidden;
  }
  nav {
    display: flex;
    flex-direction: column;
    padding: 12px 0;
    border-right: 1px solid var(--hairline);
    overflow-y: auto;
  }
  nav .label {
    padding: 10px 16px 4px;
  }
  nav button {
    padding: 4px 16px;
    text-align: left;
    font-size: 13px;
    color: var(--ink);
  }
  nav button:hover {
    background: var(--surface-inset);
  }
  nav .on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 20px;
    overflow-y: auto;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 500;
  }
  .form {
    display: grid;
    grid-template-columns: minmax(0, max-content) 170px;
    gap: 6px 20px;
    align-items: center;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--hairline);
    font-size: 13px;
  }
  .form label {
    color: var(--text-muted);
  }
  input,
  select,
  textarea {
    height: 26px;
    padding: 0 8px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--ink);
    background: var(--paper);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  textarea {
    height: auto;
    padding: 6px 8px;
    line-height: 1.5;
    resize: vertical;
  }
  input:focus,
  select:focus,
  textarea:focus {
    outline: none;
    border-color: var(--accent);
  }
  .hint,
  .err {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
    white-space: pre-wrap;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 20px;
    border-top: 1px solid var(--hairline);
  }
</style>
