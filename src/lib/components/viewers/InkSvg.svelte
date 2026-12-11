<script lang="ts">
  // A drawing (Schemdraw schematic) shown inline, so its lines take the
  // theme's ink colour instead of staying black on the dark theme.
  import { api } from "../../api";
  import { sanitizeSvg } from "../../render/sanitize";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let svg = $state<string | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readAssetText(n, s, 4 * 1024 * 1024)
      .then((t) => ((svg = sanitizeSvg(t)), (error = null)))
      .catch((e) => (error = String(e)));
  });
</script>

{#if error}<p class="err">{error}</p>
{:else if svg}<div class="ink">{@html svg}</div>{/if}

<style>
  .ink {
    color: var(--ink);
    overflow-x: auto;
  }
  .ink :global(svg) {
    max-width: 100%;
    height: auto;
    display: block;
  }
  .err {
    margin: 0;
    font-size: 12px;
    color: var(--error);
  }
</style>
