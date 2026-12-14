<script lang="ts">
  // On the phone: pair with the computer, then sync on demand.
  import { RefreshCw } from "@lucide/svelte";
  import { app } from "../../stores/app.svelte";
  import { sync } from "../../stores/sync.svelte";

  /** In the vault list only the button and the result are shown. */
  let { brief = false }: { brief?: boolean } = $props();

  let address = $state("");
  let code = $state("");
  let editing = $state(false);

  const s = $derived(sync.status);
  const name = (path: string) => (path.split("/").pop() ?? path).replace(/\.tansu$|\.md$/i, "");
  const when = (iso: string) =>
    new Date(iso).toLocaleString("en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" });

  function submit(e: SubmitEvent) {
    e.preventDefault();
    void sync.pair(address, code);
  }
  async function saveAddress(e: SubmitEvent) {
    e.preventDefault();
    await sync.setAddress(address);
    editing = false;
  }
</script>

<section class:brief>
  {#if !brief}<h3 class="label">Sync</h3>{/if}

  {#if s?.computer}
    <button class="btn" class:primary={!brief} disabled={sync.busy} onclick={() => sync.sync()}>
      <RefreshCw size={14} strokeWidth={1.5} />
      {#if sync.progress?.all}{sync.progress.done} / {sync.progress.all}
      {:else if sync.busy}Syncing…
      {:else}Sync{s.unsynced ? ` · ${s.unsynced} to send` : ""}{/if}
    </button>
    <p class="muted">{s.lastSync ? `Last synced ${when(s.lastSync)}` : "Not synced yet"} with {s.computer[0]}</p>

    {#if sync.report}
      <p class="result" role="status">{sync.summary}.</p>
      {#each sync.report.kept as path (path)}
        <p class="note">
          Changed on both sides, so both are kept. Yours is now
          <button class="link" onclick={() => app.selectNotebook(path)}>{name(path)}</button>
        </p>
      {/each}
      {#each sync.report.problems as p (p)}<p class="note warn">{p}</p>{/each}
    {/if}

    {#if !brief}
      {#if editing}
        <form onsubmit={saveAddress}>
          <label><span class="label">Address</span><input bind:value={address} inputmode="decimal" autocomplete="off" /></label>
          <div class="actions">
            <button class="btn" disabled={!address.trim() || sync.busy}>Save</button>
            <button class="btn" type="button" onclick={() => (editing = false)}>Cancel</button>
          </div>
        </form>
      {:else}
        <div class="actions">
          <button
            class="btn"
            onclick={() => {
              address = s.computer?.[1] ?? "";
              editing = true;
            }}>{s.computer[1]}</button
          >
          <button class="btn" onclick={() => sync.unpair()}>Forget</button>
        </div>
      {/if}
    {/if}
  {:else if s && !brief}
    <p class="muted">
      On the computer, open Settings, turn on Phone and press “Pair a phone”. Then type what it shows here. Both must be
      on the same Wi-Fi or hotspot.
    </p>
    <form onsubmit={submit}>
      <label>
        <span class="label">Address</span>
        <input bind:value={address} inputmode="decimal" placeholder="192.168.1.20" autocomplete="off" />
      </label>
      <label>
        <span class="label">Code</span>
        <input bind:value={code} placeholder="XXXXX-XXXXX" autocomplete="off" autocapitalize="characters" spellcheck="false" />
      </label>
      <button class="btn primary" disabled={!address.trim() || !code.trim() || sync.busy}
        >{sync.busy ? "Pairing…" : "Pair"}</button
      >
    </form>
  {/if}
  {#if sync.error}<p class="note warn" role="alert">{sync.error}</p>{/if}
</section>

<style>
  section {
    padding: 14px 4px 16px;
    border-bottom: 1px solid var(--hairline);
  }
  .brief {
    padding: 4px 2px 10px;
    margin-bottom: 8px;
  }
  .brief:not(:has(*)) {
    display: none;
  }
  /* Beside the notes the button stays quiet, with the time next to it. */
  .brief .btn {
    margin-right: 10px;
  }
  .brief .btn + .muted {
    display: inline;
  }
  h3 {
    margin: 0 0 10px;
  }
  p {
    margin: 8px 0;
    font-size: 13px;
  }
  .muted {
    color: var(--text-muted);
    font-size: 12px;
  }
  .result {
    color: var(--success);
  }
  .note {
    padding-left: 10px;
    border-left: 2px solid var(--hairline-strong);
    user-select: text;
  }
  .warn {
    border-left-color: var(--warning);
  }
  .link {
    color: var(--accent);
    text-align: left;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  input {
    height: 40px;
    padding: 0 10px;
    font-family: var(--font-code);
    font-variant-ligatures: none;
    font-size: 16px;
    color: var(--ink);
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .primary {
    justify-content: center;
    width: 100%;
  }
</style>
