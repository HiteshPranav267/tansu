// The graph view, laid out like a circuit board: each folder is a chip, each
// notebook in it is a pin (with a pad on both sides of the chip), and each
// link is a trace that runs in the channels between the chips.
//
// Two traces never share a track, so every link can be followed by eye.

export interface LinkGraph {
  notes: string[];
  links: [number, number][];
  missing: [string, string[]][];
}

export interface Pin {
  /** Position in `graph.notes`. */
  note: number;
  path: string;
  name: string;
  y: number;
  /** Number of notebooks it is linked with. */
  degree: number;
}

export interface Chip {
  /** Vault folder, e.g. `MSc/DSP`. */
  folder: string;
  workspace: string;
  title: string;
  x: number;
  y: number;
  w: number;
  h: number;
  pins: Pin[];
}

export interface Trace {
  a: number;
  b: number;
  d: string;
}

export interface Board {
  width: number;
  height: number;
  chips: Chip[];
  traces: Trace[];
}

export const PIN_H = 24;
export const HEAD_H = 30;
export const CHIP_W = 230;
const CHIP_PAD = 8;
const ROW_GAP = 26;
const TRACK = 8;
const CHANNEL_MARGIN = 18;
const EDGE = 24;

const baseName = (path: string) => (path.split("/").pop() ?? path).replace(/\.tansu$|\.md$/i, "");

/** Where a pin is: its chip's column and its height. */
interface Spot {
  col: number;
  y: number;
}

/** A straight run that needs its own track: in channel `lane`, from..to. */
interface Run {
  from: number;
  to: number;
  track: number;
}

/** Give every run a track so that runs on the same track never overlap. */
function assignTracks(runs: Run[]): number {
  const ends: number[] = [];
  // Short runs first inside a lane would scatter them; by start is optimal.
  for (const r of [...runs].sort((p, q) => p.from - q.from || p.to - q.to)) {
    let t = ends.findIndex((end) => end < r.from);
    if (t < 0) t = ends.push(0) - 1;
    ends[t] = r.to;
    r.track = t;
  }
  return ends.length;
}

/** A path through right angles, each corner cut at 45° like a PCB trace. */
export function chamfered(points: [number, number][], cut = 6): string {
  const p = points.filter((q, i) => i === 0 || q[0] !== points[i - 1][0] || q[1] !== points[i - 1][1]);
  let d = `M${p[0][0]} ${p[0][1]}`;
  for (let i = 1; i < p.length; i++) {
    const [x, y] = p[i];
    const next = p[i + 1];
    if (!next) {
      d += `L${x} ${y}`;
      continue;
    }
    const [px, py] = p[i - 1];
    const before = Math.abs(x - px) + Math.abs(y - py);
    const after = Math.abs(next[0] - x) + Math.abs(next[1] - y);
    const c = Math.min(cut, before / 2, after / 2);
    const inX = Math.sign(x - px);
    const inY = Math.sign(y - py);
    const outX = Math.sign(next[0] - x);
    const outY = Math.sign(next[1] - y);
    d += `L${x - inX * c} ${y - inY * c}L${x + outX * c} ${y + outY * c}`;
  }
  return d;
}

/**
 * Place the chosen notebooks and route their links. `columns` is how many
 * chips fit side by side.
 */
export function layout(graph: LinkGraph, show: (path: string) => boolean, columns: number, linkedOnly = false): Board {
  const visible = graph.notes.map(show);
  const links = graph.links.filter(([a, b]) => visible[a] && visible[b]);
  const degree = graph.notes.map(() => 0);
  for (const [a, b] of links) {
    degree[a]++;
    degree[b]++;
  }

  const folders = new Map<string, number[]>();
  graph.notes.forEach((path, i) => {
    if (!visible[i] || (linkedOnly && degree[i] === 0)) return;
    const folder = path.split("/").slice(0, -1).join("/");
    folders.set(folder, [...(folders.get(folder) ?? []), i]);
  });

  // Chips go into the shortest column, in vault order.
  const cols = Math.max(1, Math.min(columns, folders.size));
  const heights = Array.from({ length: cols }, () => 0);
  const spots = new Map<number, Spot>();
  const placed: (Chip & { col: number })[] = [];
  for (const [folder, notes] of [...folders].sort(([a], [b]) => a.localeCompare(b))) {
    const col = heights.indexOf(Math.min(...heights));
    const h = HEAD_H + notes.length * PIN_H + CHIP_PAD;
    const y = heights[col];
    heights[col] += h + ROW_GAP;
    const parts = folder.split("/");
    placed.push({
      folder,
      workspace: parts[0],
      title: parts.slice(1).join(" / ") || parts[0],
      col,
      x: 0,
      y,
      w: CHIP_W,
      h,
      pins: notes.map((note, k) => {
        const py = y + HEAD_H + k * PIN_H + PIN_H / 2;
        spots.set(note, { col, y: py });
        return { note, path: graph.notes[note], name: baseName(graph.notes[note]), y: py, degree: degree[note] };
      }),
    });
  }

  // Channel i runs down the left of column i; channel `cols` is at the right.
  const lanes: Run[][] = Array.from({ length: cols + 1 }, () => []);
  const bus: Run[] = [];
  const routes = links
    .filter(([a, b]) => spots.has(a) && spots.has(b))
    .map(([a, b]) => {
      let [p, q] = [spots.get(a)!, spots.get(b)!];
      if (p.col > q.col) [p, q] = [q, p];
      const inLane = (lane: number, y1: number, y2: number): Run => {
        const r = { from: Math.min(y1, y2), to: Math.max(y1, y2), track: 0 };
        lanes[lane].push(r);
        return r;
      };
      if (q.col - p.col <= 1) {
        // Same or next column: one run in the channel right of `p`.
        const lane = p.col + 1;
        return { a, b, p, q, lane, run: inLane(lane, p.y, q.y) };
      }
      // Further away: up to the bus above the chips, across, and down again.
      const across = { from: p.col + 1, to: q.col, track: 0 };
      bus.push(across);
      return { a, b, p, q, across, up: inLane(p.col + 1, -1, p.y), down: inLane(q.col, -1, q.y) };
    });

  const widths = lanes.map((runs) => assignTracks(runs) * TRACK + CHANNEL_MARGIN * 2);
  const top = EDGE + (bus.length ? assignTracks(bus) * TRACK + CHANNEL_MARGIN : 0);
  // The outer channels are only margins unless something runs in them.
  widths[0] = EDGE;
  if (!lanes[cols].length) widths[cols] = EDGE;

  const colX: number[] = [];
  const laneX: number[] = [];
  let x = 0;
  for (let i = 0; i <= cols; i++) {
    laneX.push(x);
    x += widths[i];
    if (i < cols) {
      colX.push(x);
      x += CHIP_W;
    }
  }
  const track = (lane: number, r: Run) => laneX[lane] + CHANNEL_MARGIN + TRACK * (r.track + 0.5);

  const traces = routes.map((r): Trace => {
    const y1 = r.p.y + top;
    const y2 = r.q.y + top;
    const from = colX[r.p.col] + CHIP_W;
    if (r.run) {
      const tx = track(r.lane, r.run);
      const to = r.p.col === r.q.col ? from : colX[r.q.col];
      return { a: r.a, b: r.b, d: chamfered([[from, y1], [tx, y1], [tx, y2], [to, y2]]) };
    }
    const x1 = track(r.p.col + 1, r.up!);
    const x2 = track(r.q.col, r.down!);
    const by = EDGE + TRACK * (r.across!.track + 0.5);
    return { a: r.a, b: r.b, d: chamfered([[from, y1], [x1, y1], [x1, by], [x2, by], [x2, y2], [colX[r.q.col], y2]]) };
  });

  return {
    width: x,
    height: top + Math.max(0, ...heights) - (folders.size ? ROW_GAP : 0) + EDGE,
    traces,
    chips: placed.map(({ col, ...c }) => ({
      ...c,
      x: colX[col],
      y: c.y + top,
      pins: c.pins.map((p) => ({ ...p, y: p.y + top })),
    })),
  };
}

/** A notebook and everything it is linked with. */
export function netOf(graph: LinkGraph, note: number): Set<number> {
  const net = new Set([note]);
  for (const [a, b] of graph.links) {
    if (a === note) net.add(b);
    if (b === note) net.add(a);
  }
  return net;
}
