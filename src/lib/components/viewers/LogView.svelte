<script lang="ts">
  // A tool log with errors, critical warnings and warnings highlighted and
  // counted, a jump list, and a filter to show only the problems.
  import { classify, type Level } from "../../parsers/log";
  import { stripAnsi } from "../../render/sanitize";

  // `source` when used as the `log` cell, `text` everywhere else.
  let { text, source, title = "" }: { text?: string; source?: string; title?: string } = $props();

  const parsed = $derived(classify(stripAnsi(text ?? source ?? "")));
  const issues = $derived(parsed.lines.filter((l) => l.level === "error" || l.level === "critical" || l.level === "warning"));
  const count = (lv: Level) => issues.filter((l) => l.level === lv).length;
  const counts = $derived({ error: count("error"), critical: count("critical"), warning: count("warning") });

  let onlyIssues = $state(false);
  let showJumps = $state(false);
  let box = $state<HTMLElement | null>(null);
  let flash = $state(0);

  const shown = $derived(onlyIssues ? issues : parsed.lines);

  function jump(n: number) {
    onlyIssues = false;
    showJumps = false;
    flash = n;
    queueMicrotask(() => box?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: "center" }));
    setTimeout(() => (flash === n ? (flash = 0) : null), 1200);
  }
</script>

<div class="log">
  <header>
    {#if title}<span class="title">{title}</span>{/if}
    <span class="c error" class:zero={!counts.error}>{counts.error} error{counts.error === 1 ? "" : "s"}</span>
    {#if counts.critical}<span class="c critical">{counts.critical} critical</span>{/if}
    <span class="c warning" class:zero={!counts.warning}>{counts.warning} warning{counts.warning === 1 ? "" : "s"}</span>
    <span class="sp"></span>
    {#if issues.length}
      <button class:on={showJumps} onclick={() => (showJumps = !showJumps)} aria-expanded={showJumps}>Jump to</button>
      <button class:on={onlyIssues} onclick={() => (onlyIssues = !onlyIssues)} aria-pressed={onlyIssues}>Only problems</button>
    {/if}
    <span class="n">{parsed.lines.length} lines</span>
  </header>

  {#if showJumps}
    <ul class="jumps">
      {#each issues.slice(0, 300) as l (l.n)}
        <li>
          <button class={l.level} onclick={() => jump(l.n)}><span class="ln">{l.n}</span>{l.text.trim()}</button>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="body" bind:this={box}>
    {#each shown as l (l.n)}
      <div class="line {l.level}" class:flash={flash === l.n} data-n={l.n}><span class="ln">{l.n}</span>{l.text}</div>
    {/each}
    {#if parsed.truncated}<div class="line info">… log shortened to the first 20 000 lines</div>{/if}
  </div>
</div>

<style>
  .log {
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 26px;
    padding: 0 8px 0 10px;
    border-bottom: 1px solid var(--hairline);
    font-family: var(--font-ui);
    font-size: 10px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .title {
    color: var(--ink);
    text-transform: none;
  }
  .c.error {
    color: var(--error);
  }
  .c.critical {
    color: var(--accent);
  }
  .c.warning {
    color: var(--warning);
  }
  .c.zero {
    color: var(--text-muted);
  }
  .sp {
    flex: 1;
  }
  header button {
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    color: var(--text-muted);
  }
  header button:hover,
  header button.on {
    color: var(--ink);
  }
  .jumps {
    list-style: none;
    margin: 0;
    padding: 4px 0;
    max-height: 180px;
    overflow: auto;
    border-bottom: 1px solid var(--hairline);
  }
  .jumps button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 1px 10px;
    font-family: var(--font-code);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .jumps button:hover {
    background: var(--surface-inset);
  }
  .body {
    max-height: 420px;
    overflow: auto;
    padding: 6px 0;
    font-family: var(--font-code);
    font-size: 12px;
    line-height: 1.5;
    font-variant-ligatures: none;
    user-select: text;
  }
  .line {
    white-space: pre-wrap;
    word-break: break-word;
    padding: 0 10px 0 0;
    border-left: 2px solid transparent;
  }
  .ln {
    display: inline-block;
    width: 5ch;
    margin-right: 10px;
    text-align: right;
    color: var(--text-muted);
    opacity: 0.6;
    user-select: none;
  }
  .error {
    color: var(--error);
  }
  .line.error {
    border-left-color: var(--error);
    background: color-mix(in srgb, var(--error) 7%, transparent);
  }
  .critical {
    color: var(--accent);
  }
  .line.critical {
    border-left-color: var(--accent);
    background: var(--accent-soft);
  }
  .warning {
    color: var(--warning);
  }
  .line.warning {
    border-left-color: var(--warning);
  }
  .line.info {
    color: var(--text-muted);
  }
  .line.flash {
    outline: 1px solid var(--accent);
  }
</style>
