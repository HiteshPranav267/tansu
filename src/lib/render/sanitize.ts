// Kernel HTML (pandas tables etc.) is shown inline, so clean it first:
// only plain structural tags survive, with no scripts, styles, events or links.
// DOMParser builds a detached document, so nothing in it runs while we read it.

const TAGS = new Set([
  "table", "thead", "tbody", "tfoot", "tr", "th", "td", "caption", "colgroup", "col",
  "div", "span", "p", "br", "hr", "b", "strong", "i", "em", "u", "s", "sub", "sup",
  "code", "pre", "small", "ul", "ol", "li", "dl", "dt", "dd", "h1", "h2", "h3", "h4", "h5", "h6",
]);
const ATTRS = new Set(["colspan", "rowspan", "align", "title"]);

export function sanitizeHtml(html: string): string {
  const doc = new DOMParser().parseFromString(`<div>${html}</div>`, "text/html");
  const root = doc.body.firstElementChild;
  if (!root) return "";
  clean(root);
  return root.innerHTML;
}

function clean(el: Element) {
  for (const child of [...el.children]) {
    const tag = child.tagName.toLowerCase();
    if (!TAGS.has(tag)) {
      // Unknown or dangerous: drop scripts/styles entirely, unwrap the rest.
      if (["script", "style", "iframe", "object", "embed", "template", "svg", "math", "link", "meta"].includes(tag)) {
        child.remove();
        continue;
      }
      clean(child);
      child.replaceWith(...child.childNodes);
      continue;
    }
    for (const a of [...child.attributes]) {
      if (!ATTRS.has(a.name.toLowerCase())) child.removeAttribute(a.name);
    }
    clean(child);
  }
}

/** Remove terminal colour codes (IPython tracebacks are full of them). */
export function stripAnsi(text: string): string {
  // eslint-disable-next-line no-control-regex
  return text.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");
}

/** Apply carriage returns the way a terminal would (progress bars). */
export function applyCarriageReturns(text: string): string {
  text = text.replace(/\r\n/g, "\n"); // Windows line endings are not overwrites
  if (!text.includes("\r")) return text;
  return text
    .split("\n")
    .map((line) => {
      const parts = line.split("\r");
      return parts.filter((p, i) => p !== "" || i === parts.length - 1).pop() ?? "";
    })
    .join("\n");
}
