<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { app } from "./lib/stores/app.svelte";
  import Rail from "./lib/components/Rail.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import TopBar from "./lib/components/TopBar.svelte";
  import StatusBar from "./lib/components/StatusBar.svelte";
  import EmptyState from "./lib/components/EmptyState.svelte";
  import NotebookView from "./lib/components/notebook/NotebookView.svelte";

  onMount(() => {
    app.init();

    // Files dropped from Explorer arrive as paths; copy them into assets/.
    const unDrop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop" && app.session) app.session.addDroppedPaths(e.payload.paths);
    });
    // Save before the window closes. Tauri closes it once this handler returns.
    const unClose = getCurrentWindow().onCloseRequested(async () => {
      await app.session?.flush();
    });
    return () => {
      unDrop.then((f) => f());
      unClose.then((f) => f());
    };
  });

  function onKey(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || e.shiftKey) return;
    const k = e.key.toLowerCase();
    if (k === "b") app.sidebarOpen = !app.sidebarOpen;
    else if (k === "o") app.openVault();
    else if (k === "k") app.showRail("search");
    else if (k === "s") app.session?.save();
    else if (k === "e") app.split = !app.split;
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <div class="body">
    <Rail />
    {#if app.sidebarOpen}<Sidebar />{/if}

    <main class="main">
      <TopBar />
      {#if app.loading}
        <div class="fill"></div>
      {:else if !app.tree}
        <EmptyState variant="no-vault" />
      {:else if app.session}
        {#key app.session}
          <NotebookView session={app.session} />
        {/key}
      {:else}
        <EmptyState variant="no-selection" />
      {/if}

      {#if app.error}
        <div class="error" role="alert">
          <span class="label">Error</span>
          <span class="msg">{app.error}</span>
          <button class="label" onclick={() => (app.error = null)}>Dismiss</button>
        </div>
      {/if}
    </main>
  </div>
  <StatusBar />
</div>

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .main {
    position: relative;
    container: main / inline-size;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .fill {
    flex: 1;
  }

  .error {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    background: var(--surface);
    border: 1px solid var(--error);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
  }
  .error .label:first-child {
    color: var(--error);
  }
  .error .msg {
    flex: 1;
    font-size: 13px;
    user-select: text;
  }
</style>
