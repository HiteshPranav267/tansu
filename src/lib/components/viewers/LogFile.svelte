<script lang="ts">
  // `[[log:assets/synth.log]]` and log/report files produced by flow cells.
  import { api } from "../../api";
  import LogView from "./LogView.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readAssetText(n, s, 4 * 1024 * 1024)
      .then((t) => ((text = t), (error = null)))
      .catch((e) => (error = String(e)));
  });
</script>

{#if error}<p class="err">{error}</p>
{:else if text !== null}<LogView {text} title={src.split("/").pop()} />
{:else}<p class="muted">Reading {src}…</p>{/if}

<style>
  p {
    margin: 0;
    font-size: 12px;
  }
  .err {
    color: var(--error);
  }
  .muted {
    color: var(--text-muted);
  }
</style>
