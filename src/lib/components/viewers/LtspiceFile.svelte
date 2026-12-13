<script lang="ts">
  // `[[ltspice:assets/x.raw]]` plots a simulation, `[[ltspice:assets/x.asc]]`
  // draws the schematic.
  import { api } from "../../api";
  import { app } from "../../stores/app.svelte";
  import { decodeAsc, parseAsc, schematicSvg, type Schematic } from "../../parsers/ltspice";
  import { palette } from "../../render/colors";
  import SpicePlot from "./SpicePlot.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let sheet = $state.raw<Schematic | null>(null);
  let error = $state<string | null>(null);
  const isSheet = $derived(/\.asc$/i.test(src));

  $effect(() => {
    const [n, s] = [notebook, src];
    if (!isSheet) return;
    api
      .readAssetBytes(n, s)
      .then((b) => ([sheet, error] = [parseAsc(decodeAsc(new Uint8Array(b))), null]))
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  const svg = $derived.by(() => {
    void app.theme;
    const c = palette();
    return sheet ? schematicSvg(sheet, c.ink, c.muted, c.accent) : "";
  });
</script>

{#if !isSheet}<SpicePlot {notebook} {src} />
{:else if error}<p class="err">{error}</p>
{:else if svg}
  <figure>
    <!-- Drawn here from coordinates; all text is escaped. -->
    {@html svg}
    <figcaption>{src.split("/").pop()} · simplified drawing, parts outside the basic set are boxes</figcaption>
  </figure>
{/if}

<style>
  figure {
    margin: 0;
  }
  figure :global(svg) {
    display: block;
    max-width: 100%;
    max-height: 460px;
    height: auto;
  }
  figcaption {
    margin-top: 4px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    margin: 0;
    font-size: 12px;
    color: var(--error);
  }
</style>
