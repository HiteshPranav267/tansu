<script lang="ts">
  // WaveDrom timing diagram. The default skin's black/white/pastel colours
  // are swapped for theme colours so it sits calmly on Washi or Blueprint.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { wavedromSvg } from "../../render/diagrams";

  let { source }: { source: string } = $props();
  let svg = $state("");
  let error = $state<string | null>(null);
  $effect(() => {
    const src = source;
    void app.theme;
    if (!src.trim()) {
      svg = "";
      return;
    }
    const t = setTimeout(() => {
      try {
        svg = wavedromSvg(src, palette());
        error = null;
      } catch (e) {
        error = String((e as Error)?.message ?? e);
      }
    }, 150);
    return () => clearTimeout(t);
  });
</script>

{#if error}<pre class="err">{error}</pre>{/if}
{#if svg}
  <!-- Built by WaveDrom from parsed JSON (no eval); its renderer strips script-capable parts. -->
  <div class="diagram" class:stale={!!error}>{@html svg}</div>
{/if}

<style>
  .diagram {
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
