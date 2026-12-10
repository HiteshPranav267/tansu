<script lang="ts">
  // Left rail: one icon per view. The active view gets an accent edge marker.
  import { FolderTree, Search, ListChecks, Layers, Network, Settings } from "@lucide/svelte";
  import { app, type RailView } from "../stores/app.svelte";
  import mark from "../assets/mark.svg";

  const items: { view: RailView; label: string; icon: typeof Search }[] = [
    { view: "vault", label: "Vault", icon: FolderTree },
    { view: "search", label: "Search", icon: Search },
    { view: "tasks", label: "Tasks", icon: ListChecks },
    { view: "review", label: "Review", icon: Layers },
    { view: "graph", label: "Graph", icon: Network },
  ];
</script>

<nav class="rail" aria-label="Views">
  <div class="seal" title="Tansu" style="--mark: url({mark})"></div>

  {#each items as item (item.view)}
    {@const Icon = item.icon}
    <button
      class="item"
      class:active={app.railView === item.view && app.sidebarOpen}
      title={item.label}
      aria-label={item.label}
      onclick={() => app.showRail(item.view)}
    >
      <Icon size={18} strokeWidth={1.5} />
    </button>
  {/each}

  <div class="spacer"></div>

  <button
    class="item"
    class:active={app.railView === "settings" && app.sidebarOpen}
    title="Settings"
    aria-label="Settings"
    onclick={() => app.showRail("settings")}
  >
    <Settings size={18} strokeWidth={1.5} />
  </button>
</nav>

<style>
  .rail {
    width: var(--rail-w);
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 8px 0;
    gap: 2px;
    border-right: 1px solid var(--hairline);
    background: var(--paper);
  }

  /* The small red 箪 seal, drawn with a CSS mask so its colour follows the theme. */
  .seal {
    width: 26px;
    height: 26px;
    margin: 2px 0 12px;
    border-radius: var(--radius);
    background: var(--accent);
    position: relative;
  }
  .seal::after {
    content: "";
    position: absolute;
    inset: 4px;
    background: var(--accent-ink);
    mask: var(--mark) center / contain no-repeat;
  }

  .item {
    position: relative;
    width: var(--rail-w);
    height: 40px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    transition: color var(--dur-fast) var(--ease);
  }
  .item:hover {
    color: var(--ink);
  }
  .item.active {
    color: var(--accent);
  }
  /* Edge marker: a thin accent bar on the left of the active icon. */
  .item.active::before {
    content: "";
    position: absolute;
    left: 0;
    top: 10px;
    bottom: 10px;
    width: 2px;
    background: var(--accent);
  }

  .spacer {
    flex: 1;
  }
</style>
