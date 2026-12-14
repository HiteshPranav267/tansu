<script lang="ts">
  // Earlier versions of the open notebook: autosave snapshots and, when the
  // vault keeps a history, its commits. Pick one to see what changed since.
  import { X } from "@lucide/svelte";
  import { api } from "../api";
  import { countChanges, diffLines, hunks, type Row } from "../diff";
  import { app } from "../stores/app.svelte";
  import { vault } from "../stores/vault.svelte";

  interface Item {
    id: string;
    /** The file's path in that commit; null for a snapshot. */
    file: string | null;
    when: Date;
    label: string;
  }

  const session = $derived(app.historyOpen ? app.session : null);
  let items = $state<Item[]>([]);
  let picked = $state<Item | null>(null);
  let against = $state<"now" | "before">("now");
  let rows = $state<Row[] | null>(null);
  let all = $state(false);
  let confirming = $state(false);
  let err = $state<string | null>(null);
  let run = 0;

  $effect(() => {
    if (session) void load(session.path);
  });

  async function load(path: string) {
    items = [];
    picked = null;
    rows = null;
    err = null;
    try {
      await app.session?.flush();
      const v = await api.listVersions(path);
      items = [
        ...v.snapshots.map((s) => ({ id: s.id, file: null, when: new Date(s.at), label: "Autosave" })),
        ...v.commits.map((c) => ({ id: c.id, file: c.path, when: new Date(c.at), label: c.message })),
      ].sort((a, b) => b.when.getTime() - a.when.getTime());
      if (items.length) await pick(items[0]);
    } catch (e) {
      err = String(e);
    }
  }

  async function pick(item: Item) {
    if (!session) return;
    const mine = ++run;
    picked = item;
    confirming = false;
    try {
      const path = session.path;
      const older = items[items.indexOf(item) + 1];
      const [a, b] =
        against === "now"
          ? [item, { id: "now", file: null }]
          : [older ?? null, item];
      const read = (v: { id: string; file: string | null } | null) => (v ? api.readVersion(path, v.id, v.file) : "");
      const [from, to] = await Promise.all([read(a), read(b)]);
      if (mine === run) rows = diffLines(from, to);
    } catch (e) {
      if (mine === run) err = String(e);
    }
  }

  function compare(with_: "now" | "before") {
    against = with_;
    if (picked) void pick(picked);
  }

  async function restore() {
    const s = session;
    const v = picked;
    if (!s || !v) return;
    if (!confirming) {
      confirming = true;
      return;
    }
    try {
      await s.restore(v.id, v.file);
      app.historyOpen = false;
    } catch (e) {
      err = String(e);
    }
  }

  const shown = $derived(rows ? (all ? rows : hunks(rows)) : []);
  const count = $derived(rows ? countChanges(rows) : null);
  const day = (d: Date) => d.toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" });
  const time = (d: Date) => d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      app.historyOpen = false;
    }
  }
</script>

{#if session}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => (app.historyOpen = false)}></div>
  <div class="history" role="dialog" aria-modal="true" aria-label="History" tabindex="-1" onkeydown={onKey}>
    <aside>
      <span class="label">History</span>
      <p class="what">{session.title}</p>
      <div class="list">
        {#each items as v, i (v.id + (v.file ?? ""))}
          {#if i === 0 || day(v.when) !== day(items[i - 1].when)}<span class="label day">{day(v.when)}</span>{/if}
          <button class:on={picked === v} onclick={() => pick(v)}>
            <span class="time">{time(v.when)}</span>
            <span class="msg" class:auto={!v.file} title={v.label}>{v.label}</span>
          </button>
        {:else}
          <p class="hint">No earlier versions yet. One is kept before a save, at most every 5 minutes.</p>
        {/each}
      </div>
      {#if vault.history && !vault.history.on}
        <p class="hint">
          {vault.history.git
            ? "Only the newest 20 autosaves are kept. Turn on vault history in Settings to keep every version."
            : "Install git to keep every version, not only the newest 20 autosaves."}
        </p>
      {/if}
    </aside>

    <section>
      <header>
        <div class="seg">
          <button class:on={against === "now"} onclick={() => compare("now")}>Since then</button>
          <button class:on={against === "before"} onclick={() => compare("before")}>That change</button>
        </div>
        {#if count}
          <span class="count"><b class="add">+{count.added}</b> <b class="del">−{count.removed}</b></span>
        {/if}
        <label class="check"><input type="checkbox" bind:checked={all} /> Whole file</label>
        <span class="grow"></span>
        {#if confirming}<span class="hint">The current text is kept as an autosave first.</span>{/if}
        <button class="btn" class:primary={confirming} disabled={!picked} onclick={restore}>
          {confirming ? "Restore now" : "Restore this version"}
        </button>
        <button class="x" aria-label="Close" onclick={() => (app.historyOpen = false)}><X size={16} strokeWidth={1.5} /></button>
      </header>
      {#if err}
        <p class="err">{err}</p>
      {:else if rows && !countChanges(rows).added && !countChanges(rows).removed && !all}
        <p class="nothing">{against === "now" ? "Nothing has changed since this version." : "The text did not change here."}</p>
      {:else}
        <div class="diff">
          {#each shown as r, i (i)}
            {#if r}
              <div class="row {r.kind}">
                <span class="n">{r.a ?? ""}</span><span class="n">{r.b ?? ""}</span>
                <span class="sign">{r.kind === "add" ? "+" : r.kind === "del" ? "−" : ""}</span>
                <span class="text">{#each r.parts as p, k (k)}{#if p.mark}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</span>
              </div>
            {:else}
              <div class="gap"></div>
            {/if}
          {/each}
        </div>
      {/if}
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
  .history {
    position: fixed;
    inset: 5vh 5vw;
    z-index: 41;
    display: grid;
    grid-template-columns: 250px minmax(0, 1fr);
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    overflow: hidden;
  }
  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 14px 0 12px;
    border-right: 1px solid var(--hairline);
  }
  aside > :not(.list) {
    padding: 0 16px;
  }
  .what {
    margin: 6px 0 10px;
    font-size: 15px;
    font-weight: 500;
  }
  .list {
    flex: 1;
    overflow: auto;
    padding: 0 8px;
  }
  .day {
    display: block;
    padding: 10px 8px 4px;
  }
  .list button {
    display: flex;
    gap: 10px;
    width: 100%;
    padding: 5px 8px;
    border-radius: var(--radius);
    text-align: left;
    font-size: 13px;
  }
  .list button:hover {
    background: var(--surface-inset);
  }
  .list button.on {
    background: var(--accent-soft);
  }
  .time {
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--text-muted);
  }
  .on .time {
    color: var(--accent);
  }
  .msg {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .msg.auto,
  .hint {
    color: var(--text-muted);
  }
  .hint {
    font-size: 12px;
    margin: 8px 0 0;
  }
  header .hint {
    margin: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--hairline);
  }
  .seg {
    display: flex;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  .seg button {
    padding: 5px 12px;
    font-family: var(--font-ui);
    font-size: 11px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .seg button + button {
    border-left: 1px solid var(--hairline);
  }
  .seg button.on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .count {
    font-family: var(--font-code);
    font-size: 12px;
  }
  .count b {
    font-weight: 500;
  }
  .count .add {
    color: var(--success);
  }
  .count .del {
    color: var(--error);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
  }
  .grow {
    flex: 1;
  }
  .x {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    color: var(--text-muted);
  }
  .x:hover {
    color: var(--accent);
  }
  .err,
  .nothing {
    margin: 0;
    padding: 24px;
    font-size: 14px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  .diff {
    flex: 1;
    overflow: auto;
    padding: 8px 0 24px;
    font-family: var(--font-code);
    font-size: 12.5px;
    line-height: 1.6;
  }
  .row {
    display: grid;
    grid-template-columns: 44px 44px 20px minmax(0, 1fr);
    padding-right: 16px;
  }
  .n {
    text-align: right;
    padding-right: 10px;
    color: var(--text-muted);
    font-size: 11px;
    line-height: 1.82;
    user-select: none;
  }
  .sign {
    text-align: center;
    user-select: none;
  }
  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .add {
    --c: var(--success);
  }
  .del {
    --c: var(--error);
  }
  .row.add,
  .row.del {
    background: color-mix(in srgb, var(--c) 8%, transparent);
  }
  .row.add .sign,
  .row.del .sign {
    color: var(--c);
  }
  mark {
    color: inherit;
    background: color-mix(in srgb, var(--c) 26%, transparent);
    border-radius: 1px;
  }
  .gap {
    height: 0;
    margin: 9px 16px;
    border-top: 1px dashed var(--hairline-strong);
  }
</style>
