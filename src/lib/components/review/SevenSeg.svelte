<script lang="ts">
  // A number on a seven-segment display, unlit segments faintly visible.
  let { value, digits = 2 }: { value: number; digits?: number } = $props();

  // Segments a–g: top, top right, bottom right, bottom, bottom left, top left, middle.
  const SEGMENTS = [
    "M6 3 H22 L19 7 H9 Z",
    "M24 5 V23 L20 21 V9 Z",
    "M24 27 V45 L20 41 V29 Z",
    "M6 47 H22 L19 43 H9 Z",
    "M4 27 V45 L8 41 V29 Z",
    "M4 5 V23 L8 21 V9 Z",
    "M7 25 L9 23 H19 L21 25 L19 27 H9 Z",
  ];
  const LIT = ["abcdef", "bc", "abged", "abgcd", "fgbc", "afgcd", "afgedc", "abc", "abcdefg", "abcdfg"];

  const text = $derived(String(value).padStart(digits, "0"));
  const lit = (digit: string, segment: number) => LIT[Number(digit)].includes("abcdefg"[segment]);
</script>

<svg viewBox="0 0 {text.length * 30 - 2} 50" style="width: {text.length * 33}px" role="img" aria-label={String(value)}>
  {#each text as digit, i (i)}
    <g transform="translate({i * 30} 0)">
      {#each SEGMENTS as d, s (s)}<path {d} class:lit={lit(digit, s)} />{/each}
    </g>
  {/each}
</svg>

<style>
  svg {
    display: block;
  }
  path {
    fill: var(--hairline);
    opacity: 0.6;
  }
  path.lit {
    fill: var(--warning);
    opacity: 1;
  }
</style>
