<script lang="ts">
  import { copyText } from "../../bridge";
  // Code made by a cell (a C header, Verilog…): look, copy, or save it in the
  // notebook's outputs/ folder. Nothing is written until you press Save.
  import { api } from "../../api";

  let { files, notebook = null }: { files: { name: string; text: string }[]; notebook?: string | null } = $props();

  let open = $state<string | null>(null);
  let message = $state<string | null>(null);
  let failed = $state(false);
  const file = $derived(files.find((f) => f.name === open));

  async function act(what: () => Promise<string>) {
    try {
      message = await what();
      failed = false;
    } catch (e) {
      message = String(e);
      failed = true;
    }
  }
  const copy = (text: string) =>
    act(async () => {
      await copyText(text);
      return "Copied";
    });
  const save = () =>
    act(async () => {
      const saved: string[] = [];
      for (const f of files) saved.push(await api.saveGenerated(notebook!, f.name, f.text));
      return `Saved ${saved.join(", ")}`;
    });
</script>

<div class="files">
  <div class="bar">
    <span class="label">Code</span>
    {#each files as f (f.name)}
      <button class:on={open === f.name} aria-expanded={open === f.name} onclick={() => ((open = open === f.name ? null : f.name), (message = null))}>{f.name}</button>
    {/each}
    {#if file}<button onclick={() => copy(file.text)}>Copy</button>{/if}
    {#if notebook}<button onclick={save}>Save to outputs</button>{/if}
    {#if message}<span class="msg" class:failed>{message}</span>{/if}
  </div>
  {#if file}<pre class="log">{file.text}</pre>{/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  button {
    height: 24px;
    padding: 0 8px;
    font-family: var(--font-code);
    font-size: 11px;
    color: var(--text-muted);
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  button:hover,
  .on {
    color: var(--ink);
    border-color: var(--hairline-strong);
  }
  .on {
    background: var(--surface-inset);
  }
  .msg {
    font-size: 12px;
    color: var(--text-muted);
    user-select: text;
  }
  .failed {
    color: var(--error);
  }
  pre {
    margin: 8px 0 0;
    max-height: 320px;
    overflow: auto;
    padding: 8px 12px;
    font-family: var(--font-code);
    font-size: 12px;
    line-height: 1.5;
    font-variant-ligatures: none;
    border: 1px solid var(--hairline);
    background: var(--surface-inset);
    user-select: text;
  }
</style>
