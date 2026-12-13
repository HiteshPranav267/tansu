<script lang="ts">
  // A file that an outside tool turns into something Tansu can show:
  // `[[kicad:…]]` through kicad-cli, STEP models through Gmsh. Shows the last
  // saved drawing; the tool itself only runs when you press the button.
  import { RefreshCw } from "@lucide/svelte";
  import { api, type CellResult } from "../../api";
  import OutputArea from "../outputs/OutputArea.svelte";

  let {
    notebook,
    src,
    resolve,
    engine,
    tool,
  }: { notebook: string; src: string; resolve: (p: string) => string; engine: string; tool: string } = $props();

  let result = $state.raw<CellResult | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let stamp = $state(0);

  async function go(run: boolean) {
    busy = run;
    try {
      result = await api.convertAsset(notebook, src, engine, run);
      error = null;
      if (run) stamp++;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void [notebook, src, engine];
    void go(false);
  });

  // Same file name after a refresh: the stamp makes the webview load it again.
  const fresh = (p: string) => (stamp ? `${resolve(p)}?v=${stamp}` : resolve(p));
  const drawn = $derived(result?.outputs.filter((o) => o.type === "image" || o.type === "file") ?? []);
  const failed = $derived(result && result.status !== "ok" && result.status !== "missing");
</script>

<div class="drawing">
  <header>
    <span class="label">{tool} · {src.split("/").pop()}</span>
    <button onclick={() => go(true)} disabled={busy}>
      <RefreshCw size={12} strokeWidth={1.5} />{busy ? "Working…" : drawn.length ? "Refresh" : "Draw"}
    </button>
  </header>
  {#if error}<p class="msg err">{error}</p>
  {:else if result?.status === "missing"}
    <p class="msg"><span class="warn">Not installed.</span> {tool} isn't on this computer's PATH. Settings → Engines shows how to get it.</p>
  {:else if failed}<OutputArea outputs={result!.outputs} {resolve} {notebook} asLog />
  {:else if drawn.length}<OutputArea outputs={drawn} resolve={fresh} {notebook} />
  {:else}<p class="msg">Not drawn yet.</p>{/if}
</div>

<style>
  .drawing {
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 6px 0 12px;
  }
  .label {
    text-transform: none;
  }
  header button {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  header button:hover {
    color: var(--accent);
    border-color: var(--accent);
  }
  .msg {
    margin: 0;
    padding: 8px 12px;
    font-size: 13px;
    color: var(--text-muted);
    border-top: 1px solid var(--hairline);
  }
  .err {
    color: var(--error);
  }
  .warn {
    color: var(--warning);
  }
</style>
