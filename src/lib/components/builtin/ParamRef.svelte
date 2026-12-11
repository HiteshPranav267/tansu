<script lang="ts">
  // {{R}} in text, where R is a parameter: its current value, kept live.
  import type { Params } from "../../stores/params.svelte";
  import { formatSI } from "../../si";

  let { params, name }: { params: Params; name: string } = $props();
  const decl = $derived(params.decl(name));
  const v = $derived(params.value(name));
</script>

<span class="ref" title="Parameter {name}">{name} = {typeof v === "number" ? formatSI(v, decl?.unit ?? null) : String(v)}</span>

<style>
  .ref {
    font-family: var(--font-code);
    font-size: 0.92em;
    font-variant-ligatures: none;
    border-bottom: 1px dotted var(--hairline-strong);
  }
</style>
