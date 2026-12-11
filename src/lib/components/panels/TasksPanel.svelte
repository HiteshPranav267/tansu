<script lang="ts">
  // Every `- [ ]` in the vault, grouped by when it is due. Ticking one edits
  // that notebook's file (Rust keeps a snapshot first).
  import { api, localToday, type TaskItem } from "../../api";
  import { app } from "../../stores/app.svelte";

  type Filter = "open" | "week" | "overdue" | "done";
  let tasks = $state<TaskItem[]>([]);
  let filter = $state<Filter>("open");
  let workspace = $state<string>("all");
  let err = $state<string | null>(null);
  let busy = $state<string | null>(null);

  // Reload when the index changes (files edited, saved, or ticked here).
  $effect(() => {
    void app.indexVersion;
    if (!app.indexReady) return;
    api
      .listTasks()
      .then((t) => {
        tasks = t;
        err = null;
      })
      .catch((e) => (err = String(e)));
  });

  const today = $derived.by(() => {
    void app.indexVersion; // re-read the date now and then
    return localToday();
  });
  /** Sunday of this week (weeks start on Monday). */
  const weekEnd = $derived.by(() => {
    const d = new Date(`${today}T00:00:00`);
    d.setDate(d.getDate() + ((7 - d.getDay()) % 7));
    return localToday(d);
  });

  const workspaces = $derived(app.tree?.workspaces.map((w) => w.name) ?? []);

  const shown = $derived(
    tasks.filter((t) => {
      if (workspace !== "all" && t.workspace !== workspace) return false;
      if (filter === "done") return t.done;
      if (t.done) return false;
      if (filter === "week") return !!t.due && t.due <= weekEnd;
      if (filter === "overdue") return !!t.due && t.due < today;
      return true;
    }),
  );

  /** Overdue, this week, later, no date; each sorted by due date. */
  const groups = $derived.by(() => {
    const by = (name: string, f: (t: TaskItem) => boolean) => ({
      name,
      items: shown.filter(f).sort((a, b) => (a.due ?? "").localeCompare(b.due ?? "")),
    });
    if (filter === "done") return [by("Done", () => true)];
    return [
      by("Overdue", (t) => !!t.due && t.due < today),
      by("This week", (t) => !!t.due && t.due >= today && t.due <= weekEnd),
      by("Later", (t) => !!t.due && t.due > weekEnd),
      by("No date", (t) => !t.due),
    ].filter((g) => g.items.length);
  });

  function dueLabel(iso: string): string {
    const d = new Date(`${iso}T00:00:00`);
    return d.toLocaleDateString("en-GB", { day: "2-digit", month: "short" }).toUpperCase();
  }

  async function toggle(t: TaskItem) {
    const key = `${t.path}:${t.line}`;
    busy = key;
    try {
      const open = app.session?.path === t.path ? app.session : null;
      await open?.flush(); // the file must hold the latest edits first
      await api.setTaskDone(t.path, t.line, !t.done);
      await open?.checkDisk();
      t.done = !t.done; // show it now; the index update follows
    } catch (e) {
      err = String(e);
    } finally {
      busy = null;
    }
  }

  async function open(t: TaskItem) {
    await app.selectNotebook(t.path, t.section);
  }

  const FILTERS: [Filter, string][] = [
    ["open", "Open"],
    ["week", "This week"],
    ["overdue", "Overdue"],
    ["done", "Done"],
  ];
</script>

<div class="tasks">
  <div class="filters" role="radiogroup" aria-label="Show">
    {#each FILTERS as [f, label] (f)}
      <button role="radio" aria-checked={filter === f} class:on={filter === f} onclick={() => (filter = f)}>{label}</button>
    {/each}
  </div>
  <select bind:value={workspace} aria-label="Workspace">
    <option value="all">All workspaces</option>
    {#each workspaces as w (w)}<option value={w}>{w}</option>{/each}
  </select>

  {#if err}<p class="err">{err}</p>{/if}
  {#if !app.indexReady}
    <p class="hint">Indexing…</p>
  {:else if groups.length === 0}
    <p class="hint">{filter === "done" ? "Nothing ticked yet." : "No open tasks. Calm."}</p>
  {/if}

  {#each groups as g (g.name)}
    <section>
      <h3 class="label" class:overdue={g.name === "Overdue"}>{g.name} <span>{g.items.length}</span></h3>
      <ul>
        {#each g.items as t (`${t.path}:${t.line}`)}
          <li class:done={t.done}>
            <input
              type="checkbox"
              checked={t.done}
              disabled={busy === `${t.path}:${t.line}`}
              aria-label={t.done ? "Mark not done" : "Mark done"}
              onchange={() => toggle(t)}
            />
            <button class="body" onclick={() => open(t)} title="Open {t.title}">
              <span class="text">{t.text}</span>
              <span class="meta">
                {#if t.due}<span class="due" class:late={!t.done && t.due < today}>{dueLabel(t.due)}</span>{/if}
                <span class="where">{t.title}{t.section ? ` · ${t.section}` : ""}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .tasks {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .filters {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  .filters button {
    padding: 4px 0;
    font-family: var(--font-ui);
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .filters button + button {
    border-left: 1px solid var(--hairline);
  }
  .filters button.on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  select {
    height: 26px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 11px;
  }
  h3 {
    margin: 10px 0 4px;
    display: flex;
    justify-content: space-between;
  }
  h3.overdue {
    color: var(--accent);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 5px 2px;
    border-bottom: 1px solid var(--hairline);
  }
  li input {
    margin-top: 3px;
    accent-color: var(--accent);
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
    text-align: left;
    color: var(--ink);
  }
  .text {
    font-size: 13px;
    line-height: 1.35;
  }
  li.done .text {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .meta {
    display: flex;
    gap: 6px;
    align-items: baseline;
    font-family: var(--font-ui);
    font-size: 10px;
    color: var(--text-muted);
    min-width: 0;
  }
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .due {
    color: var(--warning);
    flex: none;
  }
  .due.late {
    color: var(--accent);
  }
  .hint {
    color: var(--text-muted);
    font-size: 13px;
  }
  .err {
    color: var(--error);
    font-size: 12px;
  }
</style>
