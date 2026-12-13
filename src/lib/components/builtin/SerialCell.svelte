<script lang="ts">
  // Serial monitor. The cell's text holds the settings (`port = COM5`,
  // `baud = 115200`); the pickers here edit those lines. Opening the port is
  // always a click, and leaving the notebook closes it.
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { api, type PortInfo, type SerialEvent } from "../../api";
  import { captureCsv, fields, serialConfig, setConfig, type SerialLine } from "../../parsers/telemetry";
  import type { NotebookSession } from "../../stores/session.svelte";
  import SeriesPlot from "../viewers/SeriesPlot.svelte";

  let { source, session, id = "" }: { source: string; session?: NotebookSession; id?: string } = $props();

  const BAUDS = [9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600, 1000000];
  const KEEP = 200_000; // lines kept for "Save capture"
  const TAIL = 500; // lines on screen
  const POINTS = 600; // samples per plotted field

  const config = $derived(serialConfig(source));
  let ports = $state<PortInfo[]>([]);
  let state_ = $state<"closed" | "opening" | "open">("closed");
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let message = $state("");
  let follow = $state(true);
  let box = $state<HTMLElement | null>(null);

  // The full capture is a plain array; only what's on screen is reactive.
  let all: SerialLine[] = [];
  let count = $state(0);
  let tail = $state.raw<SerialLine[]>([]);
  let plot = $state.raw<{ x: number[]; series: { name: string; y: number[] }[] } | null>(null);

  const path = $derived(session?.path ?? "");
  const live = $derived(session?.format === "tansu");

  async function refresh() {
    ports = await api.serialPorts().catch(() => []);
  }

  onMount(() => {
    const me = { path, id };
    void refresh();
    const un = listen<SerialEvent>("serial-data", ({ payload: p }) => {
      if (p.path !== me.path || p.cellId !== me.id) return;
      if (p.lines.length) add(p.lines);
      if (p.closed) {
        state_ = "closed";
        if (p.error) error = `Port closed: ${p.error}`;
      }
    });
    return () => {
      un.then((f) => f());
      if (me.path) void api.serialClose(me.path, me.id);
    };
  });

  function add(lines: SerialLine[]) {
    all.push(...lines);
    if (all.length > KEEP * 1.1) all = all.slice(-KEEP);
    count = all.length;
    tail = all.slice(-TAIL);
    draw();
    if (follow) requestAnimationFrame(() => box?.scrollTo({ top: box.scrollHeight }));
  }

  /** Numeric fields of the last lines, one series per name. */
  function draw() {
    const rows = all.slice(-POINTS * 2).map((l) => ({ t: l.t, f: fields(l.text) })).filter((r) => r.f.length).slice(-POINTS);
    const names = [...new Set(rows.flatMap((r) => r.f.map(([n]) => n)))].slice(0, 6);
    if (rows.length < 2 || !names.length) return void (plot = null);
    plot = {
      x: rows.map((r) => r.t),
      series: names.map((name) => ({ name, y: rows.map((r) => r.f.find(([n]) => n === name)?.[1] ?? NaN) })),
    };
  }

  async function open() {
    error = note = null;
    if (!config.port) return void (error = "Pick a port first.");
    state_ = "opening";
    try {
      await api.serialOpen(path, id, config.port, config.baud);
      all = [];
      add([]);
      state_ = "open";
    } catch (e) {
      error = String(e);
      state_ = "closed";
    }
  }

  async function send(e: Event) {
    e.preventDefault();
    try {
      await api.serialWrite(path, id, message + config.ending);
      message = "";
    } catch (err) {
      error = String(err);
    }
  }

  async function save() {
    const d = new Date();
    const stamp = new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19).replace(/[-:]/g, "").replace("T", "-");
    try {
      const rel = await api.saveAssetBytes(path, `serial-${stamp}.csv`, new TextEncoder().encode(captureCsv(all)));
      note = `Saved. Show it with [[csv:${rel}]]`;
    } catch (e) {
      error = String(e);
    }
  }

  function set(key: string, value: string) {
    const uid = session?.cells.find((c) => c.cell.kind === "code" && c.cell.id === id)?.uid;
    if (uid) session!.setSource(uid, setConfig(source, key, value));
  }
</script>

<div class="serial">
  <div class="bar">
    <select value={config.port} aria-label="Port" disabled={state_ !== "closed"} onfocus={refresh} onchange={(e) => set("port", e.currentTarget.value)}>
      <option value="">{ports.length ? "Pick a port" : "No ports found"}</option>
      {#if config.port && !ports.some((p) => p.name === config.port)}<option value={config.port}>{config.port} (not connected)</option>{/if}
      {#each ports as p (p.name)}<option value={p.name}>{p.name}{p.description ? ` · ${p.description}` : ""}</option>{/each}
    </select>
    <select value={config.baud} aria-label="Baud rate" disabled={state_ !== "closed"} onchange={(e) => set("baud", e.currentTarget.value)}>
      {#each [...new Set([...BAUDS, config.baud])].sort((a, b) => a - b) as b (b)}<option value={b}>{b}</option>{/each}
    </select>
    {#if state_ === "open"}
      <button class="main on" onclick={() => api.serialClose(path, id)}>Close</button>
    {:else}
      <button class="main" onclick={open} disabled={!live || state_ === "opening"}>Open</button>
    {/if}
    <span class="status"><i class={state_}></i>{state_ === "open" ? `${count.toLocaleString("en")} lines` : state_}</span>
    <label class="follow"><input type="checkbox" bind:checked={follow} /> Follow</label>
    {#if count}
      <button onclick={save}>Save capture</button>
      <button onclick={() => ((all = []), add([]), (note = null))}>Clear</button>
    {/if}
  </div>
  {#if error}<p class="err">{error}</p>{/if}
  {#if note}<p class="note">{note}</p>{/if}
  {#if plot}<SeriesPlot x={plot.x} series={plot.series} xUnit="s" height={180} />{/if}
  {#if count}
    <pre class="log" bind:this={box}>{#each tail as l, i (count - tail.length + i)}<span class="t">{l.t.toFixed(3)}</span>{l.text}{"\n"}{/each}</pre>
  {:else if state_ === "open"}
    <p class="note">Listening on {config.port}…</p>
  {/if}
  {#if state_ === "open"}
    <form onsubmit={send}>
      <input bind:value={message} placeholder="Send…" aria-label="Text to send" spellcheck="false" autocomplete="off" />
      <button>Send</button>
    </form>
  {/if}
</div>

<style>
  .serial {
    display: flex;
    flex-direction: column;
    gap: 8px;
    cursor: default;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  select,
  form input {
    height: 26px;
    padding: 0 6px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--ink);
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    max-width: 280px;
  }
  button {
    height: 26px;
    padding: 0 10px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  button:hover:not(:disabled),
  .main.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  button:disabled {
    color: var(--text-muted);
  }
  .status,
  .follow {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--text-muted);
  }
  .status {
    margin-right: auto;
  }
  .status i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    border: 1px solid var(--muted);
  }
  .status i.open {
    background: var(--success);
    border-color: var(--success);
  }
  p {
    margin: 0;
    font-size: 12px;
  }
  .err {
    color: var(--error);
  }
  .note {
    color: var(--text-muted);
    user-select: text;
  }
  .log {
    margin: 0;
    height: 220px;
    overflow: auto;
    padding: 6px 10px;
    font-family: var(--font-code);
    font-size: 12px;
    line-height: 1.5;
    font-variant-ligatures: none;
    white-space: pre-wrap;
    word-break: break-word;
    border: 1px solid var(--hairline);
    background: var(--surface-inset);
    user-select: text;
  }
  .t {
    display: inline-block;
    min-width: 9ch;
    margin-right: 10px;
    text-align: right;
    color: var(--text-muted);
    user-select: none;
  }
  form {
    display: flex;
    gap: 8px;
  }
  form input {
    flex: 1;
    max-width: none;
  }
</style>
