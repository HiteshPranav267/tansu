<script lang="ts">
  // Settings: the vault's version history and password-locked workspaces.
  import { LockKeyhole, LockKeyholeOpen } from "@lucide/svelte";
  import { isPhone } from "../../bridge";
  import { app } from "../../stores/app.svelte";
  import { vault } from "../../stores/vault.svelte";
  import { restoreDeleted } from "../../stores/fileops";

  const h = $derived(vault.history);
  const when = (iso: string) =>
    new Date(iso).toLocaleString("en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" });
</script>

{#if !isPhone}
<section>
  <h3 class="label">History</h3>
  {#if !h}
    <p class="muted">Checking…</p>
  {:else if !h.git}
    <p class="muted">Keeping a version history needs git. Install it from git-scm.com, then reopen Tansu.</p>
  {:else if h.on}
    <p class="muted">
      {h.commits}
      {h.commits === 1 ? "version" : "versions"}{#if h.last}, newest {when(h.last)}{/if}. A new one is kept every ten
      minutes when something changed, and when you close the app.
    </p>
    <div class="actions">
      <button class="btn" disabled={vault.busy === "history"} onclick={() => vault.commit()}>Keep one now</button>
      <button class="btn" disabled={vault.busy === "history"} onclick={() => vault.setHistory(false)}>Turn off</button>
    </div>
  {:else}
    <p class="muted">
      Keeps every version of your notebooks in a git repository inside the vault, on this computer only. Cell outputs
      are left out.
    </p>
    <button class="btn" disabled={vault.busy === "history"} onclick={() => vault.askHistory()}>Turn on</button>
  {/if}
</section>
{/if}

<section>
  <h3 class="label">Trash</h3>
  <p class="muted">Deleted notebooks and folders stay in <code>.tansu/trash</code> inside the vault until you empty it.</p>
  <button class="btn" onclick={restoreDeleted}>Restore deleted…</button>
</section>

{#if !isPhone || app.tree?.protected.length}
<section>
  <h3 class="label">Passwords</h3>
  <p class="muted">
    A locked workspace is encrypted on disk. While it is unlocked its notes are normal files, so lock it again when you
    are done.{#if isPhone}&nbsp;Passwords are set and removed on the computer.{/if}
  </p>
  {#each app.tree?.workspaces ?? [] as ws (ws.name)}
    {@const on = app.tree?.protected.includes(ws.name)}
    {#if on || !isPhone}
    <div class="ws">
      <LockKeyholeOpen size={14} strokeWidth={1.5} />
      <span class="name">{ws.name}</span>
      {#if on && !isPhone}<button onclick={() => vault.removePassword(ws.name)}>Remove</button>{/if}
      <button disabled={!!vault.busy} onclick={() => vault.lock(ws.name)}>{on ? "Lock" : "Set password"}</button>
    </div>
    {/if}
  {/each}
  {#each app.tree?.locked ?? [] as name (name)}
    <div class="ws">
      <LockKeyhole size={14} strokeWidth={1.5} />
      <span class="name">{name}</span>
      <button
        onclick={() => {
          app.activeWorkspace = name;
          app.railView = "vault";
        }}>Unlock</button
      >
    </div>
  {/each}
</section>
{/if}

<style>
  section {
    padding: 14px 4px 16px;
    border-top: 1px solid var(--hairline);
  }
  h3 {
    margin: 0 0 10px;
  }
  .muted {
    margin: 0 0 10px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .btn {
    padding: 0 10px;
  }
  .ws {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    font-size: 13px;
  }
  .ws :global(svg) {
    flex: none;
    color: var(--text-muted);
  }
  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ws button {
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .ws button:hover {
    color: var(--accent);
  }
</style>
