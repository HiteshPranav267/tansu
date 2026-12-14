<script lang="ts">
  import { FolderOpen, X } from "@lucide/svelte";
  import { app } from "../stores/app.svelte";
  import logo from "../../../brand/logo-mincho.svg";
  import VaultCare from "./panels/VaultCare.svelte";
  import { isPhone } from "../bridge";
  import PhonePanel from "./panels/PhonePanel.svelte";
  import SyncPanel from "./panels/SyncPanel.svelte";
  import EnginesPanel from "./panels/EnginesPanel.svelte";
  import type { Side } from "../api";

  // One column has no room for a toolbar at its side.
  const sides = $derived(
    (
      [
        ["top", "Top"],
        ["left", "Left"],
        ["right", "Right"],
        ["bottom", "Bottom"],
        [null, "Off"],
      ] as [Side | null, string][]
    ).filter(([s]) => !app.narrow || (s !== "left" && s !== "right")),
  );
</script>

{#if isPhone}<SyncPanel />{/if}

<section>
  <h3 class="label">Theme</h3>
  <div class="seg" role="radiogroup" aria-label="Theme">
    <button
      role="radio"
      aria-checked={app.theme === "light"}
      class:active={app.theme === "light"}
      onclick={() => app.setTheme("light")}>Washi</button
    >
    <button
      role="radio"
      aria-checked={app.theme === "dark"}
      class:active={app.theme === "dark"}
      onclick={() => app.setTheme("dark")}>Blueprint</button
    >
  </div>
</section>

<section>
  <h3 class="label">Toolbar</h3>
  <div class="seg" role="radiogroup" aria-label="Toolbar">
    {#each sides as [side, label] (label)}
      {@const on = side === null ? app.toolbarHidden : !app.toolbarHidden && app.toolbarSide === side}
      <button role="radio" aria-checked={on} class:active={on} onclick={() => app.setToolbar(side)}>{label}</button>
    {/each}
  </div>
</section>

{#if !isPhone}
<section>
  <h3 class="label">Vault</h3>
  {#if app.info?.vaultPath}
    <p class="path" title={app.info.vaultPath}>{app.info.vaultPath}</p>
  {:else}
    <p class="path muted">None open</p>
  {/if}
  <div class="actions">
    <button class="btn" onclick={() => app.openVault()}>
      <FolderOpen size={14} strokeWidth={1.5} /> Open…
    </button>
    {#if app.tree}
      <button class="btn" onclick={() => app.closeVault()}>
        <X size={14} strokeWidth={1.5} /> Close
      </button>
    {/if}
  </div>
</section>
{/if}

{#if !isPhone}
<section>
  <h3 class="label">Closing the window</h3>
  <div class="seg" role="radiogroup" aria-label="Closing the window">
    {#each [[false, "Keeps running"], [true, "Quits"]] as const as [quits, label] (label)}
      {@const on = app.info?.quitOnClose === quits}
      <button role="radio" aria-checked={on} class:active={on} onclick={() => app.setQuitOnClose(quits)}>{label}</button>
    {/each}
  </div>
  <p class="muted note">
    {#if app.info?.quitOnClose}Phones can sync only while Tansu is open.
    {:else}Tansu stays among the hidden icons next to the clock. Click it to open the window, right-click to quit.{/if}
  </p>
</section>
{/if}

{#if app.tree}<VaultCare />{/if}

{#if !isPhone}
<PhonePanel />
<section>
  <h3 class="label">Engines</h3>
  <EnginesPanel />
</section>
{/if}

<section class="about">
  <h3 class="label">About</h3>
  <img src={logo} alt="Tansu, engineering notebook" />
  <p class="muted">
    Version {app.info?.version ?? "?"}{#if app.info?.isDev}&nbsp;· dev build{/if}
  </p>
</section>

<style>
  section {
    padding: 6px 4px 16px;
  }
  section + section {
    border-top: 1px solid var(--hairline);
    padding-top: 14px;
  }
  h3 {
    margin: 0 0 10px;
  }

  .seg {
    display: flex;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
  }
  .seg button {
    flex: 1;
    height: 28px;
    font-family: var(--font-ui);
    font-size: var(--label-size);
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .seg button + button {
    border-left: 1px solid var(--hairline);
  }
  .seg button.active {
    color: var(--accent);
    background: var(--surface);
    box-shadow: inset 0 -1px 0 var(--accent);
  }

  .path {
    font-family: var(--font-code);
    font-size: 12px;
    word-break: break-all;
    margin: 0 0 10px;
    user-select: text;
  }
  .muted {
    color: var(--text-muted);
    font-size: 12px;
  }
  .note {
    margin: 8px 0 0;
  }
  .actions {
    display: flex;
    gap: 8px;
  }

  .about img {
    width: 100%;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    display: block;
  }
</style>
