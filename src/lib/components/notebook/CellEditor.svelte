<script lang="ts">
  // Svelte wrapper around one CodeMirror editor.
  //
  // Svelte 5 note: `$effect` runs after the component is on screen and again
  // whenever a value it reads changes; the function it returns runs on cleanup.
  import { onMount } from "svelte";
  import type { EditorView } from "@codemirror/view";
  import { createEditor } from "../../editor/create";
  import { textChange } from "../../notebook/undo";
  import { addPastedFiles } from "../../stores/attach";
  import type { NotebookSession } from "../../stores/session.svelte";

  let {
    session,
    uid,
    doc,
    lang,
    placeholder = "",
  }: { session: NotebookSession; uid: string; doc: string; lang: string; placeholder?: string } = $props();

  let host: HTMLDivElement;
  let view: EditorView | null = null;

  onMount(() => {
    view = createEditor(host, {
      doc,
      lang,
      placeholder,
      onChange: (text) => session.setSource(uid, text),
      onCursor: (line, col) => (session.cursor = { line, col }),
      onExit: (dir) => session.exitFrom(uid, dir),
      onFocus: () => {
        session.activeView = view;
        if (session.activeUid !== uid) session.focused(uid);
      },
      onPasteFiles: (files) => addPastedFiles(session, files),
      onUndo: () => session.undo(),
      onRedo: () => session.redo(),
      onRun: lang === "markdown" ? undefined : (advance) => session.runFrom(uid, advance),
    });
    return () => {
      if (session.activeView === view) session.activeView = null;
      view?.destroy();
    };
  });

  // Keep the editor in step if the source changes from outside (undo, a ticked task).
  $effect(() => {
    const text = doc;
    const now = view?.state.doc.toString();
    if (!view || now === undefined || now === text) return;
    const change = textChange(now, text);
    view.dispatch({
      changes: change,
      selection: { anchor: change.from + change.insert.length },
      scrollIntoView: view.hasFocus,
    });
  });

  // Focus when the session asks for this cell (arrow keys, new cell, click).
  $effect(() => {
    const req = session.focusRequest;
    if (!view || !req || req.uid !== uid) return;
    const pos = req.at === "start" ? 0 : view.state.doc.length;
    view.dispatch({ selection: { anchor: pos }, scrollIntoView: true });
    view.focus();
  });
</script>

<div class="cm-host" bind:this={host}></div>

<style>
  .cm-host {
    min-height: 24px;
  }
</style>
