<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api } from "./lib/api";
  import { isPhone, listen } from "./lib/bridge";
  import { app } from "./lib/stores/app.svelte";
  import { sync } from "./lib/stores/sync.svelte";
  import Rail from "./lib/components/Rail.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import TopBar from "./lib/components/TopBar.svelte";
  import StatusBar from "./lib/components/StatusBar.svelte";
  import EmptyState from "./lib/components/EmptyState.svelte";
  import NotebookView from "./lib/components/notebook/NotebookView.svelte";
  import ReviewBench from "./lib/components/review/ReviewBench.svelte";
  import ReviewSession from "./lib/components/review/ReviewSession.svelte";
  import GraphView from "./lib/components/graph/GraphView.svelte";
  import HistoryView from "./lib/components/HistoryView.svelte";
  import { review } from "./lib/stores/review.svelte";
  import { vault } from "./lib/stores/vault.svelte";
  import RightPanel from "./lib/components/panels/RightPanel.svelte";
  import Palette from "./lib/components/Palette.svelte";
  import Dialog from "./lib/components/Dialog.svelte";
  import TemplatePicker from "./lib/components/TemplatePicker.svelte";
  import ExportDialog from "./lib/components/ExportDialog.svelte";
  import QuickTools from "./lib/components/QuickTools.svelte";
  import ContextMenu from "./lib/components/ContextMenu.svelte";
  import { newNotebook } from "./lib/stores/fileops";
  import { addDroppedPaths } from "./lib/stores/attach";
  import Toolbar from "./lib/components/Toolbar.svelte";

  onMount(() => {
    app.watchWidth();
    app.init().then(() => sync.init());

    if (isPhone) {
      // Android's back button; the shell leaves the app when this is false.
      (window as unknown as { __back: () => boolean }).__back = () => app.back();
      // The system may stop the app at any time once it is in the background.
      const save = () => {
        if (document.visibilityState === "hidden") void app.session?.flush();
      };
      document.addEventListener("visibilitychange", save);
      return () => document.removeEventListener("visibilitychange", save);
    }

    // Files dropped from Explorer arrive as paths; copy them into assets/.
    const unDrop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop" && app.session && !app.benchOpen && !app.graphOpen && !review.session) addDroppedPaths(app.session, e.payload.paths);
    });
    // Save first; then Rust hides the window or quits, as set in Settings.
    const unClose = getCurrentWindow().onCloseRequested(async (e) => {
      e.preventDefault();
      await app.session?.flush().catch(() => {});
      await api.closeWindow();
    });
    // "Quit" in the menu of the tray icon.
    const unQuit = listen("quit", async () => {
      await app.session?.flush().catch(() => {});
      await api.quit();
    });
    return () => {
      unDrop.then((f) => f());
      unClose.then((f) => f());
      unQuit.then((f) => f());
    };
  });

  // A notice is gone by itself after a while.
  $effect(() => {
    if (!app.notice) return;
    const t = setTimeout(() => (app.notice = null), 12_000);
    return () => clearTimeout(t);
  });

  // Due cards follow the index: a saved notebook may have new ones.
  $effect(() => {
    void app.indexVersion;
    if (app.indexReady) review.load();
    else review.clear();
  });

  $effect(() => {
    void app.indexVersion;
    if (app.graphOpen && app.indexReady) vault.loadGraph();
  });
  // The history belongs to the vault: ask again when another one opens.
  $effect(() => {
    void app.info?.vaultPath;
    if (app.tree) untrack(() => vault.load());
  });

  function onKey(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || app.windowOpen) return;
    const k = e.key.toLowerCase();
    if (e.shiftKey) {
      if (k !== "f") return;
      app.railView = "search";
      app.sidebarOpen = true;
    } else if (k === "k") app.paletteOpen = !app.paletteOpen;
    else if (k === "b") app.sidebarOpen = !app.sidebarOpen;
    else if (k === "j") app.rightOpen = !app.rightOpen;
    else if (k === "o") app.openVault();
    else if (k === "n" && app.tree) newNotebook();
    else if (k === "s") app.session?.save();
    else if (k === "p" && app.session) app.exportReq = { paths: [app.session.path] };
    else if (k === "e") app.split = !app.split;
    else if (k === ".") app.focusMode = !app.focusMode;
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKey} onfocus={() => review.onFocus()} />

{#snippet problem()}
  {#if app.error}
    <div class="error" role="alert">
      <span class="label">Error</span>
      <span class="msg">{app.error}</span>
      <button class="label" onclick={() => (app.error = null)}>Dismiss</button>
    </div>
  {:else if app.notice}
    {@const n = app.notice}
    <div class="error notice" role="status">
      <span class="msg">{n.text}</span>
      {#if n.run}
        <button
          class="label"
          onclick={() => {
            const { run } = n; // `n` follows app.notice, which is about to go
            app.notice = null;
            void run?.();
          }}>{n.action}</button
        >
      {/if}
      <button class="label" onclick={() => (app.notice = null)}>Dismiss</button>
    </div>
  {/if}
{/snippet}

<div class="app" class:focus={app.focusMode}>
  <div class="body">
    {#if app.narrow}
      {#if !app.pageOpen}<Sidebar />{/if}
    {:else if !app.focusMode}
      <Rail />
      {#if app.sidebarOpen}<Sidebar />{/if}
    {/if}

    <main class="main" class:away={app.narrow && !app.pageOpen}>
      <TopBar />
      {#if app.loading}
        <div class="fill"></div>
      {:else if !app.tree}
        <EmptyState variant="no-vault" />
      {:else if app.benchOpen}
        <ReviewBench />
      {:else if app.graphOpen}
        <GraphView graph={vault.graph} />
      {:else if app.session}
        <!-- The toolbar comes first on the page and CSS puts it on its side, so
             moving it never rebuilds the notebook. -->
        <div class="desk {app.narrow && app.toolbarSide !== 'bottom' ? 'top' : app.toolbarSide}">
          {#if !app.toolbarHidden && !app.focusMode}<Toolbar session={app.session} />{/if}
          <div class="sheet">
            {#key app.session}
              <NotebookView session={app.session} />
            {/key}
          </div>
        </div>
      {:else}
        <EmptyState variant="no-selection" />
      {/if}

      {#if !app.narrow}{@render problem()}{/if}
    </main>
    {#if app.rightOpen && !app.focusMode && app.tree}<RightPanel />{/if}
    {#if app.narrow}{@render problem()}{/if}
  </div>
  {#if app.narrow}
    {#if !app.pageOpen}<Rail tabs />{/if}
  {:else if !app.focusMode}<StatusBar />{/if}
</div>

{#if app.paletteOpen}<Palette />{/if}
<Dialog />
<TemplatePicker />
<ExportDialog />
<HistoryView />
<QuickTools />
<ContextMenu />
{#if review.session}<ReviewSession />{/if}

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .body {
    position: relative;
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
  /* Phone: the page stays alive behind the list, so going back is instant. */
  .main.away {
    display: none;
  }
  .fill {
    flex: 1;
  }
  .desk {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .desk.bottom {
    flex-direction: column-reverse;
  }
  .desk.left {
    flex-direction: row;
  }
  .desk.right {
    flex-direction: row-reverse;
  }
  .sheet {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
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
  .error.notice {
    border-color: var(--hairline-strong);
  }
  .notice button:hover {
    color: var(--accent);
  }
  .error .msg {
    flex: 1;
    font-size: 13px;
    user-select: text;
  }
</style>
