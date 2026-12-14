// Small text helpers. The notebook parser itself lives in Rust (src-tauri/src/notebook).

/** A random id. `crypto.randomUUID` would do, but the iPhone's web view lacks it here. */
export function randomId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Split `---` YAML front matter from the body. */
export function splitFrontMatter(source: string): { front: string; body: string } {
  const m = source.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/);
  return m ? { front: m[1], body: source.slice(m[0].length) } : { front: "", body: source };
}

export function frontMatterTitle(front: string): string | null {
  const m = front.match(/^title:\s*(.+)$/m);
  return m ? m[1].trim().replace(/^["']|["']$/g, "") : null;
}

/** Rough word count of prose: skips front matter, fenced code and maths. */
export function countWords(source: string): number {
  const { body } = splitFrontMatter(source);
  const prose = body.replace(/```[\s\S]*?```/g, " ").replace(/\$\$[\s\S]*?\$\$/g, " ");
  return prose.split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length;
}

/** Number of fenced code / special cells. */
export function countFences(source: string): number {
  return (source.match(/^```\S/gm) ?? []).length;
}
