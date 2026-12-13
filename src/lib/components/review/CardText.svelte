<script lang="ts">
  // One side of a flashcard, or a trap: Markdown from a notebook, shown outside it.
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { renderAll } from "../../render/markdown";

  let { text, path }: { text: string; path: string } = $props();

  /** Image paths are relative to the notebook (or the folder of a plain .md). */
  function resolve(src: string): string {
    const base = path.endsWith(".tansu") ? path : path.split("/").slice(0, -1).join("/");
    let clean = src;
    try {
      clean = decodeURI(src);
    } catch {
      /* keep as is */
    }
    clean = clean.replace(/^\.\//, "");
    return convertFileSrc(base ? `${base}/${clean}` : clean, "vault");
  }

  const html = $derived(renderAll([text], resolve, `card:${path}`)[0]);

  // Links can't be followed from here, and must never navigate the window.
  const inert = (node: HTMLElement) => {
    const stop = (e: Event) => {
      if ((e.target as HTMLElement).closest("a")) e.preventDefault();
    };
    node.addEventListener("click", stop);
    return { destroy: () => node.removeEventListener("click", stop) };
  };
</script>

<!-- `html` comes from our own renderer, which escapes raw HTML in notes. -->
<div class="prose" use:inert>{@html html}</div>

<style>
  .prose {
    user-select: text;
  }
  .prose :global(> :first-child) {
    margin-top: 0;
  }
  .prose :global(> :last-child) {
    margin-bottom: 0;
  }
</style>
