<script lang="ts">
  // `[[logic:assets/x.sr]]`: a sigrok session, or a CSV / VCD export of one,
  // shown in the waveform viewer.
  import { api } from "../../api";
  import { parseLogicCsv, parseSigrok } from "../../parsers/logic";
  import WaveformViewer from "./WaveformViewer.svelte";

  let { notebook, src }: { notebook: string; src: string } = $props();

  async function load(n: string, rel: string) {
    const ext = rel.split(".").pop()?.toLowerCase();
    try {
      if (ext === "vcd") return await api.readVcd(n, rel);
      if (ext === "csv") return parseLogicCsv(await api.readAssetText(n, rel, 64 * 1024 * 1024));
      return await parseSigrok(new Uint8Array(await api.readAssetBytes(n, rel)));
    } catch (e) {
      throw (e as Error).message ?? e; // just the sentence, without "Error:"
    }
  }
</script>

<WaveformViewer {notebook} {src} {load} />
