<script lang="ts">
  // Settings on the computer: let a phone sync over the local network.
  import { Smartphone } from "@lucide/svelte";
  import { app } from "../../stores/app.svelte";
  import { sync } from "../../stores/sync.svelte";

  const d = $derived(sync.desk);
  const when = (iso: string) =>
    new Date(iso).toLocaleString("en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" });
</script>

<section>
  <h3 class="label">Phone</h3>
  {#if d?.on}
    <p class="muted">
      Phones you paired can sync with this vault while Tansu is open and both are on the same network. Everything sent
      is encrypted.
    </p>
    {#if sync.code}
      <div class="pair">
        <span class="label">Address</span><b>{d.address ?? "no network"}</b>
        <span class="label">Code</span><b class="code">{sync.code}</b>
      </div>
      <p class="muted">Type both on the phone, in Settings. The code works once, for five minutes.</p>
    {/if}
    {#each d.phones as p (p.id)}
      <div class="row">
        <Smartphone size={14} strokeWidth={1.5} />
        <span class="name" title="Paired with {p.vault}">
          {p.name}
          <small>{p.lastSync ? `synced ${when(p.lastSync)}` : "not synced yet"}</small>
        </span>
        <button onclick={() => sync.forget(p.id, p.name)}>Remove</button>
      </div>
    {/each}
    <div class="actions">
      <button class="btn" disabled={sync.busy || !app.tree} onclick={() => sync.newCode()}
        >{sync.code ? "New code" : "Pair a phone"}</button
      >
      <button class="btn" disabled={sync.busy} onclick={() => sync.setOn(false)}>Turn off</button>
    </div>
  {:else}
    <p class="muted">
      Keep a copy of this vault on your phone and sync the two over your own Wi-Fi. Windows will ask whether Tansu may
      use private networks.
    </p>
    <button class="btn" disabled={sync.busy || !d} onclick={() => sync.setOn(true)}>Turn on</button>
  {/if}
  {#if sync.error}<p class="error" role="alert">{sync.error}</p>{/if}
</section>

<style>
  section {
    padding: 14px 4px 16px;
    border-top: 1px solid var(--hairline);
  }
  h3 {
    margin: 0 0 10px;
  }
  .muted,
  .error {
    margin: 0 0 10px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .error {
    margin: 10px 0 0;
    color: var(--error);
    user-select: text;
  }
  .pair {
    display: grid;
    grid-template-columns: max-content 1fr;
    align-items: baseline;
    gap: 4px 12px;
    margin-bottom: 10px;
    padding: 10px 12px;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  .pair b {
    font-family: var(--font-code);
    font-variant-ligatures: none;
    font-weight: 500;
    font-size: 14px;
    user-select: text;
  }
  .pair .code {
    font-size: 16px;
    white-space: nowrap;
    color: var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    margin-bottom: 6px;
    font-size: 13px;
  }
  .row :global(svg) {
    flex: none;
    color: var(--text-muted);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    display: block;
    color: var(--text-muted);
  }
  .row button {
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .row button:hover {
    color: var(--accent);
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .btn {
    padding: 0 10px;
  }
</style>
