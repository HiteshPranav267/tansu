<script lang="ts">
  import { ChevronLeft, PanelLeft, PanelRight, Search } from "@lucide/svelte";
  import { app } from "../stores/app.svelte";
  import { vault } from "../stores/vault.svelte";

  const kernelText = $derived.by(() => {
    const ks = app.session ? Object.values(app.session.runs.kernels) : [];
    return ks.length ? ks.map((k) => `${k.engine} ${k.state}`).join(", ") : "—";
  });

  // VAULT / WORKSPACE / FOLDER / NOTEBOOK, from the selected notebook's path.
  const crumbs = $derived.by(() => {
    if (!app.tree) return [];
    if (app.benchOpen) return ["Vault", "Review"];
    if (app.graphOpen) return ["Vault", "Graph"];
    const parts = app.selectedPath
      ? app.selectedPath.split("/")
      : app.activeWorkspace
        ? [app.activeWorkspace]
        : [];
    const last = parts.length - 1;
    if (last >= 0) parts[last] = parts[last].replace(/\.tansu$|\.md$/i, "");
    return ["Vault", ...parts];
  });
</script>

<header class="topbar" class:narrow={app.narrow}>
  {#key app.session?.savePulse}
    {#if app.session && app.session.savePulse > 0}<span class="stroke" aria-hidden="true"></span>{/if}
  {/key}
  {#if app.narrow}
    <button class="icon" aria-label="Back" onclick={() => app.back()}><ChevronLeft size={20} strokeWidth={1.5} /></button>
  {:else}
    <button
      class="icon"
      title="Toggle sidebar (Ctrl+B)"
      aria-label="Toggle sidebar"
      onclick={() => (app.sidebarOpen = !app.sidebarOpen)}
    >
      <PanelLeft size={16} strokeWidth={1.5} />
    </button>
  {/if}

  <nav class="crumbs label" aria-label="Breadcrumb">
    {#each crumbs as c, i (i)}
      {#if i > 0}<span class="sep">/</span>{/if}
      <span class:current={i === crumbs.length - 1}>{c}</span>
    {/each}
  </nav>

  <button class="palette" onclick={() => (app.paletteOpen = true)} title="Command palette (Ctrl+K)">
    <Search size={13} strokeWidth={1.5} />
    <kbd>Ctrl K</kbd>
    <span>Search or run command…</span>
  </button>

  <div class="status label">
    <span title="Kernels for this notebook">Kernel {kernelText}</span>
    {#if vault.history?.on}
      <button class="git label" title="Earlier versions of this notebook" disabled={!app.session} onclick={() => (app.historyOpen = true)}
        >Git {vault.history.commits}</button
      >
    {:else}
      <span title="Vault history is off (Settings)">Git —</span>
    {/if}
    {#if !app.narrow || (app.session && !app.benchOpen && !app.graphOpen)}
    <button
      class="icon"
      class:on={app.rightOpen}
      title="Outline and backlinks (Ctrl+J)"
      aria-label="Toggle right panel"
      onclick={() => (app.rightOpen = !app.rightOpen)}
    >
      <PanelRight size={16} strokeWidth={1.5} />
    </button>
    {/if}
  </div>
</header>

<style>
  .topbar {
    position: relative;
    height: var(--topbar-h);
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    padding: 0 12px 0 6px;
    border-bottom: 1px solid var(--hairline);
    background: var(--paper);
    flex: none;
  }

  /* Save: a thin red line drawn along the top bar, like a brush stroke. */
  .stroke {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 1.5px;
    width: 100%;
    background: var(--accent);
    transform-origin: left;
    animation: stroke 700ms var(--ease) forwards;
    pointer-events: none;
  }
  @keyframes stroke {
    0% {
      transform: scaleX(0);
      opacity: 1;
    }
    55% {
      transform: scaleX(1);
      opacity: 1;
    }
    100% {
      transform: scaleX(1);
      opacity: 0;
    }
  }

  .icon {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border-radius: var(--radius);
  }
  .icon:hover {
    color: var(--ink);
  }
  .icon.on {
    color: var(--accent);
  }

  .git:not(:disabled):hover {
    color: var(--accent);
  }

  .crumbs {
    display: flex;
    gap: 8px;
    font-variant-ligatures: none;
    white-space: nowrap;
    overflow: hidden;
  }
  .crumbs span {
    overflow: hidden;
    text-overflow: ellipsis;
    flex-shrink: 1;
    min-width: 3ch;
  }
  .crumbs .sep {
    flex-shrink: 0;
    min-width: auto;
  }
  /* Earlier segments give way first; the notebook name keeps its space. */
  .crumbs .current {
    color: var(--ink);
    flex-shrink: 0;
    max-width: 70%;
  }
  .sep {
    color: var(--muted);
  }

  .palette {
    width: min(380px, 34cqi); /* cqi: % of the main area's width, not the window's */
    height: 26px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text-muted);
    font-size: 12px;
    transition: border-color var(--dur-fast) var(--ease);
  }
  .palette:hover {
    border-color: var(--hairline-strong);
  }
  kbd {
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    padding: 1px 5px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }

  /* Narrow main area (both side panels open): drop the placeholders first. */
  @container main (max-width: 860px) {
    .topbar {
      grid-template-columns: auto minmax(0, 1fr) auto auto;
    }
    .status span,
    kbd {
      display: none;
    }
  }

  .narrow {
    height: 46px;
    gap: 4px;
  }
  .narrow .icon {
    width: 40px;
    height: 40px;
  }
  .narrow .palette {
    width: 40px;
    height: 40px;
    justify-content: center;
    padding: 0;
    border: 0;
    background: none;
  }
  .narrow .palette span,
  .narrow .git,
  .narrow .crumbs span:not(.current) {
    display: none;
  }
  .narrow .crumbs .current {
    max-width: 100%;
  }

  .status {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 16px;
    white-space: nowrap;
  }
</style>
