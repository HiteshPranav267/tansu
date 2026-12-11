<script lang="ts">
  // Mermaid diagram, themed from the app's colours. Mermaid is large, so it is
  // loaded the first time a diagram is shown, not at startup.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { mermaidSvg } from "../../render/diagrams";

  let { source }: { source: string } = $props();

  let svg = $state("");
  let error = $state<string | null>(null);
  async function render(src: string) {
    try {
      svg = await mermaidSvg(src, palette());
      error = null;
    } catch (e) {
      error = (e as Error).message;
    }
  }

  // Re-render while typing (after a short pause) and when the theme changes.
  $effect(() => {
    const src = source;
    void app.theme; // re-draw in the new colours
    if (!src.trim()) {
      svg = "";
      error = null;
      return;
    }
    const t = setTimeout(() => render(src), 200);
    return () => clearTimeout(t);
  });
</script>

{#if error}
  <pre class="err">{error}</pre>
{/if}
{#if svg}
  <!-- Mermaid sanitises its own output (securityLevel: strict). -->
  <div class="diagram" class:stale={!!error}>{@html svg}</div>
{/if}

<style>
  .diagram {
    display: flex;
    justify-content: center;
    overflow-x: auto;
  }
  .diagram :global(svg) {
    max-width: 100%;
    height: auto;
  }
  .stale {
    opacity: 0.4;
  }
  .err {
    margin: 0 0 6px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--error);
    white-space: pre-wrap;
  }
</style>
