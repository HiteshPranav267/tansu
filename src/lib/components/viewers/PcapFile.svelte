<script lang="ts">
  // `[[pcap:assets/x.pcap]]`: packet table with a filter; click a row for its bytes.
  import { api, type Packet } from "../../api";
  import { packetFilter } from "../../parsers/packetfilter";

  let { notebook, src }: { notebook: string; src: string } = $props();
  let cap = $state.raw<{ packets: Packet[]; total: number } | null>(null);
  let error = $state<string | null>(null);
  let query = $state("");
  let limit = $state(200);
  let open = $state<number | null>(null);
  let hex = $state<string[]>([]);

  $effect(() => {
    const [n, s] = [notebook, src];
    api
      .readPcap(n, s)
      .then((c) => ((cap = c), (error = null)))
      .catch((e) => (error = String(e)));
  });

  const filter = $derived(packetFilter(query));
  const hits = $derived(cap?.packets.filter(filter) ?? []);
  // The protocols in this capture, as one-click filters.
  const protos = $derived.by(() => {
    const count = new Map<string, number>();
    for (const p of cap?.packets ?? []) count.set(p.proto, (count.get(p.proto) ?? 0) + 1);
    return [...count].sort((x, y) => y[1] - x[1]).slice(0, 8);
  });

  async function show(n: number) {
    if (open === n) return void (open = null);
    open = n;
    hex = [];
    try {
      const bytes = await api.readPcapPacket(notebook, src, n);
      const rows: string[] = [];
      for (let o = 0; o < Math.min(bytes.length, 2048); o += 16) {
        const part = bytes.slice(o, o + 16);
        const h = part.map((b) => b.toString(16).padStart(2, "0"));
        const text = part.map((b) => (b > 31 && b < 127 ? String.fromCharCode(b) : "·")).join("");
        rows.push(`${o.toString(16).padStart(4, "0")}  ${h.slice(0, 8).join(" ").padEnd(23)}  ${h.slice(8).join(" ").padEnd(23)}  ${text}`);
      }
      if (open === n) hex = rows;
    } catch (e) {
      hex = [String(e)];
    }
  }
</script>

{#if error}<p class="msg err">{error}</p>
{:else if !cap}<p class="msg">Reading {src}…</p>
{:else}
  <div class="pcap">
    <header>
      <span class="label">{src.split("/").pop()} · {hits.length === cap.packets.length ? "" : `${hits.length} of `}{cap.total} packets</span>
      <input bind:value={query} placeholder="Filter: tcp 10.0.0.2 -arp" aria-label="Filter packets" spellcheck="false" />
    </header>
    <div class="chips">
      {#each protos as [p, n] (p)}
        <button class:on={query.toLowerCase() === p.toLowerCase()} onclick={() => (query = query.toLowerCase() === p.toLowerCase() ? "" : p)}>{p} {n}</button>
      {/each}
    </div>
    <div class="scroll">
      <table>
        <thead><tr><th class="r">#</th><th class="r">Time</th><th>Source</th><th>Destination</th><th>Protocol</th><th class="r">Len</th><th>Info</th></tr></thead>
        <tbody>
          {#each hits.slice(0, limit) as p (p.n)}
            <tr class:open={open === p.n} onclick={() => show(p.n)}>
              <td class="r">{p.n}</td><td class="r">{p.t.toFixed(6)}</td><td>{p.src}</td><td>{p.dst}</td><td>{p.proto}</td><td class="r">{p.len}</td><td class="info">{p.info}</td>
            </tr>
            {#if open === p.n}
              <tr class="bytes"><td colspan="7"><pre>{hex.join("\n")}</pre></td></tr>
            {/if}
          {:else}
            <tr><td colspan="7">No packet matches.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if hits.length > limit}<button class="more label" onclick={() => (limit += 1000)}>Show more</button>{/if}
    {#if cap.total > cap.packets.length}<p class="msg">Only the first {cap.packets.length.toLocaleString("en")} packets are listed.</p>{/if}
  </div>
{/if}

<style>
  .pcap {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .msg {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .err {
    color: var(--error);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .label {
    text-transform: none;
  }
  input {
    width: 240px;
    height: 24px;
    padding: 0 8px;
    font-family: var(--font-code);
    font-size: 12px;
    color: var(--ink);
    background: var(--surface);
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chips button {
    font-family: var(--font-code);
    font-size: 11px;
    padding: 0 6px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    color: var(--text-muted);
  }
  .chips .on {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .scroll {
    max-height: 380px;
    overflow: auto;
    border: 1px solid var(--hairline);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-code);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    font-variant-ligatures: none;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface-inset);
    font-weight: 500;
    text-align: left;
  }
  th,
  td {
    padding: 2px 10px;
    border-bottom: 1px solid var(--hairline);
    white-space: nowrap;
  }
  .r {
    text-align: right;
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover td,
  .open td {
    background: var(--surface-inset);
  }
  .info {
    max-width: 420px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bytes {
    cursor: text;
  }
  pre {
    margin: 4px 0;
    font: inherit;
    user-select: text;
  }
  .more {
    align-self: flex-start;
    color: var(--accent);
  }
</style>
