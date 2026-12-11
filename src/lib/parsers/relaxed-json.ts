// WaveDrom sources are "relaxed JSON": unquoted keys, single quotes, trailing
// commas, comments. WaveDrom itself evaluates them as JavaScript; we can't
// (and shouldn't) run eval, so convert to strict JSON and use JSON.parse.

export function parseRelaxedJson(src: string): unknown {
  let out = "";
  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    // Comments
    if (c === "/" && src[i + 1] === "/") {
      while (i < n && src[i] !== "\n") i++;
      continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      const end = src.indexOf("*/", i + 2);
      i = end < 0 ? n : end + 2;
      continue;
    }
    // Strings: re-quote single-quoted ones
    if (c === '"' || c === "'") {
      let s = "";
      i++;
      while (i < n && src[i] !== c) {
        if (src[i] === "\\" && i + 1 < n) {
          s += src[i] + src[i + 1];
          i += 2;
        } else {
          s += src[i] === '"' ? '\\"' : src[i];
          i++;
        }
      }
      i++;
      out += `"${s}"`;
      continue;
    }
    // Bare identifiers used as keys: quote them
    if (/[A-Za-z_$]/.test(c)) {
      let j = i;
      while (j < n && /[\w$]/.test(src[j])) j++;
      const word = src.slice(i, j);
      let k = j;
      while (k < n && /\s/.test(src[k])) k++;
      out += src[k] === ":" || !["true", "false", "null"].includes(word) ? `"${word}"` : word;
      i = j;
      continue;
    }
    // Trailing commas before } or ]
    if (c === ",") {
      let k = i + 1;
      while (k < n && /\s/.test(src[k])) k++;
      if (src[k] === "}" || src[k] === "]") {
        i++;
        continue;
      }
    }
    out += c;
    i++;
  }
  return JSON.parse(out);
}
