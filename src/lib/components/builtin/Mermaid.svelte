<script lang="ts">
  // Mermaid diagram, themed from the app's colours. Mermaid is large, so it is
  // loaded the first time a diagram is shown, not at startup.
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";

  let { source }: { source: string } = $props();

  let svg = $state("");
  let error = $state<string | null>(null);
  let seq = 0;
  let lastTheme = "";

  async function render(src: string, theme: string) {
    const { default: mermaid } = await import("mermaid");
    if (theme !== lastTheme) {
      const p = palette();
      mermaid.initialize({
        startOnLoad: false,
        securityLevel: "strict",
        theme: "base",
        fontFamily: p.fontBody,
        themeVariables: {
          background: p.surface,
          primaryColor: p.surface,
          primaryBorderColor: p.ink,
          primaryTextColor: p.ink,
          secondaryColor: p.inset,
          tertiaryColor: p.paper,
          lineColor: p.ink,
          textColor: p.ink,
          noteBkgColor: p.accentSoft,
          noteBorderColor: p.accent,
          fontSize: "14px",
        },
      });
      lastTheme = theme;
    }
    const id = `mmd-${crypto.randomUUID().slice(0, 8)}-${seq++}`;
    try {
      const out = await mermaid.render(id, src);
      svg = out.svg;
      error = null;
    } catch (e) {
      error = String((e as Error)?.message ?? e).split("\n").slice(0, 3).join("\n");
      document.getElementById(`d${id}`)?.remove(); // Mermaid leaves a temp node on errors
    }
  }

  // Re-render while typing (after a short pause) and when the theme changes.
  $effect(() => {
    const src = source;
    const theme = app.theme;
    if (!src.trim()) {
      svg = "";
      error = null;
      return;
    }
    const t = setTimeout(() => render(src, theme), 200);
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
