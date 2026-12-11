<script lang="ts">
  // WaveDrom timing diagram. The default skin's black/white/pastel colours
  // are swapped for theme colours so it sits calmly on Washi or Blueprint.
  import wavedrom from "wavedrom";
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import { parseRelaxedJson } from "../../parsers/relaxed-json";

  let { source }: { source: string } = $props();
  let svg = $state("");
  let error = $state<string | null>(null);
  let index = Math.floor(Math.random() * 1e6); // unique SVG ids per diagram

  function themed(raw: string): string {
    const p = palette();
    const map: Record<string, string> = {
      "#000": p.ink,
      "#fff": p.surface,
      "#0041c4": p.accent,
      "#ffffb4": p.accentSoft,
      "#ffe0b9": p.inset,
      "#b9e0ff": p.inset,
      "#ccfdfe": p.inset,
      "#cdfdc5": p.inset,
      "#f0c1fb": p.inset,
      "#f5c2c0": p.accentSoft,
      "#aaa": p.muted,
      "#888": p.muted,
    };
    return raw
      .replace(/#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b/g, (c) => map[c.toLowerCase()] ?? c)
      .replace(/(fill|stroke)(:|=")(white|black)\b/g, (_m, prop, sep, word) => `${prop}${sep}${word === "white" ? p.surface : p.ink}`)
      .replace(/font-family:[^;}"]+/g, `font-family:${p.fontCode}`);
  }

  $effect(() => {
    const src = source;
    void app.theme;
    if (!src.trim()) {
      svg = "";
      return;
    }
    const t = setTimeout(() => {
      try {
        const json = parseRelaxedJson(src);
        svg = themed(wavedrom.onml.stringify(wavedrom.renderAny(index++, json, wavedrom.waveSkin)));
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
