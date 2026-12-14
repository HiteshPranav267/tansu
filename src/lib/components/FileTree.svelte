<script lang="ts">
  // The vault tree, drawn like a schematic: vertical traces, horizontal stubs,
  // and a solder "junction dot" wherever a branch leaves a trace.
  //
  // Svelte 5 note: `$props()` declares the inputs this component receives.
  // A component can render itself recursively by importing its own file.
  import { ChevronRight, Ellipsis, NotebookText, FileText } from "@lucide/svelte";
  import { isPhone } from "../bridge";
  import type { TreeNode } from "../api";
  import { app } from "../stores/app.svelte";
  import { subjectColour } from "../tree";
  import { vault } from "../stores/vault.svelte";
  import FileTree from "./FileTree.svelte";
  import { deleteItem, moveItem, newFolder, newNotebook, renameItem } from "../stores/fileops";

  let { nodes, depth = 0 }: { nodes: TreeNode[]; depth?: number } = $props();

  /** Every notebook under a folder, in tree order (for "Export folder"). */
  function notebooksIn(n: TreeNode): string[] {
    return n.kind === "folder" ? n.children.flatMap(notebooksIn) : [n.path];
  }

  // Right-click: the actions for this row.
  function menu(e: MouseEvent, node: TreeNode) {
    e.preventDefault();
    const all =
      node.kind === "folder"
        ? [
            { label: "New notebook here", run: () => newNotebook(node.path) },
            { label: "New folder here", run: () => newFolder(node.path) },
            { label: "Rename…", run: () => renameItem(node.path) },
            { label: "Move to…", run: () => moveItem(node.path) },
            {
              label: "Export folder…",
              run: () => {
                const paths = notebooksIn(node);
                if (paths.length) app.exportReq = { paths, title: node.name };
                else app.error = `${node.name} has no notebooks to export.`;
              },
            },
            { label: "Delete…", run: () => deleteItem(node.path) },
          ]
        : [
            { label: "Open", run: () => app.selectNotebook(node.path) },
            { label: "Rename…", run: () => renameItem(node.path) },
            { label: "Move to…", run: () => moveItem(node.path) },
            { label: "Export…", run: () => void (app.exportReq = { paths: [node.path] }) },
            { label: "Export as Jupyter…", run: () => vault.exportJupyter(node.path) },
            { label: "Delete…", run: () => deleteItem(node.path) },
          ];
    // Exports need the programs and file dialogs of a computer.
    const items = isPhone ? all.filter((i) => !i.label.startsWith("Export")) : all;
    app.menu = { x: e.clientX, y: e.clientY, items };
  }

  function onKey(e: KeyboardEvent, node: TreeNode) {
    if (e.key === "Delete") deleteItem(node.path);
    else if (e.key === "F2") renameItem(node.path);
    else return;
    e.preventDefault();
  }
</script>

<ul class="tree" class:root={depth === 0}>
  {#each nodes as node, i (node.path)}
    <li class:last={i === nodes.length - 1}>
      {#if node.kind === "folder"}
        {@const open = app.expanded.has(node.path)}
        <button
          class="row folder"
          aria-expanded={open}
          onclick={() => app.toggleFolder(node.path)}
          onkeydown={(e) => onKey(e, node)}
          oncontextmenu={(e) => menu(e, node)}
        >
          <span class="chev" class:open><ChevronRight size={12} strokeWidth={1.5} /></span>
          {#if depth === 0}
            <span class="wire" style="background: var(--subject-{subjectColour(node.name)})"></span>
          {/if}
          <span class="name">{node.name}</span>
        </button>
        {#if open && node.children.length > 0}
          <FileTree nodes={node.children} depth={depth + 1} />
        {/if}
      {:else}
        <button
          class="row notebook"
          class:selected={app.selectedPath === node.path}
          onclick={() => app.selectNotebook(node.path)}
          onkeydown={(e) => onKey(e, node)}
          oncontextmenu={(e) => menu(e, node)}
          title={node.path}
        >
          {#if node.format === "tansu"}
            <NotebookText size={14} strokeWidth={1.5} />
          {:else}
            <FileText size={14} strokeWidth={1.5} />
          {/if}
          <span class="name">{node.name}</span>
          {#if node.format === "markdown" && !isPhone}<span class="ext">MD</span>{/if}
        </button>
      {/if}
      {#if isPhone}
        <button class="more" aria-label="Actions for {node.name}" onclick={(e) => menu(e, node)}>
          <Ellipsis size={16} strokeWidth={1.5} />
        </button>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .tree {
    list-style: none;
    margin: 0;
    padding: 0 0 0 14px;
  }
  .tree.root {
    padding-left: 4px;
  }

  li {
    position: relative;
  }

  /* Trace lines for nested levels (the root level has none). */
  .tree:not(.root) > li::before {
    /* vertical trace, full height for middle children */
    content: "";
    position: absolute;
    left: -8px;
    top: 0;
    bottom: 0;
    border-left: 1px solid var(--trace);
  }
  .tree:not(.root) > li.last::before {
    /* the last child's trace stops at its own row: a corner, not a T */
    bottom: auto;
    height: 14px;
  }
  .tree:not(.root) > li > .row::before {
    /* horizontal stub into the row */
    content: "";
    position: absolute;
    left: -8px;
    top: 14px;
    width: 7px;
    border-top: 1px solid var(--trace);
  }
  .tree:not(.root) > li:not(.last) > .row::after {
    /* junction dot where the stub meets a continuing trace */
    content: "";
    position: absolute;
    left: -10px;
    top: 12px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--trace);
  }

  .row {
    position: relative;
    width: 100%;
    height: 28px;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 8px 0 4px;
    border-radius: var(--radius);
    text-align: left;
    color: var(--ink);
    font-size: 13px;
  }
  .row:hover {
    background: var(--surface-inset);
  }
  /* Touch screens have no right click. */
  .more {
    position: absolute;
    top: 0;
    right: 0;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }
  .row :global(svg) {
    flex: none;
    color: var(--text-muted);
  }

  .folder .name {
    font-family: var(--font-ui);
    font-size: var(--label-size);
    font-weight: 500;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
  }

  .chev {
    display: inline-grid;
    transition: transform var(--dur-fast) var(--ease);
  }
  .chev.open {
    transform: rotate(90deg);
  }

  .wire {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex: none;
  }

  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .notebook.selected {
    background: var(--accent-soft);
  }
  .notebook.selected :global(svg) {
    color: var(--accent);
  }

  .ext {
    margin-left: auto;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    color: var(--text-muted);
  }
</style>
