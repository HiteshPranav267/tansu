<script lang="ts">
  // The notebook's tools in one strip. Drag its grip to another side of the
  // notebook, or click the grip for a menu.
  import {
    ArrowDown, ArrowUp, Bold, Calculator, ClipboardPaste, Code, Copy, CopyPlus, FileOutput, GripVertical,
    Heading, Italic, Link, List, ListTodo, Play, Plus, Redo2, Scissors, Sigma, SquareCode, Trash2, Type, Undo2,
  } from "@lucide/svelte";
  import type { Component } from "svelte";
  import type { Side } from "../api";
  import { isPhone } from "../bridge";
  import { formatChange, type Format } from "../editor/format";
  import { takeFocus } from "../focus";
  import { app } from "../stores/app.svelte";
  import { clip } from "../stores/clip.svelte";
  import type { NotebookSession } from "../stores/session.svelte";
  import { TOOLS } from "../tools/index";
  import KindPicker from "./notebook/KindPicker.svelte";

  let { session }: { session: NotebookSession } = $props();

  interface Tool {
    label: string;
    keys?: string;
    icon: Component<{ size?: number; strokeWidth?: number }>;
    off?: boolean;
    run: (e: MouseEvent) => void;
  }

  const cell = $derived(session.current);
  /** A plain Markdown file is one cell: nothing to add or arrange. */
  const many = $derived(session.format === "tansu");
  const writing = $derived(session.activeUid !== null && cell?.cell.kind === "text");

  function format(f: Format) {
    const view = session.activeView;
    if (!view) return;
    session.asOneStep(() => view.dispatch(formatChange(view.state, f), { scrollIntoView: true }));
    view.focus();
  }
  const mark = (label: string, icon: Tool["icon"], f: Format): Tool => ({ label, icon, off: !writing, run: () => format(f) });

  const groups = $derived.by((): { name: string; tools: Tool[] }[] => [
    {
      name: "History",
      tools: [
        { label: "Undo", keys: "Ctrl+Z", icon: Undo2, off: !session.canUndo, run: () => session.undo() },
        { label: "Redo", keys: "Ctrl+Y", icon: Redo2, off: !session.canRedo, run: () => session.redo() },
      ],
    },
    {
      name: "Add",
      tools: [
        { label: "Add text cell", icon: Type, off: !many, run: () => session.insert(session.insertAt, "") },
        { label: "Add Python cell", icon: SquareCode, off: !many, run: () => session.insert(session.insertAt, "python") },
        { label: "Add any cell…", icon: Plus, off: !many, run: openPicker },
      ],
    },
    {
      name: "Cell",
      tools: [
        {
          label: "Cut cell",
          icon: Scissors,
          off: !cell,
          run: () => {
            clip.put(cell!.cell);
            session.remove(cell!.uid);
          },
        },
        { label: "Copy cell", icon: Copy, off: !cell, run: () => clip.put(cell!.cell) },
        { label: "Paste cell", icon: ClipboardPaste, off: !clip.cell || !many, run: () => session.addCopy(clip.cell!) },
        { label: "Duplicate cell", keys: "Ctrl+D", icon: CopyPlus, off: !cell || !many, run: () => session.addCopy(cell!.cell) },
        { label: "Move cell up", keys: "Alt+↑", icon: ArrowUp, off: !cell || !many, run: () => session.move(cell!.uid, -1) },
        { label: "Move cell down", keys: "Alt+↓", icon: ArrowDown, off: !cell || !many, run: () => session.move(cell!.uid, 1) },
        { label: "Delete cell", keys: "Del", icon: Trash2, off: !cell, run: () => session.remove(cell!.uid) },
      ],
    },
    {
      name: "Text",
      tools: [
        mark("Heading", Heading, "heading"),
        mark("Bold", Bold, "bold"),
        mark("Italic", Italic, "italic"),
        mark("Inline code", Code, "code"),
        mark("Maths", Sigma, "math"),
        mark("List", List, "list"),
        mark("Task", ListTodo, "task"),
        mark("Link to a notebook", Link, "link"),
      ],
    },
    {
      name: "Tools",
      tools: [
        ...(isPhone
          ? []
          : [
              {
                label: "Run cell",
                keys: "Ctrl+Enter",
                icon: Play,
                off: cell?.cell.kind !== "code" || !many,
                run: () => void session.runFrom(cell!.uid, false),
              },
            ]),
        { label: "Calculators", icon: Calculator, run: () => void (app.quickTool = TOOLS[0].id) },
        ...(isPhone
          ? []
          : [{ label: "Export", keys: "Ctrl+P", icon: FileOutput, run: () => void (app.exportReq = { paths: [session.path] }) }]),
      ],
    },
  ]);

  // ---- "Add any cell" ------------------------------------------------------

  const side = $derived<Side>(app.narrow && app.toolbarSide !== "bottom" ? "top" : app.toolbarSide);
  const upright = $derived(side === "left" || side === "right");
  let picker = $state<string | null>(null); // its place, as CSS

  function openPicker(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const left = `left: max(8px, min(${r.left}px, 100vw - 566px))`;
    const top = `top: max(8px, min(${r.top}px, 100vh - 440px))`;
    picker = {
      top: `${left}; top: ${r.bottom + 6}px`,
      bottom: `${left}; bottom: calc(100vh - ${r.top - 6}px)`,
      left: `${top}; left: ${r.right + 6}px`,
      right: `${top}; right: calc(100vw - ${r.left - 6}px)`,
    }[side];
  }

  /** Put an element directly on the page: inside the main area, `fixed` would not mean the window. */
  function onBody(node: HTMLElement) {
    document.body.append(node);
    const field = node.querySelector("input");
    if (field) takeFocus(field); // moving it lost the focus
    return { destroy: () => node.remove() };
  }

  // ---- moving the toolbar --------------------------------------------------

  let bar: HTMLElement;
  let target = $state<Side | null>(null); // where it would land while dragging
  let from: { x: number; y: number } | null = null;
  let dragged = false;

  function onDown(e: PointerEvent) {
    if (e.button !== 0) return;
    from = { x: e.clientX, y: e.clientY };
    dragged = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (!from || (!dragged && Math.hypot(e.clientX - from.x, e.clientY - from.y) < 6)) return;
    dragged = true;
    target = nearest(e.clientX, e.clientY);
  }
  function onUp() {
    if (target && target !== side) app.setToolbar(target);
    from = target = null;
  }
  function onCancel() {
    from = target = null;
  }

  /** The side closest to the pointer, measured as a share of the width or height. */
  function nearest(x: number, y: number): Side {
    const r = bar.parentElement!.getBoundingClientRect();
    const [h, v] = [(x - r.left) / r.width, (y - r.top) / r.height];
    const far: [Side, number][] = [
      ["top", v],
      ["bottom", 1 - v],
      ...(app.narrow ? [] : ([["left", h], ["right", 1 - h]] as [Side, number][])),
    ];
    return far.sort((a, b) => a[1] - b[1])[0][0];
  }

  function onGrip(e: MouseEvent) {
    if (dragged) return void (dragged = false); // the click that ends a drag
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const sides: Side[] = app.narrow ? ["top", "bottom"] : ["top", "bottom", "left", "right"];
    app.menu = {
      x: r.left,
      y: r.bottom + 4,
      items: [
        ...sides.filter((s) => s !== side).map((s) => ({ label: `Move to the ${s}`, run: () => app.setToolbar(s) })),
        {
          label: "Hide toolbar",
          run: () => {
            app.setToolbar(null);
            app.notice = { text: "Toolbar hidden. Settings brings it back.", action: "Undo", run: () => app.setToolbar(app.toolbarSide) };
          },
        },
      ],
    };
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && target && onCancel()} />

<div class="bar {side}" class:upright class:moving={target} role="toolbar" aria-label="Notebook tools" aria-orientation={upright ? "vertical" : "horizontal"} bind:this={bar}>
  <button
    class="grip"
    title="Drag to another side, or click for a menu"
    aria-label="Move or hide the toolbar"
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    onpointercancel={onCancel}
    onclick={onGrip}
  >
    <GripVertical size={14} strokeWidth={1.5} />
  </button>
  {#each groups as g (g.name)}
    <div class="group" role="group" aria-label={g.name}>
      {#each g.tools as t (t.label)}
        <!-- Keep the editor's focus, so its cursor and selection stay. -->
        <button
          title={t.keys && !isPhone ? `${t.label} (${t.keys})` : t.label}
          aria-label={t.label}
          disabled={t.off}
          onmousedown={(e) => e.preventDefault()}
          onclick={t.run}
        >
          <t.icon size={15} strokeWidth={1.5} />
        </button>
      {/each}
    </div>
  {/each}
</div>

{#if target}<div class="landing {target}" aria-hidden="true"></div>{/if}

{#if picker}
  <div use:onBody>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="catch" onclick={() => (picker = null)}></div>
    <div class="pop" style={picker}>
      <KindPicker
        pick={(lang) => {
          picker = null;
          session.insert(session.insertAt, lang);
        }}
        close={() => (picker = null)}
      />
    </div>
  </div>
{/if}

<style>
  .bar {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding: 3px 6px;
    background: var(--paper);
    transition: opacity var(--dur-fast) var(--ease);
  }
  .bar.top {
    border-bottom: 1px solid var(--hairline);
  }
  .bar.bottom {
    border-top: 1px solid var(--hairline);
  }
  .bar.left {
    border-right: 1px solid var(--hairline);
  }
  .bar.right {
    border-left: 1px solid var(--hairline);
  }
  .bar.upright {
    flex-flow: column nowrap;
    padding: 6px 3px;
    overflow: hidden auto;
    scrollbar-width: none;
  }
  .bar.moving {
    opacity: 0.5;
  }

  .group {
    display: flex;
    gap: 1px;
    padding: 0 5px;
    border-left: 1px solid var(--hairline);
  }
  .upright .group {
    flex-direction: column;
    padding: 5px 0;
    border-left: 0;
    border-top: 1px solid var(--hairline);
  }

  button {
    flex: none;
    width: 28px;
    height: 26px;
    display: grid;
    place-items: center;
    color: var(--ink);
    border-radius: var(--radius);
  }
  button:hover:not(:disabled) {
    color: var(--accent);
    background: var(--surface-inset);
  }
  button:disabled {
    color: var(--hairline-strong);
    cursor: default;
  }
  .grip {
    width: 20px;
    color: var(--text-muted);
    cursor: grab;
    touch-action: none; /* a drag, not a scroll */
  }
  .moving .grip {
    cursor: grabbing;
  }
  .upright .grip {
    width: 28px;
    height: 20px;
  }
  .upright .grip :global(svg) {
    transform: rotate(90deg);
  }

  /* Where the toolbar will land. */
  .landing {
    position: absolute;
    z-index: 8;
    background: var(--accent-soft);
    border: 1px solid var(--accent);
    opacity: 0.8;
    pointer-events: none;
  }
  .landing.top,
  .landing.bottom {
    left: 0;
    right: 0;
    height: 34px;
  }
  .landing.left,
  .landing.right {
    top: 0;
    bottom: 0;
    width: 36px;
  }
  .landing.top {
    top: 0;
  }
  .landing.bottom {
    bottom: 0;
  }
  .landing.left {
    left: 0;
  }
  .landing.right {
    right: 0;
  }

  .catch {
    position: fixed;
    inset: 0;
    z-index: 30;
  }
  .pop {
    position: fixed;
    z-index: 31;
  }
</style>
