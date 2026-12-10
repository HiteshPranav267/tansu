<script lang="ts">
  // Phase 0: a read-only look at a notebook's raw file.
  // The real editor (cells, live preview) replaces this in Phase 1.
  import type { NotebookSource } from "../api";
  import { app } from "../stores/app.svelte";
  import { findNotebook } from "../tree";
  import { splitFrontMatter, frontMatterTitle } from "../text";

  let { notebook }: { notebook: NotebookSource } = $props();

  const workspaceName = $derived(notebook.path.split("/")[0]);
  const node = $derived(
    findNotebook(
      app.tree?.workspaces.find((w) => w.name === workspaceName),
      notebook.path,
    ),
  );
  const title = $derived(
    notebook.meta?.title ??
      frontMatterTitle(splitFrontMatter(notebook.source).front) ??
      node?.name ??
      notebook.path,
  );
  const sheet = $derived(String(node?.sheet ?? 1).padStart(2, "0"));
  const modified = $derived(
    notebook.meta?.modified
      ? new Date(notebook.meta.modified)
          .toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" })
          .toUpperCase()
      : null,
  );
</script>

<div class="canvas grid-canvas">
  <article class="page">
    <p class="label tag">Sheet {sheet} / {workspaceName}</p>
    <h1>{title}</h1>

    <p class="label meta">
      {#if notebook.meta?.revision != null}<span>Rev {notebook.meta.revision}</span>{/if}
      {#if modified}<span>Modified {modified}</span>{/if}
      {#each notebook.meta?.tags ?? [] as t (t)}<span class="chip">#{t}</span>{/each}
    </p>

    <section class="source">
      <header class="label">
        <span>{notebook.path.endsWith(".md") ? "File" : "notebook.md"} · read-only</span>
        <span>Editor arrives in phase 1</span>
      </header>
      <pre>{notebook.source}</pre>
    </section>
  </article>
</div>

<style>
  .canvas {
    flex: 1;
    overflow: auto;
    min-height: 0;
    padding: 48px 32px 96px;
  }
  .page {
    max-width: 780px;
    margin: 0 auto;
  }
  .tag {
    margin: 0 0 6px;
    color: var(--accent);
  }
  h1 {
    font-family: var(--font-body);
    font-weight: 600;
    font-size: 30px;
    line-height: 1.25;
    margin: 0 0 10px;
    user-select: text;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin: 0 0 28px;
  }
  .chip {
    color: var(--ink);
  }

  .source {
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .source header {
    display: flex;
    justify-content: space-between;
    padding: 7px 12px;
    border-bottom: 1px solid var(--hairline);
  }
  pre {
    margin: 0;
    padding: 16px 18px;
    font-family: var(--font-code);
    font-size: 13px;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-word;
    background: var(--surface-inset);
    user-select: text;
  }
</style>
