<script lang="ts">
  // Settings → Engines: every engine manifest, whether its tool is installed,
  // and a Test button to check again after installing something.
  import { RefreshCw } from "@lucide/svelte";
  import { api, type EngineInfo } from "../../api";
  import { forgetEngines } from "../../stores/runs.svelte";

  let engines = $state<EngineInfo[]>([]);
  let problems = $state<string[]>([]);
  let loading = $state(true);
  let testing = $state<string | null>(null);
  let open = $state<string | null>(null);

  async function load(refresh = false) {
    loading = true;
    try {
      const r = await api.listEngines(refresh);
      if (refresh) forgetEngines();
      // Installed first, then by name.
      engines = r.engines.sort(
        (a, b) => Number(!!b.detection?.found) - Number(!!a.detection?.found) || a.name.localeCompare(b.name),
      );
      problems = r.problems;
    } finally {
      loading = false;
    }
  }

  async function test(id: string) {
    testing = id;
    try {
      const d = await api.testEngine(id);
      engines = engines.map((e) => (e.id === id ? { ...e, detection: d } : e));
      forgetEngines();
    } finally {
      testing = null;
    }
  }

  $effect(() => {
    load();
  });

  const found = $derived(engines.filter((e) => e.detection?.found).length);
  const firstMissing = $derived(engines.find((e) => !e.detection?.found)?.id);
</script>

<p class="muted">
  {#if loading}Checking installed tools…{:else}{found} of {engines.length} installed.{/if}
  Add your own in <code>.tansu/engines/*.toml</code> inside the vault.
</p>
<button class="btn again" disabled={loading} onclick={() => load(true)}>
  <RefreshCw size={13} strokeWidth={1.5} />
  {loading ? "Checking…" : "Check again"}
</button>

<ul>
  {#each engines as e (e.id)}
    {@const ok = e.detection?.found}
    <li>
      {#if e.id === firstMissing}
        <p class="label head">Not installed</p>
        <p class="muted">
          These are separate programs that Tansu can use. Open one to see how to install it, then press Check again.
        </p>
      {/if}
      <button class="row" aria-expanded={open === e.id} onclick={() => (open = open === e.id ? null : e.id)}>
        <span class="led" class:ok class:no={e.detection && !ok}></span>
        <span class="name" class:off={!ok}>{e.name}</span>
        {#if e.source === "vault"}<span class="src label">Vault</span>{/if}
      </button>
      {#if open === e.id}
        <div class="detail">
          <p><span class="label">Fences</span> {e.fences.join(", ")}</p>
          <p><span class="label">Kind</span> {e.kind}</p>
          {#if ok && e.detection?.version}<p class="ver">{e.detection.version}</p>{/if}
          {#if !ok && e.installHint}<p class="hint">{e.installHint}</p>{/if}
          <button class="btn" disabled={testing === e.id} onclick={() => test(e.id)}>
            <RefreshCw size={13} strokeWidth={1.5} />
            {testing === e.id ? "Testing…" : "Test"}
          </button>
        </div>
      {/if}
    </li>
  {/each}
</ul>

{#each problems as p (p)}<p class="problem">{p}</p>{/each}

<style>
  .muted {
    color: var(--text-muted);
    font-size: 12px;
    margin: 0 0 8px;
  }
  code {
    font-family: var(--font-code);
    font-size: 11px;
  }
  .again {
    margin-bottom: 10px;
  }
  .head {
    margin: 14px 0 4px;
  }
  .off {
    color: var(--text-muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    width: 100%;
    height: 28px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px;
    border-radius: var(--radius);
    text-align: left;
    font-size: 13px;
    color: var(--ink);
  }
  .row:hover {
    background: var(--surface-inset);
  }
  .led {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--hairline-strong);
    flex: none;
  }
  .led.ok {
    background: var(--success);
  }
  .led.no {
    background: transparent;
    border: 1px solid var(--text-muted);
  }
  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .src {
    color: var(--accent);
  }
  .detail {
    padding: 4px 6px 10px 20px;
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-items: flex-start;
  }
  .detail p {
    margin: 0;
  }
  .detail .label {
    margin-right: 6px;
  }
  .ver {
    font-family: var(--font-code);
    color: var(--text-muted);
    word-break: break-all;
  }
  .hint {
    color: var(--text-muted);
    user-select: text;
  }
  .problem {
    color: var(--error);
    font-size: 12px;
  }
</style>
