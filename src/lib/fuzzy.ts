// A small fuzzy matcher for the command palette: every query character must
// appear in order; consecutive runs and word starts score higher.

export function fuzzyScore(query: string, text: string): number | null {
  const q = query.toLowerCase().replace(/\s+/g, "");
  if (!q) return 0;
  const t = text.toLowerCase();
  let score = 0;
  let ti = 0;
  let run = 0;
  for (const ch of q) {
    const found = t.indexOf(ch, ti);
    if (found < 0) return null;
    const wordStart = found === 0 || /[\s/_\-.:]/.test(t[found - 1]);
    run = found === ti ? run + 1 : 1;
    score += 1 + run * 2 + (wordStart ? 4 : 0) - Math.min(found - ti, 5) * 0.3;
    ti = found + 1;
  }
  // Prefer shorter texts and an exact substring.
  if (t.includes(query.toLowerCase())) score += 10;
  return score - t.length * 0.02;
}

/** Filter and sort `items` by fuzzy score on `key(item)`. Letters scattered
 *  across a long text score low and are dropped (about 3 points per letter). */
export function fuzzyFilter<T>(query: string, items: T[], key: (item: T) => string, limit = 50): T[] {
  if (!query.trim()) return items.slice(0, limit);
  const min = query.replace(/\s+/g, "").length * 3;
  return items
    .map((item) => ({ item, s: fuzzyScore(query, key(item)) }))
    .filter((x): x is { item: T; s: number } => x.s !== null && x.s >= min)
    .sort((a, b) => b.s - a.s)
    .slice(0, limit)
    .map((x) => x.item);
}
