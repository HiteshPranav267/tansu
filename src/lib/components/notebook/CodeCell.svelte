<script lang="ts">
  // A code / special cell: language tag, Run / Stop, the editor on an inset
  // panel, then its output. The engine is looked up from the fence language.
  import { Play, Square, Info, Eraser } from "@lucide/svelte";
  import type { EngineChoice } from "../../api";
  import type { NotebookSession } from "../../stores/session.svelte";
  import { isPhone } from "../../bridge";
  import { engineFor } from "../../stores/runs.svelte";
  import CellEditor from "./CellEditor.svelte";
  import OutputArea from "../outputs/OutputArea.svelte";
  import { builtins } from "../builtin/registry";

  let {
    session,
    uid,
    lang,
    id,
    attrs,
    source,
  }: {
    session: NotebookSession;
    uid: string;
    lang: string;
    id: string;
    attrs: [string, string][];
    source: string;
  } = $props();

  let engine = $state<EngineChoice | null | undefined>(undefined); // undefined = still asking
  let showInfo = $state(false);

  $effect(() => {
    const l = lang;
    engine = undefined;
    engineFor(l).then((c) => {
      if (l === lang) engine = c;
    });
  });

  const runs = $derived(session.runs);
  const running = $derived(runs.running === id);
  const queued = $derived(runs.queue.includes(id));
  const result = $derived(runs.results[id]);
  const outputs = $derived(running ? (runs.live[id] ?? []) : (result?.outputs ?? []));
  const missing = $derived(engine && (!engine.found || result?.status === "missing"));
  const Builtin = $derived(engine?.kind === "builtin" ? builtins[engine.id] : undefined);
  const runnable = $derived(!!engine && engine.kind !== "builtin" && session.format === "tansu");
  /** Programs and serial ports are on the computer; the phone shows what they left. */
  const elsewhere = $derived(isPhone && (runnable || engine?.id === "serial"));
  const editing = $derived(session.activeUid === uid);

  // Clicking the drawing opens its source, but not when using its own controls.
  function onBuiltinClick(e: MouseEvent) {
    if (editing || (e.target as HTMLElement).closest("button, a, input, select, th, canvas, label, .log, form")) return;
    session.activate(uid, "end");
  }

  function duration(ms: number): string {
    return ms < 1000 ? `${ms} ms` : ms < 60_000 ? `${(ms / 1000).toFixed(1)} s` : `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`;
  }
</script>

<div class="code" class:active={session.activeUid === uid} class:running>
  <header>
    <span class="lang">{lang}</span>
    <span class="id">#{id}</span>
    {#each attrs as [k, v] (k)}<span class="attr">{k}{v ? `=${v}` : ""}</span>{/each}

    <span class="meta">
      {#if running}<span class="busy">Running</span>
      {:else if queued}<span>Queued</span>
      {:else if result && result.status !== "missing"}
        <span class:err={result.status !== "ok"}>{result.status === "ok" ? "Done" : result.status}</span>
        <span>{duration(result.durationMs)}</span>
      {/if}
    </span>

    {#if elsewhere}
      {#if outputs.length}<span>Saved output</span>{/if}
    {:else if runnable}
      {#if result && !running}
        <button class="icon" title="Clear output" aria-label="Clear output" onclick={() => runs.clear(id)}>
          <Eraser size={13} strokeWidth={1.5} />
        </button>
      {/if}
      <button class="icon" title="Engine" aria-label="Engine details" aria-expanded={showInfo} onclick={() => (showInfo = !showInfo)}>
        <Info size={13} strokeWidth={1.5} />
      </button>
      {#if running || queued}
        <button class="run stop" title="Stop" onclick={() => runs.interrupt()}>
          <Square size={11} strokeWidth={1.5} /> Stop
        </button>
      {:else}
        <button class="run" title="Run (Shift+Enter)" onclick={() => runs.run(id)}>
          <Play size={12} strokeWidth={1.5} /> Run
        </button>
      {/if}
    {/if}
  </header>

  {#if showInfo && engine}
    <div class="info">
      <p><span class="label">Engine</span> {engine.name} <span class="kind">{engine.kind}</span></p>
      <p class="label">Runs</p>
      {#each result?.commands?.length ? result.commands : engine.commands as c (c)}<code>{c}</code>{/each}
      {#if engine.alternatives.length}
        <p class="alt">Also handled by: {engine.alternatives.join(", ")}</p>
      {/if}
    </div>
  {/if}

  {#if !Builtin || editing || elsewhere}
    <CellEditor {session} {uid} doc={source} {lang} placeholder="Code" />
  {/if}

  {#if elsewhere}
    {#if outputs.length}
      <OutputArea {outputs} resolve={session.resolveAsset} notebook={session.path} asLog={engine?.log ?? false} />
    {:else}
      <p class="laptop">Run this cell on the laptop; its output comes over with the next sync.</p>
    {/if}
  {:else if Builtin}
    <!-- Drawn in the app. Click the drawing to edit its source. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="builtin" class:editing onclick={onBuiltinClick}>
      <Builtin {source} {session} {id} {lang} />
    </div>
  {:else if missing && engine}
    <div class="missing" role="note">
      <p><span class="label">Engine not found</span> {engine.name} is not installed.</p>
      {#if engine.installHint}<p class="hint">{engine.installHint}</p>{/if}
      <p class="hint">Then open Settings → Engines and press Check again.</p>
    </div>
  {:else if outputs.length}
    <OutputArea {outputs} resolve={session.resolveAsset} notebook={session.path} asLog={engine?.log ?? false} />
  {/if}
</div>

<style>
  .code {
    margin: 6px 0 6px 8px;
    background: var(--surface-inset);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    overflow: hidden;
  }
  .code.active {
    border-color: var(--hairline-strong);
  }
  .code.running {
    border-color: var(--warning);
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 28px;
    padding: 0 6px 0 12px;
    border-bottom: 1px solid var(--hairline);
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .lang {
    color: var(--ink);
    font-weight: 500;
  }
  .id,
  .attr {
    text-transform: none;
  }
  .meta {
    margin-left: auto;
    display: flex;
    gap: 10px;
  }
  .busy {
    color: var(--warning);
  }
  .err {
    color: var(--error);
  }
  .icon {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border-radius: var(--radius);
  }
  .icon:hover {
    color: var(--ink);
  }
  .run {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    border-radius: var(--radius);
    color: var(--ink);
    border: 1px solid var(--hairline-strong);
    background: var(--surface);
  }
  .run:hover {
    color: var(--accent);
    border-color: var(--accent);
  }
  .run.stop {
    color: var(--warning);
  }
  .info {
    padding: 8px 12px;
    border-bottom: 1px solid var(--hairline);
    background: var(--surface);
    font-size: 13px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .info p {
    margin: 0;
  }
  .info .label {
    margin-right: 6px;
  }
  .kind {
    font-family: var(--font-ui);
    font-size: 10px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: var(--label-tracking);
  }
  .info code {
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-ligatures: none;
    user-select: text;
    word-break: break-all;
  }
  .alt {
    color: var(--text-muted);
  }
  .builtin {
    padding: 12px;
    background: var(--surface);
    cursor: pointer;
  }
  .builtin.editing {
    border-top: 1px solid var(--hairline);
    cursor: default;
  }
  .missing {
    padding: 10px 12px;
    border-top: 1px solid var(--hairline);
    background: var(--surface);
    border-left: 2px solid var(--warning);
  }
  .missing p {
    margin: 0;
    font-size: 13px;
  }
  .missing .label {
    color: var(--warning);
    margin-right: 6px;
  }
  .laptop {
    margin: 0;
    padding: 8px 12px;
    border-top: 1px solid var(--hairline);
    background: var(--surface);
    font-size: 12px;
    color: var(--text-muted);
  }
  .hint {
    color: var(--text-muted);
    user-select: text;
  }
</style>
