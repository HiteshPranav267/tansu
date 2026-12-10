<script lang="ts">
  // A blank drawing sheet: zone markers on the frame, a title block in the
  // corner, a blossom sprig and a quiet line of Japanese.
  import { FolderOpen } from "@lucide/svelte";
  import { app } from "../stores/app.svelte";
  import { vaultNotebookCount } from "../tree";
  import Petals from "./Petals.svelte";
  import sprig from "../assets/sprig.svg";

  let { variant }: { variant: "no-vault" | "no-selection" } = $props();

  const zonesX = ["1", "2", "3", "4", "5", "6"];
  const zonesY = ["A", "B", "C", "D"];
  const today = new Date()
    .toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" })
    .toUpperCase();
</script>

<div class="wrap grid-canvas">
  <div class="sheet">
    <div class="zones top">{#each zonesX as z (z)}<span>{z}</span>{/each}</div>
    <div class="zones left">{#each zonesY as z (z)}<span>{z}</span>{/each}</div>

    <div class="frame">
      <Petals />

      <div class="centre">
        <img class="sprig" src={sprig} alt="" />
        {#if variant === "no-vault"}
          <p class="jp" lang="ja">整えて、静かに。</p>
          <p class="en">Arrange things, quietly.</p>
          <button class="btn primary" onclick={() => app.openVault()}>
            <FolderOpen size={14} strokeWidth={1.5} /> Open vault
          </button>
          <p class="hint">A vault is any folder. Its top-level folders become workspaces.</p>
        {:else}
          <p class="en strong">Choose a notebook from the drawer.</p>
          <p class="hint">
            {app.tree?.workspaces.length ?? 0} workspaces · {app.tree ? vaultNotebookCount(app.tree) : 0}
            notebooks
          </p>
        {/if}
      </div>

      <table class="titleblock">
        <tbody>
          <tr><th>Title</th><td>{variant === "no-vault" ? "Untitled sheet" : app.tree?.name}</td></tr>
          <tr><th>Sheet</th><td>— / —</td></tr>
          <tr><th>Date</th><td>{today}</td></tr>
          <tr><th>Drawn</th><td>Tansu <span class="jp-inline" lang="ja">箪笥</span></td></tr>
        </tbody>
      </table>
    </div>
  </div>
</div>

<style>
  .wrap {
    position: relative;
    flex: 1;
    display: grid;
    place-items: center;
    padding: 32px;
    min-height: 0;
    overflow: auto;
  }

  .sheet {
    position: relative;
    width: min(880px, 100%);
    aspect-ratio: 1.414; /* A-series paper */
    max-height: 100%;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    padding: 22px;
  }

  .zones {
    position: absolute;
    display: flex;
    justify-content: space-around;
    font-family: var(--font-ui);
    font-size: 9px;
    letter-spacing: var(--label-tracking);
    color: var(--text-muted);
  }
  .zones.top {
    top: 5px;
    left: 22px;
    right: 22px;
  }
  .zones.left {
    flex-direction: column;
    left: 7px;
    top: 22px;
    bottom: 22px;
  }

  .frame {
    position: relative;
    height: 100%;
    border: 1px solid var(--ink);
    overflow: hidden;
  }

  .centre {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    padding: 0 24px 60px;
  }

  .sprig {
    width: 150px;
    margin-bottom: 20px;
  }

  .jp {
    font-family: var(--font-jp);
    font-weight: 500;
    font-size: 30px;
    letter-spacing: 0.12em;
    margin: 0;
  }
  .en {
    margin: 0 0 22px;
    color: var(--text-muted);
    font-style: italic;
  }
  .en.strong {
    color: var(--ink);
    font-style: normal;
    font-size: 16px;
    margin-bottom: 4px;
  }
  .hint {
    margin: 14px 0 0;
    color: var(--text-muted);
    font-size: 12px;
  }

  .titleblock {
    position: absolute;
    right: 0;
    bottom: 0;
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    background: var(--surface);
  }
  .titleblock th,
  .titleblock td {
    border-top: 1px solid var(--ink);
    border-left: 1px solid var(--ink);
    padding: 4px 10px;
    text-align: left;
    white-space: nowrap;
  }
  .titleblock th {
    color: var(--text-muted);
    font-weight: 500;
    width: 64px;
  }
  .titleblock td {
    min-width: 150px;
  }
  .jp-inline {
    font-family: var(--font-jp);
    letter-spacing: 0.1em;
  }
</style>
