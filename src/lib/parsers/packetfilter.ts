import type { Packet } from "../api";

/**
 * Filter words, all of which must match: `tcp`, `10.0.0.2`, `len>100`, `-arp`
 * (not ARP). A plain word is looked for in every column.
 */
export function packetFilter(query: string): (p: Packet) => boolean {
  const tests = query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w && w !== "-")
    .map((word) => {
      const not = word.startsWith("-");
      const w = not ? word.slice(1) : word;
      const cmp = w.match(/^(len|t)(<=|>=|<|>|=)([\d.]+)$/);
      const test = (p: Packet): boolean => {
        if (cmp) {
          const v = cmp[1] === "len" ? p.len : p.t;
          const n = Number(cmp[3]);
          return { "<": v < n, ">": v > n, "=": v === n, "<=": v <= n, ">=": v >= n }[cmp[2]] ?? false;
        }
        return `${p.src} ${p.dst} ${p.proto} ${p.info}`.toLowerCase().includes(w);
      };
      return not ? (p: Packet) => !test(p) : test;
    });
  return (p) => tests.every((t) => t(p));
}
