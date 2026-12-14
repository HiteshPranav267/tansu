<script lang="ts">
  // A PDF in a frame, using the PDF viewer built into WebView2. Phones have no
  // such viewer in a page, so there it opens on its own.
  // `src` may end in #page=N to open at a page.
  let { src, resolve }: { src: string; resolve: (p: string) => string } = $props();
  import { openOutside } from "../../bridge";

  const [file, frag] = $derived(src.split("#", 2));
  const url = $derived(resolve(file) + (frag ? `#${frag}` : ""));
</script>

<figure class="pdf">
  {#if openOutside}
    <button class="btn" onclick={() => openOutside!(url)}>Open PDF</button>
  {:else}
    <iframe src={url} title={file.split("/").pop()}></iframe>
  {/if}
  <figcaption class="label">PDF · {file.split("/").pop()}{frag ? ` · ${frag.replace("=", " ")}` : ""}</figcaption>
</figure>

<style>
  .pdf {
    margin: 0;
    border: 1px solid var(--hairline-strong);
    background: var(--surface);
  }
  .btn {
    margin: 12px;
  }
  iframe {
    display: block;
    width: 100%;
    height: 70vh;
    min-height: 420px;
    border: 0;
  }
  figcaption {
    padding: 4px 8px;
    border-top: 1px solid var(--hairline);
  }
</style>
