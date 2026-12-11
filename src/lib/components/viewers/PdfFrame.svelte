<script lang="ts">
  // A PDF in a frame, using the PDF viewer built into WebView2.
  // `src` may end in #page=N to open at a page.
  let { src, resolve }: { src: string; resolve: (p: string) => string } = $props();
  const [file, frag] = $derived(src.split("#", 2));
  const url = $derived(resolve(file) + (frag ? `#${frag}` : ""));
</script>

<figure class="pdf">
  <iframe src={url} title={file.split("/").pop()}></iframe>
  <figcaption class="label">PDF · {file.split("/").pop()}{frag ? ` · ${frag.replace("=", " ")}` : ""}</figcaption>
</figure>

<style>
  .pdf {
    margin: 0;
    border: 1px solid var(--hairline-strong);
    background: var(--surface);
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
