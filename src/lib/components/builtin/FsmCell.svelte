<script lang="ts">
  // State machine: the diagram, what looks wrong with it, and its Verilog.
  import type { NotebookSession } from "../../stores/session.svelte";
  import { isMealy, mermaid, parseFsm, verilog } from "../../digital/fsm";
  import GeneratedFiles from "./GeneratedFiles.svelte";
  import Mermaid from "./Mermaid.svelte";

  let { source, session }: { source: string; session?: NotebookSession } = $props();

  const fsm = $derived(parseFsm(source));
  const files = $derived(fsm.problems.length ? [] : [{ name: `${fsm.name}.v`, text: verilog(fsm) }]);
</script>

<div class="fsm">
  {#each fsm.problems as p (p)}<p class="err">{p}</p>{/each}
  {#each fsm.warnings as w (w)}<p class="warn">{w}</p>{/each}
  {#if fsm.states.length}
    <p class="kind">{isMealy(fsm) ? "Mealy" : "Moore"} · {fsm.states.length} states · {fsm.encoding === "onehot" ? "one-hot" : "binary"}</p>
    <Mermaid source={mermaid(fsm)} />
  {/if}
  {#if files.length}<GeneratedFiles {files} notebook={session?.format === "tansu" ? session.path : null} />{/if}
</div>

<style>
  .fsm {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  p {
    margin: 0;
    font-size: 13px;
  }
  .kind {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  .warn {
    color: var(--warning);
  }
</style>
