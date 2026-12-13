<script lang="ts">
  // `[[report:assets/timing.rpt]]`: Vivado, Yosys and OpenSTA reports as
  // headline numbers, failing paths and tables, with the text underneath.
  import { api } from "../../api";
  import { parseReport } from "../../parsers/report";
  import LogView from "./LogView.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);
  let raw = $state(false);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readAssetText(n, s, 4 * 1024 * 1024)
      .then((t) => ([text, error] = [t, null]))
      .catch((e) => (error = String(e)));
  });

  const report = $derived(text === null ? null : parseReport(text));
  const known = $derived(!!report && (report.headline.length > 0 || report.paths.length > 0 || report.tables.length > 0));
  const failing = $derived(report?.paths.filter((p) => p.violated).length ?? 0);
</script>

{#if error}<p class="err">{error}</p>
{:else if !report}<p class="msg">Reading {src}…</p>
{:else if !known}<LogView text={text ?? ""} title={src.split("/").pop()} />
{:else}
  <div class="report">
    <header>
      <span class="label">{src.split("/").pop()} · {report.tool}</span>
      <button aria-pressed={raw} onclick={() => (raw = !raw)}>{raw ? "Hide text" : "Show text"}</button>
    </header>
    <div class="heads">
      {#each report.headline as h (h.name)}
        <div class="head" class:bad={h.bad}><span>{h.name}</span><b>{h.value}</b>{#if h.bad}<em>not met</em>{/if}</div>
      {/each}
    </div>
    {#if report.paths.length}
      <div class="scroll">
        <table>
          <caption>{report.paths.length} path{report.paths.length > 1 ? "s" : ""}, {failing ? `${failing} failing` : "all met"}</caption>
          <thead><tr><th>Slack</th><th>Check</th><th>From</th><th>To</th><th>Levels</th><th>Delay</th></tr></thead>
          <tbody>
            {#each report.paths.slice(0, 100) as p, i (i)}
              <tr class:bad={p.violated}>
                <td class="n">{p.slack.toFixed(3)}</td><td>{p.type}{p.group ? ` · ${p.group}` : ""}</td>
                <td>{p.from}</td><td>{p.to}</td><td class="n">{p.levels}</td><td>{p.delay}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
    {#each report.tables as t, i (i)}
      <div class="scroll">
        <table>
          <caption>{t.title}</caption>
          <thead><tr>{#each t.header as h, k (k)}<th>{h}</th>{/each}</tr></thead>
          <tbody>{#each t.rows as r, j (j)}<tr>{#each r as c, k (k)}<td class:n={k > 0}>{c}</td>{/each}</tr>{/each}</tbody>
        </table>
      </div>
    {/each}
    {#if raw}<LogView text={text ?? ""} title="Text" />{/if}
  </div>
{/if}

<style>
  .report {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  header {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .label {
    text-transform: none;
  }
  header button {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  header button:hover {
    color: var(--accent);
  }
  .heads {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 28px;
  }
  .head {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    color: var(--text-muted);
  }
  .head b {
    font-family: var(--font-code);
    font-size: 15px;
    font-weight: 500;
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
  .head em {
    font-style: normal;
  }
  .bad b,
  .bad em,
  tr.bad td:first-child {
    color: var(--error);
  }
  tr.bad {
    background: var(--accent-soft);
  }
  .scroll {
    overflow: auto;
    max-height: 360px;
  }
  table {
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    white-space: nowrap;
    user-select: text;
  }
  caption {
    padding-left: 0;
    padding-bottom: 4px;
    text-align: left;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-muted);
  }
  th,
  td {
    padding: 3px 10px;
    text-align: left;
    border-bottom: 1px solid var(--hairline);
  }
  th {
    font-weight: 400;
    color: var(--text-muted);
  }
  .n {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  p {
    margin: 0;
    font-size: 12px;
  }
  .msg {
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
</style>
