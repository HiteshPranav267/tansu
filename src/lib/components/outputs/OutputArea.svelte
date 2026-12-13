<script lang="ts">
  // Shows a cell's outputs. Each output `type` has a renderer here; engines
  // only name types (SPEC 4a), so new tools don't need new UI code.
  import katex from "katex";
  import type { Output } from "../../api";
  import { applyCarriageReturns, sanitizeHtml, stripAnsi } from "../../render/sanitize";
  import FileChip from "./FileChip.svelte";
  import { viewers } from "../viewers/registry";
  import LogView from "../viewers/LogView.svelte";
  import SizeReport from "./SizeReport.svelte";
  import { sizeReport } from "../../parsers/telemetry";

  let {
    outputs,
    resolve,
    notebook,
    asLog = false,
  }: { outputs: Output[]; resolve: (path: string) => string; notebook: string; asLog?: boolean } = $props();

  // Flow / build engines: all text output goes into one log viewer.
  const logText = $derived(
    asLog ? outputs.map((o) => (o.type === "stream" ? o.text : "")).join("") : "",
  );
  const sizes = $derived(logText ? sizeReport(stripAnsi(logText)) : []);
  const shown = $derived(asLog ? outputs.filter((o) => o.type !== "stream") : outputs);

  function latex(src: string): string {
    // Kernels send `$...$` or `$$...$$`; KaTeX wants the bare maths.
    const bare = src.trim().replace(/^\$\$?|\$\$?$/g, "");
    return katex.renderToString(bare, { displayMode: true, throwOnError: false, output: "html" });
  }
</script>

<div class="outputs">
  {#if sizes.length}<SizeReport rows={sizes} />{/if}
  {#if logText}<LogView text={logText} title="Output" />{/if}
  {#each shown as o, i (i)}
    {#if o.type === "stream"}
      <pre class="stream" class:stderr={o.name === "stderr"}>{applyCarriageReturns(stripAnsi(o.text))}</pre>
    {:else if o.type === "text"}
      <pre class="result">{stripAnsi(o.text)}</pre>
    {:else if o.type === "image"}
      <img src={resolve(o.path)} alt="Cell output {i + 1}" class:svg={o.mime === "image/svg+xml"} />
    {:else if o.type === "html"}
      <!-- Cleaned by sanitizeHtml: structural tags only, no scripts or attributes. -->
      <div class="html">{@html sanitizeHtml(o.html)}</div>
    {:else if o.type === "latex"}
      <div class="latex">{@html latex(o.latex)}</div>
    {:else if o.type === "error"}
      <div class="error">
        <p><span class="label">{o.ename || "Error"}</span> {o.evalue}</p>
        {#if o.traceback.length}
          <pre>{stripAnsi(o.traceback.join("\n"))}</pre>
        {/if}
      </div>
    {:else if o.type === "file"}
      {@const Viewer = viewers[o.kind]}
      {#if Viewer}
        <Viewer {notebook} src={o.path} {resolve} />
      {:else}
        <FileChip kind={o.kind} path={o.path} />
      {/if}
    {/if}
  {/each}
</div>

<style>
  .outputs {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px 10px;
    border-top: 1px solid var(--hairline);
    background: var(--surface);
    min-width: 0;
  }
  pre {
    margin: 0;
    font-family: var(--font-code);
    font-size: 13px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    font-variant-ligatures: none;
    max-height: 480px;
    overflow: auto;
    color: var(--ink);
  }
  .stderr {
    color: var(--warning);
  }
  .result {
    color: var(--ink);
  }
  img {
    max-width: 100%;
    align-self: flex-start;
    background: #fff;
  }
  .html {
    overflow: auto;
    font-size: 13px;
  }
  .html :global(table) {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .html :global(th),
  .html :global(td) {
    border: 1px solid var(--hairline);
    padding: 3px 8px;
    text-align: right;
  }
  .html :global(th) {
    background: var(--surface-inset);
    font-weight: 500;
  }
  .latex {
    overflow-x: auto;
  }
  .error {
    border-left: 2px solid var(--error);
    padding-left: 10px;
  }
  .error p {
    margin: 0 0 4px;
    font-size: 13px;
    color: var(--ink);
  }
  .error .label {
    color: var(--error);
    margin-right: 6px;
  }
  .error pre {
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
