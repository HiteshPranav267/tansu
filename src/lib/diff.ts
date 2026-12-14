// Comparing two versions of a notebook line by line, and the changed lines
// word by word.

export interface Row {
  kind: "same" | "del" | "add";
  /** Line numbers (from 1) in the old and the new text. */
  a: number | null;
  b: number | null;
  /** The line in pieces; `mark` is set on the words that changed. */
  parts: { text: string; mark: boolean }[];
}

type Step = ["same" | "del" | "add", number, number];

/** More differences than this and the middle is shown as replaced. */
const MAX_EDITS = 2000;

/**
 * Myers' algorithm: the shortest list of deletions and insertions that turns
 * `a` into `b`. Steps hold positions in `a` and `b`.
 */
export function diffSteps(a: string[], b: string[]): Step[] {
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let enda = a.length;
  let endb = b.length;
  while (enda > start && endb > start && a[enda - 1] === b[endb - 1]) {
    enda--;
    endb--;
  }
  const out: Step[] = [];
  for (let i = 0; i < start; i++) out.push(["same", i, i]);
  out.push(...middle(a.slice(start, enda), b.slice(start, endb)).map(([k, x, y]): Step => [k, x + start, y + start]));
  for (let i = enda; i < a.length; i++) out.push(["same", i, i - enda + endb]);
  return out;
}

function middle(a: string[], b: string[]): Step[] {
  const [n, m] = [a.length, b.length];
  const replaced = (): Step[] => [
    ...a.map((_, i): Step => ["del", i, 0]),
    ...b.map((_, i): Step => ["add", n, i]),
  ];
  if (n === 0 || m === 0) return replaced();
  // v[k] is how far along `a` we get on diagonal k = x - y with d edits.
  const limit = Math.min(n + m, MAX_EDITS);
  let v = new Map<number, number>([[1, 0]]);
  const trail: Map<number, number>[] = [];
  let found = -1;
  for (let d = 0; d <= limit && found < 0; d++) {
    trail.push(new Map(v));
    for (let k = -d; k <= d; k += 2) {
      const down = k === -d || (k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1));
      let x = down ? (v.get(k + 1) ?? 0) : (v.get(k - 1) ?? 0) + 1;
      let y = x - k;
      while (x < n && y < m && a[x] === b[y]) {
        x++;
        y++;
      }
      v.set(k, x);
      if (x >= n && y >= m) {
        found = d;
        break;
      }
    }
  }
  if (found < 0) return replaced();
  // Walk back from the end to the start.
  const back: Step[] = [];
  let [x, y] = [n, m];
  for (let d = found; d >= 0; d--) {
    v = trail[d];
    const k = x - y;
    const down = k === -d || (k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1));
    const pk = down ? k + 1 : k - 1;
    const px = d === 0 ? 0 : (v.get(pk) ?? 0);
    const py = d === 0 ? 0 : px - pk;
    while (x > px && y > py) back.push(["same", --x, --y]);
    if (d > 0) back.push(down ? ["add", x, --y] : ["del", --x, y]);
  }
  return back.reverse();
}

const words = (s: string) => s.match(/[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu) ?? [];

/** Mark the words that differ between an old and a new line. */
function compareLine(a: string, b: string): [Row["parts"], Row["parts"]] {
  const [wa, wb] = [words(a), words(b)];
  const plain: [Row["parts"], Row["parts"]] = [[{ text: a, mark: false }], [{ text: b, mark: false }]];
  if (wa.length > 400 || wb.length > 400) return plain;
  const steps = diffSteps(wa, wb);
  const same = steps.reduce((n, [k, i]) => n + (k === "same" && wa[i].trim() ? wa[i].length : 0), 0);
  // Two unrelated lines: marking almost every word tells nothing.
  if (same * 3 < Math.max(a.length, b.length)) return plain;
  const left: Row["parts"] = [];
  const right: Row["parts"] = [];
  const add = (to: Row["parts"], text: string, mark: boolean) => {
    const last = to.at(-1);
    if (last && last.mark === mark) last.text += text;
    else to.push({ text, mark });
  };
  for (const [k, i, j] of steps) {
    if (k !== "add") add(left, wa[i], k === "del");
    if (k !== "del") add(right, wb[j], k === "add");
  }
  return [left, right];
}

export function diffLines(oldText: string, newText: string): Row[] {
  const split = (t: string) => (t ? t.replace(/\r\n/g, "\n").replace(/\n$/, "").split("\n") : []);
  const [a, b] = [split(oldText), split(newText)];
  const steps = diffSteps(a, b);
  const rows: Row[] = [];
  for (let i = 0; i < steps.length; ) {
    if (steps[i][0] === "same") {
      const [, x, y] = steps[i++];
      rows.push({ kind: "same", a: x + 1, b: y + 1, parts: [{ text: a[x], mark: false }] });
      continue;
    }
    // A run of changes: all deletions first, then the insertions, paired up.
    const dels: number[] = [];
    const adds: number[] = [];
    for (; i < steps.length && steps[i][0] !== "same"; i++) {
      if (steps[i][0] === "del") dels.push(steps[i][1]);
      else adds.push(steps[i][2]);
    }
    const pairs = dels.map((x, n) => (n < adds.length ? compareLine(a[x], b[adds[n]]) : null));
    dels.forEach((x, n) =>
      rows.push({ kind: "del", a: x + 1, b: null, parts: pairs[n]?.[0] ?? [{ text: a[x], mark: false }] }),
    );
    adds.forEach((y, n) =>
      rows.push({ kind: "add", a: null, b: y + 1, parts: pairs[n]?.[1] ?? [{ text: b[y], mark: false }] }),
    );
  }
  return rows;
}

/** Only the changes and `context` lines around them; `null` marks a gap. */
export function hunks(rows: Row[], context = 3): (Row | null)[] {
  const keep = rows.map(() => false);
  rows.forEach((r, i) => {
    if (r.kind === "same") return;
    for (let j = Math.max(0, i - context); j <= Math.min(rows.length - 1, i + context); j++) keep[j] = true;
  });
  const out: (Row | null)[] = [];
  let gap = false;
  rows.forEach((r, i) => {
    if (keep[i]) {
      if (gap) out.push(null);
      out.push(r);
    }
    gap = !keep[i];
  });
  if (gap && out.length) out.push(null);
  return out;
}

export function countChanges(rows: Row[]): { added: number; removed: number } {
  return {
    added: rows.filter((r) => r.kind === "add").length,
    removed: rows.filter((r) => r.kind === "del").length,
  };
}
