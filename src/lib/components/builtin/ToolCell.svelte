<script lang="ts">
  // A calculator cell. Its language picks the tool (```converter), its lines
  // are the inputs, and the results follow as you type.
  import type { NotebookSession } from "../../stores/session.svelte";
  import { toolContext, runTool } from "../../tools/context";
  import type { Report } from "../../tools/core";
  import { toolFor } from "../../tools/index";
  import ReportView from "./ReportView.svelte";

  let { source, session, lang = "" }: { source: string; session?: NotebookSession; lang?: string } = $props();

  let report = $state.raw<Report | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const [src, tool] = [source, toolFor(lang)];
    const ctx = toolContext(session?.path ?? null, session?.params.list() ?? []);
    if (!tool) return;
    let live = true; // a slower, older run must not replace a newer one
    const t = setTimeout(async () => {
      try {
        const r = await runTool(tool, src, ctx);
        if (live) [report, error] = [r, null];
      } catch (e) {
        if (live) error = e instanceof Error ? e.message : String(e);
      }
    }, 80);
    return () => {
      live = false;
      clearTimeout(t);
    };
  });
</script>

{#if error}<p class="err">{error}</p>{/if}
{#if report}
  <!-- Out of date while the text has a mistake. -->
  <div class:stale={!!error}><ReportView {report} notebook={session?.format === "tansu" ? session.path : null} /></div>
{/if}

<style>
  .err {
    margin: 0 0 8px;
    font-size: 13px;
    color: var(--error);
    white-space: pre-wrap;
  }
  .stale {
    opacity: 0.4;
  }
</style>
