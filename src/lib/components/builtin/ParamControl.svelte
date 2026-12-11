<script lang="ts">
  // One parameter's control: slider (linear or log), number box, dropdown or
  // toggle. Used by `param` cells and by inline {{R = slider(…)}} in text.
  import type { Params } from "../../stores/params.svelte";
  import { formatSI, parseSI } from "../../si";

  let { params, name, inline = false }: { params: Params; name: string; inline?: boolean } = $props();

  const decl = $derived(params.decl(name));
  const value = $derived(params.value(name));
  const shown = $derived(typeof value === "number" ? formatSI(value, decl?.unit ?? null) : String(value ?? ""));

  // Sliders move over 0…1000; log sliders map that onto decades.
  const STEPS = 1000;
  function toPos(v: number): number {
    if (!decl || decl.min === undefined || decl.max === undefined) return 0;
    const t = decl.log
      ? Math.log(v / decl.min) / Math.log(decl.max / decl.min)
      : (v - decl.min) / (decl.max - decl.min);
    return Math.round(Math.min(1, Math.max(0, t)) * STEPS);
  }
  function fromPos(p: number): number {
    if (!decl || decl.min === undefined || decl.max === undefined) return 0;
    const t = p / STEPS;
    let v = decl.log ? decl.min * (decl.max / decl.min) ** t : decl.min + t * (decl.max - decl.min);
    if (decl.step) v = Math.round(v / decl.step) * decl.step;
    // Three significant digits is plenty for a slider, and reads cleanly.
    return Number(v.toPrecision(3));
  }

  let draft = $state<string | null>(null);
  function commitText() {
    if (draft === null) return;
    const v = parseSI(draft);
    if (v) params.set(name, v.value);
    draft = null;
  }
</script>

{#if decl}
  <span class="ctl" class:inline title={inline ? `${name} — notebook parameter` : undefined}>
    <span class="name">{name}</span>
    {#if decl.kind === "slider" && typeof value === "number"}
      <input
        type="range"
        min="0"
        max={STEPS}
        value={toPos(value)}
        aria-label={name}
        aria-valuetext={shown}
        oninput={(e) => params.set(name, fromPos(Number(e.currentTarget.value)))}
      />
      <span class="val">{shown}</span>
    {:else if decl.kind === "number" && typeof value === "number"}
      <input
        class="num"
        type="text"
        spellcheck="false"
        aria-label={name}
        value={draft ?? shown}
        oninput={(e) => (draft = e.currentTarget.value)}
        onkeydown={(e) => {
          if (e.key === "Enter") commitText();
          if (e.key === "Escape") draft = null;
        }}
        onblur={commitText}
      />
    {:else if decl.kind === "select"}
      <select aria-label={name} value={String(value)} onchange={(e) => params.set(name, e.currentTarget.value)}>
        {#each decl.options ?? [] as o (o)}<option value={o}>{o}</option>{/each}
      </select>
    {:else if decl.kind === "toggle"}
      <label class="tog">
        <input type="checkbox" checked={value === true} onchange={(e) => params.set(name, e.currentTarget.checked)} />
        {value ? "on" : "off"}
      </label>
    {/if}
  </span>
{:else}
  <span class="ctl missing">{name}?</span>
{/if}

<style>
  .ctl {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-ligatures: none;
    color: var(--ink);
  }
  .ctl.inline {
    gap: 6px;
    padding: 0 6px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
    vertical-align: baseline;
  }
  .name {
    min-width: 2ch;
    color: var(--text-muted);
  }
  .ctl:not(.inline) .name {
    width: 9ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  input[type="range"] {
    width: 220px;
    accent-color: var(--accent);
  }
  .inline input[type="range"] {
    width: 120px;
  }
  .val {
    min-width: 9ch;
    font-variant-numeric: tabular-nums;
  }
  .num,
  select {
    font: inherit;
    color: inherit;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    padding: 1px 6px;
    width: 12ch;
  }
  .num:focus,
  select:focus {
    outline: none;
    border-color: var(--accent);
  }
  .tog {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .tog input {
    accent-color: var(--accent);
  }
  .missing {
    color: var(--error);
  }
</style>
