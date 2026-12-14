import { test } from "node:test";
import assert from "node:assert/strict";
import { countChanges, diffLines, diffSteps, hunks } from "../src/lib/diff.ts";
import { chamfered, layout, netOf, type LinkGraph } from "../src/lib/graph/layout.ts";

/** Small repeatable random numbers. */
function random(seed: number) {
  return () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
}

test("a diff rebuilds both texts and is as short as possible", () => {
  const r = random(7);
  for (let n = 0; n < 300; n++) {
    const make = () => Array.from({ length: Math.floor(r() * 12) }, () => "abc"[Math.floor(r() * 3)]);
    const [a, b] = [make(), make()];
    const steps = diffSteps(a, b);
    assert.deepEqual(steps.filter((s) => s[0] !== "add").map((s) => a[s[1]]), a);
    assert.deepEqual(steps.filter((s) => s[0] !== "del").map((s) => b[s[2]]), b);
    // The longest common subsequence, the slow and obvious way.
    const l = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
    for (let i = a.length - 1; i >= 0; i--)
      for (let j = b.length - 1; j >= 0; j--)
        l[i][j] = a[i] === b[j] ? l[i + 1][j + 1] + 1 : Math.max(l[i + 1][j], l[i][j + 1]);
    assert.equal(steps.filter((s) => s[0] === "same").length, l[0][0], `${a} → ${b}`);
  }
});

test("changed lines show which words changed", () => {
  const rows = diffLines("one\nR = 10 kΩ here\nend\n", "one\nR = 12 kΩ here\nend");
  assert.deepEqual(rows.map((r) => r.kind), ["same", "del", "add", "same"]);
  assert.deepEqual(rows[1].parts.filter((p) => p.mark).map((p) => p.text), ["10"]);
  assert.deepEqual(rows[2].parts.filter((p) => p.mark).map((p) => p.text), ["12"]);
  assert.deepEqual([rows[3].a, rows[3].b], [3, 3]);
  assert.deepEqual(countChanges(rows), { added: 1, removed: 1 });
  assert.equal(diffLines("", "").length, 0);
  assert.deepEqual(diffLines("a\r\nb", "a\nb").map((r) => r.kind), ["same", "same"]);
});

test("long unchanged stretches are folded", () => {
  const a = Array.from({ length: 40 }, (_, i) => `line ${i}`);
  const b = a.with(20, "changed completely, all of it");
  const h = hunks(diffLines(a.join("\n"), b.join("\n")), 2);
  assert.deepEqual(h.map((r) => r?.kind ?? "gap"), ["gap", "same", "same", "del", "add", "same", "same", "gap"]);
  assert.deepEqual(hunks(diffLines("a", "a")), []);
});

test("a very different pair of big files still finishes", () => {
  const a = Array.from({ length: 6000 }, (_, i) => `a${i}`).join("\n");
  const b = Array.from({ length: 6000 }, (_, i) => `b${i}`).join("\n");
  const t = performance.now();
  assert.equal(diffLines(a, b).length, 12000);
  assert.ok(performance.now() - t < 5000);
});

function sample(folders: number, per: number, links: number): LinkGraph {
  const r = random(folders + links);
  const notes: string[] = [];
  for (let f = 0; f < folders; f++) for (let n = 0; n < per; n++) notes.push(`W${f % 3}/F${f}/N${n}.tansu`);
  const seen = new Set<string>();
  while (seen.size < links) {
    const a = Math.floor(r() * notes.length);
    const b = Math.floor(r() * notes.length);
    if (a < b) seen.add(`${a},${b}`);
  }
  return { notes, links: [...seen].map((s) => s.split(",").map(Number) as [number, number]), missing: [] };
}

test("board: chips don't overlap and traces stay out of them", () => {
  for (const cols of [1, 2, 3, 5]) {
    const g = sample(9, 4, 40);
    const b = layout(g, () => true, cols);
    assert.equal(b.traces.length, 40);
    assert.equal(b.chips.reduce((n, c) => n + c.pins.length, 0), 36);
    for (const p of b.chips)
      for (const q of b.chips)
        assert.ok(p === q || p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y);
    for (const t of b.traces) {
      const pts = [...t.d.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]);
      for (let i = 1; i < pts.length; i++) {
        const [mx, my] = [(pts[i][0] + pts[i - 1][0]) / 2, (pts[i][1] + pts[i - 1][1]) / 2];
        assert.ok(mx >= 0 && mx <= b.width && my >= 0 && my <= b.height);
        for (const c of b.chips)
          assert.ok(!(mx > c.x && mx < c.x + c.w && my > c.y && my < c.y + c.h), `cols ${cols}: trace through ${c.folder}`);
      }
    }
  }
});

test("board: no two vertical runs lie on top of each other", () => {
  const b = layout(sample(12, 5, 60), () => true, 4);
  const runs = b.traces.flatMap((t) => {
    const pts = [...t.d.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]);
    return pts.slice(1).flatMap((p, i) =>
      p[0] === pts[i][0] ? [{ x: p[0], from: Math.min(p[1], pts[i][1]), to: Math.max(p[1], pts[i][1]), t }] : [],
    );
  });
  for (const p of runs)
    for (const q of runs)
      if (p.t !== q.t && p.x === q.x) assert.ok(p.to <= q.from || q.to <= p.from);
});

test("board: filters, nets and corners", () => {
  const g: LinkGraph = { notes: ["A/x.md", "A/y.md", "B/z.tansu"], links: [[0, 2]], missing: [] };
  assert.deepEqual(layout(g, () => true, 3, true).chips.flatMap((c) => c.pins.map((p) => p.name)), ["x", "z"]);
  assert.equal(layout(g, (p) => p.startsWith("A"), 3).traces.length, 0);
  assert.deepEqual([...netOf(g, 0)], [0, 2]);
  assert.equal(layout({ notes: [], links: [], missing: [] }, () => true, 3).chips.length, 0);
  assert.equal(chamfered([[0, 0], [10, 0], [10, 20]], 4), "M0 0L6 0L10 4L10 20");
  assert.equal(chamfered([[0, 0], [10, 0], [10, 0], [20, 0]], 4), "M0 0L6 0L14 0L20 0");
});
