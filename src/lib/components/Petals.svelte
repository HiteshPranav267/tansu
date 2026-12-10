<script lang="ts">
  // A few sakura petals drifting down. Only used on calm screens (empty states,
  // About), never in the editor. With reduced motion they simply rest in place.
  const petals = [
    { x: 12, y: 4, s: 1.0, d: 17, delay: -2, dx: -40, r: 260 },
    { x: 28, y: -6, s: 0.7, d: 21, delay: -9, dx: -60, r: 320 },
    { x: 55, y: 2, s: 0.85, d: 19, delay: -14, dx: -30, r: 200 },
    { x: 71, y: -10, s: 0.6, d: 24, delay: -5, dx: -70, r: 380 },
    { x: 86, y: 6, s: 0.9, d: 18, delay: -11, dx: -50, r: 240 },
    { x: 42, y: -14, s: 0.55, d: 26, delay: -19, dx: -45, r: 300 },
  ];
</script>

<div class="petals" aria-hidden="true">
  {#each petals as p, i (i)}
    <svg
      class="petal"
      viewBox="0 0 20 20"
      style="left: {p.x}%; top: {p.y}%; --s: {p.s}; --d: {p.d}s; --delay: {p.delay}s; --dx: {p.dx}px; --r: {p.r}deg"
    >
      <path d="M10 19 C3 12 3.5 4 8 1.5 L10 4 L12 1.5 C16.5 4 17 12 10 19 Z" />
    </svg>
  {/each}
</div>

<style>
  .petals {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .petal {
    position: absolute;
    width: calc(20px * var(--s));
    height: calc(20px * var(--s));
    animation: drift var(--d) linear var(--delay) infinite;
  }
  .petal path {
    fill: var(--sakura);
    stroke: var(--accent);
    stroke-opacity: 0.25;
    stroke-width: 0.6;
  }
  @keyframes drift {
    0% {
      transform: translate(0, 0) rotate(0deg);
      opacity: 0;
    }
    10% {
      opacity: 1;
    }
    85% {
      opacity: 0.9;
    }
    100% {
      transform: translate(var(--dx), 70vh) rotate(var(--r));
      opacity: 0;
    }
  }
</style>
