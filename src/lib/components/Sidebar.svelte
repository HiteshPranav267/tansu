<script lang="ts">
  // Sidebar: shows the panel for the active rail view.
  import { FolderOpen, FilePlus, FolderPlus, LockKeyhole } from "@lucide/svelte";
  import { newFolder, newNotebook } from "../stores/fileops";
  import SearchPanel from "./panels/SearchPanel.svelte";
  import ReviewPanel from "./panels/ReviewPanel.svelte";
  import TasksPanel from "./panels/TasksPanel.svelte";
  import { app } from "../stores/app.svelte";
  import { vault } from "../stores/vault.svelte";
  import GraphPanel from "./panels/GraphPanel.svelte";
  import UnlockForm from "./UnlockForm.svelte";
  import { isPhone } from "../bridge";
  import SyncPanel from "./panels/SyncPanel.svelte";
  import FileTree from "./FileTree.svelte";
  import SettingsPanel from "./SettingsPanel.svelte";

  // `$derived` recomputes automatically whenever the values it reads change.
  const workspace = $derived(app.tree?.workspaces.find((w) => w.name === app.activeWorkspace));
</script>

<aside class="sidebar">
  {#if app.railView === "vault"}
    <header class="head">
      <span class="label">Vault</span>
      {#if app.tree}
        <span class="actions">
          <button title="New notebook (Ctrl+N)" aria-label="New notebook" onclick={() => newNotebook(app.activeWorkspace)}>
            <FilePlus size={15} strokeWidth={1.5} />
          </button>
          <button title="New folder" aria-label="New folder" onclick={() => newFolder(app.activeWorkspace)}>
            <FolderPlus size={15} strokeWidth={1.5} />
          </button>
        </span>
      {/if}
    </header>

    {#if app.tree}
      <div class="switcher" class:none={!app.tree.workspaces.length && !app.tree.locked.length} role="tablist" aria-label="Workspaces">
        {#each app.tree.workspaces as ws (ws.path)}
          <button
            role="tab"
            aria-selected={ws.name === app.activeWorkspace}
            class:active={ws.name === app.activeWorkspace}
            onclick={() => (app.activeWorkspace = ws.name)}
          >
            {ws.name}
          </button>
        {/each}
        {#each app.tree.locked as name (name)}
          <button
            role="tab"
            aria-selected={name === app.activeWorkspace}
            class:active={name === app.activeWorkspace}
            title="{name} (locked)"
            onclick={() => (app.activeWorkspace = name)}
          >
            <LockKeyhole size={10} strokeWidth={1.75} /> {name}
          </button>
        {/each}
      </div>

      <div class="scroll">
        {#if isPhone}<SyncPanel brief />{/if}
        {#if workspace && workspace.children.length > 0}
          <FileTree nodes={workspace.children} />
        {:else if app.activeWorkspace && app.tree.locked.includes(app.activeWorkspace)}
          {#key app.activeWorkspace}<UnlockForm name={app.activeWorkspace} />{/key}
        {:else if workspace}
          <p class="hint">This workspace is empty.</p>
        {:else}
          <p class="hint">
            {#if isPhone}No notes here yet. Pair with your computer in Settings to bring them over, or make a workspace
              with the folder button above.
            {:else}No workspaces yet. Top-level folders in the vault become workspaces.{/if}
          </p>
        {/if}
      </div>
    {:else}
      <div class="scroll">
        <p class="hint">No vault open.</p>
        <button class="btn" onclick={() => app.openVault()}>
          <FolderOpen size={14} strokeWidth={1.5} /> Open vault
        </button>
      </div>
    {/if}
  {:else if app.railView === "search"}
    <header class="head"><span class="label">Search</span></header>
    <div class="scroll"><SearchPanel /></div>
  {:else if app.railView === "tasks"}
    <header class="head"><span class="label">Tasks</span></header>
    <div class="scroll"><TasksPanel /></div>
  {:else if app.railView === "review"}
    <header class="head"><span class="label">Review</span></header>
    <div class="scroll"><ReviewPanel /></div>
  {:else if app.railView === "settings"}
    <header class="head"><span class="label">Settings</span></header>
    <div class="scroll"><SettingsPanel /></div>
  {:else}
    <header class="head"><span class="label">Graph</span></header>
    <div class="scroll"><GraphPanel graph={vault.graph} /></div>
  {/if}
</aside>

<style>
  .sidebar {
    width: var(--sidebar-w);
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--hairline);
    background: var(--paper);
    min-height: 0;
  }

  .head {
    height: var(--topbar-h);
    display: flex;
    align-items: center;
    padding: 0 14px;
    border-bottom: 1px solid var(--hairline);
    flex: none;
  }

  .actions {
    margin-left: auto;
    display: flex;
    gap: 2px;
  }
  .actions button {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border-radius: var(--radius);
  }
  .actions button:hover {
    color: var(--accent);
  }

  .switcher {
    display: flex;
    margin: 10px 10px 4px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    flex: none;
  }
  .switcher.none {
    display: none;
  }
  .switcher button {
    flex: 1;
    height: 26px;
    font-family: var(--font-ui);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 0 4px;
    transition:
      color var(--dur-fast) var(--ease),
      background var(--dur-fast) var(--ease);
  }
  .switcher button + button {
    border-left: 1px solid var(--hairline);
  }
  .switcher button:hover {
    color: var(--ink);
  }
  .switcher button.active {
    color: var(--accent);
    background: var(--surface);
    box-shadow: inset 0 -1px 0 var(--accent);
  }

  .scroll {
    flex: 1;
    overflow: auto;
    padding: 8px 10px 16px;
    min-height: 0;
  }

  .hint {
    color: var(--text-muted);
    font-size: 13px;
    margin: 6px 4px 12px;
  }
</style>
