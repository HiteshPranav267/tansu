<script lang="ts">
  // Shown in the sidebar in place of the tree of a locked workspace.
  import { takeFocus } from "../focus";
  import { LockKeyhole } from "@lucide/svelte";
  import { vault } from "../stores/vault.svelte";

  let { name }: { name: string } = $props();
  let password = $state("");
  let err = $state<string | null>(null);

  async function submit(e: Event) {
    e.preventDefault();
    if (!password || vault.busy) return;
    err = null;
    try {
      await vault.unlock(name, password);
    } catch (x) {
      err = String(x);
    }
    password = "";
  }
</script>

<form onsubmit={submit}>
  <LockKeyhole size={18} strokeWidth={1.5} />
  <p>{name} is locked.</p>
  <input type="password" aria-label="Password for {name}" placeholder="Password" autocomplete="off" use:takeFocus bind:value={password} />
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  <button class="btn" type="submit" disabled={!password || !!vault.busy}>
    {vault.busy === "unlock" ? "Unlocking…" : "Unlock"}
  </button>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    margin: 14px 4px;
    color: var(--text-muted);
  }
  p {
    margin: 0;
    font-size: 13px;
    color: var(--ink);
  }
  input {
    width: 100%;
    height: 30px;
    padding: 0 8px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
  }
  .err {
    color: var(--error);
  }
</style>
