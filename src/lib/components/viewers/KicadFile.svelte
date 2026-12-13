<script lang="ts">
  // `[[kicad:assets/board.kicad_pcb]]` or a `.kicad_sch` schematic.
  import ToolDrawing from "./ToolDrawing.svelte";

  let { notebook, src, resolve }: { notebook: string; src: string; resolve: (p: string) => string } = $props();
  const board = $derived(src.toLowerCase().endsWith(".kicad_pcb"));
</script>

<ToolDrawing {notebook} {src} {resolve} engine={board ? "kicad-pcb" : "kicad-cli"} tool="KiCad" />
