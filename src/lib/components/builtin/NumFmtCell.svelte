<script lang="ts">
  // One bit pattern in every common reading. Click a bit to flip it.
  import type { NotebookSession } from "../../stores/session.svelte";
  import { IEEE, parseNumCell, readings, withBits, type NumCell } from "../../digital/numfmt";

  let { source, session, id = "", onchange }: {
    source: string;
    session?: NotebookSession;
    id?: string;
    /** Used outside a notebook (Quick tools) to take the new text. */
    onchange?: (source: string) => void;
  } = $props();

  const parsed = $derived.by((): { cell: NumCell | null; error: string | null } => {
    try {
      return { cell: parseNumCell(source), error: null };
    } catch (e) {
      return { cell: null, error: (e as Error).message };
    }
  });
  const cell = $derived(parsed.cell);
  const rows = $derived(cell ? readings(cell) : []);
  // Sixteen bits to a row, from the top.
  const bitRows = $derived.by(() => {
    const w = cell?.width ?? 0;
    const out: number[][] = [];
    for (let hi = w - 1; hi >= 0; hi = Math.floor(hi / 16) * 16 - 1) {
      out.push(Array.from({ length: hi - Math.floor(hi / 16) * 16 + 1 }, (_, i) => hi - i));
    }
    return out;
  });
  const float = $derived(Object.values(IEEE).find(([e, f]) => e + f + 1 === cell?.width));

  /** Which part of the number a bit belongs to, for the faint shading. */
  function part(bit: number): string {
    if (!cell) return "";
    if (cell.frac) return bit < cell.frac ? "frac" : bit === cell.width - 1 ? "sign" : "";
    if (float) return bit === cell.width - 1 ? "sign" : bit >= float[1] ? "" : "frac";
    return "";
  }

  function flip(bit: number) {
    if (!cell) return;
    const next = withBits(source, cell, cell.bits ^ (1n << BigInt(bit)));
    if (onchange) return onchange(next);
    const uid = session?.cells.find((c) => c.cell.kind === "code" && c.cell.id === id)?.uid;
    if (uid) session!.setSource(uid, next);
  }
</script>

{#if parsed.error}<p class="err">{parsed.error}</p>{/if}
{#if cell}
  <div class="num">
    <div class="bits" role="group" aria-label="Bits">
      {#each bitRows as row, i (i)}
        <div class="row">
          {#each row as b (b)}
            {@const on = !!((cell.bits >> BigInt(b)) & 1n)}
            <button class="bit {part(b)}" class:on class:gap={b % 4 === 0 && b > 0} title="Bit {b}" aria-label="Bit {b}" aria-pressed={on} onclick={() => flip(b)}>
              {on ? 1 : 0}<span>{b % 4 === 3 || b === row[0] || b % 4 === 0 ? b : ""}</span>
            </button>
          {/each}
        </div>
      {/each}
    </div>
    <dl>
      {#each rows as r (r.name)}<dt>{r.name}</dt><dd>{r.value}</dd>{/each}
    </dl>
    {#if cell.rounded}<p class="note">{cell.rounded}</p>{/if}
  </div>
{/if}

<style>
  .num {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .bits {
    overflow-x: auto;
  }
  .row {
    display: flex;
  }
  .bit {
    position: relative;
    width: 24px;
    height: 38px;
    padding-bottom: 12px;
    font-family: var(--font-code);
    font-size: 13px;
    color: var(--text-muted);
    border: 1px solid var(--hairline);
    border-right-width: 0;
  }
  .bit:last-child,
  .bit.gap {
    border-right-width: 1px;
  }
  .bit.gap {
    margin-right: 6px;
  }
  .bit.on {
    color: var(--accent);
    font-weight: 500;
  }
  .bit.frac {
    background: var(--surface-inset);
  }
  .bit.sign {
    border-top: 2px solid var(--ink);
  }
  .bit:hover {
    background: var(--accent-soft);
  }
  .bit span {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 1px;
    text-align: center;
    font-size: 9px;
    font-weight: 400;
    color: var(--text-muted);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 3px 20px;
    margin: 0;
    font-size: 13px;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-family: var(--font-code);
    font-variant-ligatures: none;
    word-break: break-all;
    user-select: text;
  }
  .note,
  .err {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
</style>
