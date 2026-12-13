<script lang="ts">
  // `[[3d:assets/part.stl]]`: drag to orbit, wheel (with Ctrl) to zoom.
  // STEP files go through Gmsh first (see ToolDrawing).
  import { onDestroy } from "svelte";
  import { api } from "../../api";
  import { app } from "../../stores/app.svelte";
  import { palette } from "../../render/colors";
  import type { ModelView } from "../../render/model3d";
  import ToolDrawing from "./ToolDrawing.svelte";

  let { notebook, src, resolve }: { notebook: string; src: string; resolve: (p: string) => string } = $props();

  const step = $derived(/\.(step|stp)$/i.test(src));
  let host = $state<HTMLElement | null>(null);
  let view = $state.raw<ModelView | null>(null);
  let error = $state<string | null>(null);
  let wire = $state(true);
  let gone = false;

  $effect(() => {
    const el = host;
    const [n, s] = [notebook, src];
    if (!el) return;
    let mine: ModelView | null = null;
    let cancelled = false;
    (async () => {
      try {
        // three.js is large: load it with the first model, not at startup.
        const [{ showModel }, bytes] = await Promise.all([import("../../render/model3d"), api.readAssetBytes(n, s)]);
        if (cancelled || gone) return;
        mine = view = showModel(el, bytes);
        error = null;
      } catch (e) {
        error = (e as Error).message ?? String(e);
      }
    })();
    return () => {
      cancelled = true;
      mine?.dispose();
    };
  });
  onDestroy(() => (gone = true));

  $effect(() => {
    void app.theme;
    const p = palette();
    view?.style({ background: p.surface, part: p.hairlineStrong, edge: p.ink, wire });
  });
</script>

{#if step}
  <ToolDrawing {notebook} {src} {resolve} engine="gmsh" tool="Gmsh" />
{:else if error}
  <p class="err">{error}</p>
{:else}
  <div class="model">
    <header>
      <span class="label">
        3D · {src.split("/").pop()}{#if view}&nbsp;· {view.size.map((v) => +v.toPrecision(4)).join(" × ")} · {view.triangles.toLocaleString("en")} triangles{/if}
      </span>
      <span class="tools">
        <button class:on={wire} onclick={() => (wire = !wire)} aria-pressed={wire}>Edges</button>
        <button onclick={() => view?.reset()}>Reset view</button>
      </span>
    </header>
    <div class="stage" bind:this={host}></div>
  </div>
{/if}

<style>
  .model {
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 10px 0 12px;
  }
  .label {
    text-transform: none;
  }
  .tools {
    display: flex;
    gap: 12px;
  }
  .tools button {
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .tools .on,
  .tools button:hover {
    color: var(--accent);
  }
  .stage {
    height: 340px;
    cursor: grab;
  }
  .stage :global(canvas) {
    display: block;
  }
  .err {
    margin: 0;
    font-size: 12px;
    color: var(--error);
  }
</style>
