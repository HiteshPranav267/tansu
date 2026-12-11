<script lang="ts">
  // Export one notebook or a selection: PDF (Typst, Blueprint or Clean
  // Print), HTML, or DOCX (pandoc). Builds a preview whenever an option
  // changes; "Save" asks where to put the file.
  import { api, type ExportFormat, type ExportTools } from "../api";
  import { buildExport, type Built } from "../export/run";
  import type { TypstStyle } from "../export/typst";
  import { app } from "../stores/app.svelte";

  const req = $derived(app.exportReq);
  let format = $state<ExportFormat>("pdf");
  let style = $state<TypstStyle>("blueprint");
  let code = $state(true);
  let tools = $state<ExportTools | null>(null);
  let built = $state<Built | null>(null);
  let preview = $state<{ kind: "pdf"; url: string } | { kind: "html"; html: string } | null>(null);
  let busy = $state(false);
  let err = $state<string | null>(null);
  let saved = $state<string | null>(null);
  let run = 0;

  const missing = $derived(
    !tools ? null : format === "pdf" && !tools.typst ? "typst" : format === "docx" && !tools.pandoc ? "pandoc" : null,
  );

  $effect(() => {
    if (req && !tools) api.exportTools().then((t) => (tools = t)).catch(() => {});
  });

  function clearPreview() {
    if (preview?.kind === "pdf") URL.revokeObjectURL(preview.url);
    preview = null;
  }

  // Rebuild (after a short pause) when the selection or an option changes.
  $effect(() => {
    const r = req;
    const opts = { format, style, code };
    if (!r || !tools || missing) return;
    const t = setTimeout(() => void build(r.paths, r.title, opts), 250);
    return () => clearTimeout(t);
  });

  async function build(paths: string[], title: string | undefined, opts: { format: ExportFormat; style: TypstStyle; code: boolean }) {
    const mine = ++run;
    busy = true;
    err = null;
    saved = null;
    try {
      // Save the open notebook first so the export has the latest text.
      await app.session?.flush();
      const b = await buildExport(paths, { ...opts, title });
      if (mine !== run) return;
      built = b;
      clearPreview();
      if (opts.format !== "docx") {
        const bytes = await api.exportBytes(b.id);
        if (mine !== run) return;
        preview =
          opts.format === "pdf"
            ? { kind: "pdf", url: URL.createObjectURL(new Blob([bytes], { type: "application/pdf" })) }
            : { kind: "html", html: new TextDecoder().decode(bytes) };
      }
    } catch (e) {
      if (mine === run) {
        err = String(e);
        built = null;
      }
    } finally {
      if (mine === run) busy = false;
    }
  }

  async function save() {
    if (!built) return;
    try {
      saved = await api.exportSave(built.id, built.name);
    } catch (e) {
      err = String(e);
    }
  }

  function close() {
    run++;
    clearPreview();
    built = null;
    err = null;
    saved = null;
    app.exportReq = null;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      close();
    }
  }

  const FORMATS: [ExportFormat, string][] = [
    ["pdf", "PDF"],
    ["html", "HTML"],
    ["docx", "DOCX"],
  ];
  const STYLES: [TypstStyle, string][] = [
    ["blueprint", "Blueprint"],
    ["clean", "Clean print"],
  ];
</script>

{#if req}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={close}></div>
  <div class="export" role="dialog" aria-modal="true" aria-label="Export" tabindex="-1" onkeydown={onKey}>
    <aside class="opts">
      <span class="label">Export</span>
      <p class="what">
        {req.title ?? (req.paths.length === 1 ? req.paths[0].split("/").pop()?.replace(/\.tansu$/, "") : `${req.paths.length} notebooks`)}
      </p>

      <span class="label">Format</span>
      <div class="seg" role="radiogroup" aria-label="Format">
        {#each FORMATS as [f, label] (f)}
          <button role="radio" aria-checked={format === f} class:on={format === f} onclick={() => (format = f)}>{label}</button>
        {/each}
      </div>

      {#if format === "pdf"}
        <span class="label">Style</span>
        <div class="seg" role="radiogroup" aria-label="Style">
          {#each STYLES as [s, label] (s)}
            <button role="radio" aria-checked={style === s} class:on={style === s} onclick={() => (style = s)}>{label}</button>
          {/each}
        </div>
      {/if}

      <label class="check"><input type="checkbox" bind:checked={code} /> Include code</label>

      <div class="tools">
        <span class="label">Engines</span>
        <span class:ok={tools?.typst}>Typst {tools ? (tools.typst ?? "not found") : "…"}</span>
        <span class:ok={tools?.pandoc}>pandoc {tools ? (tools.pandoc ?? "not found") : "…"}</span>
      </div>

      <div class="grow"></div>
      {#if saved}<p class="saved">Saved to {saved}</p>{/if}
      <footer>
        <button class="btn" onclick={close}>Close</button>
        <button class="btn primary" disabled={!built || busy} onclick={save}>Save…</button>
      </footer>
    </aside>

    <section class="preview" aria-busy={busy}>
      {#if missing}
        <div class="msg">
          <span class="label">Engine not found</span>
          <p>
            {missing === "typst" ? "PDF export uses Typst." : "DOCX export uses pandoc."} Install it
            (<code>{missing === "typst" ? "winget install Typst.Typst" : "winget install JohnMacFarlane.Pandoc"}</code>),
            then reopen this dialog. HTML export works without it.
          </p>
        </div>
      {:else if err}
        <pre class="err">{err}</pre>
      {:else if preview?.kind === "pdf"}
        <iframe src={preview.url} title="PDF preview"></iframe>
      {:else if preview?.kind === "html"}
        <!-- sandbox="": the preview can't run script or navigate the app. -->
        <iframe srcdoc={preview.html} sandbox="" title="HTML preview"></iframe>
      {:else if built && format === "docx"}
        <div class="msg"><span class="label">DOCX ready</span><p>Word files have no preview here. Save it and open it in Word.</p></div>
      {:else}
        <div class="msg"><span class="label">{busy ? "Building…" : "Preview"}</span></div>
      {/if}
      {#if busy && preview}<span class="busy label">Building…</span>{/if}
    </section>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    z-index: 40;
  }
  .export {
    position: fixed;
    inset: 5vh 5vw;
    z-index: 41;
    display: grid;
    grid-template-columns: 230px 1fr;
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popover);
    overflow: hidden;
  }
  .opts {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 16px;
    border-right: 1px solid var(--hairline);
  }
  .what {
    margin: 0 0 8px;
    font-size: 15px;
    font-weight: 500;
    color: var(--ink);
  }
  .seg {
    display: flex;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
    margin-bottom: 6px;
  }
  .seg button {
    flex: 1;
    padding: 5px 0;
    font-family: var(--font-ui);
    font-size: 11px;
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .seg button + button {
    border-left: 1px solid var(--hairline);
  }
  .seg button.on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--ink);
  }
  .tools {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: 10px;
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--warning);
  }
  .tools .ok {
    color: var(--success);
  }
  .grow {
    flex: 1;
  }
  .saved {
    margin: 0;
    font-size: 12px;
    color: var(--success);
    word-break: break-all;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .preview {
    position: relative;
    background: var(--paper);
    min-height: 0;
  }
  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    background: var(--surface);
  }
  .msg {
    padding: 40px;
    max-width: 520px;
    color: var(--text-muted);
    font-size: 14px;
  }
  .err {
    margin: 0;
    padding: 16px 20px;
    height: 100%;
    overflow: auto;
    color: var(--error);
    font-family: var(--font-code);
    font-size: 12px;
    white-space: pre-wrap;
  }
  .busy {
    position: absolute;
    top: 10px;
    right: 14px;
    color: var(--accent);
  }
</style>
