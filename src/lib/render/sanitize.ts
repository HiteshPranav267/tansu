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

// ---- SVG drawings (schematics) ----------------------------------------------

const SVG_TAGS = new Set([
  "svg", "g", "path", "line", "polyline", "polygon", "rect", "circle", "ellipse", "text", "tspan", "defs",
  "title", "desc", "marker", "clippath", "lineargradient", "stop",
]);
const SVG_ATTRS = new Set([
  "d", "x", "y", "x1", "x2", "y1", "y2", "cx", "cy", "r", "rx", "ry", "width", "height", "points", "viewbox",
  "transform", "fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin", "stroke-dasharray",
  "font-family", "font-size", "font-weight", "text-anchor", "dominant-baseline", "opacity", "id", "class",
  "xmlns", "preserveaspectratio", "style", "markerwidth", "markerheight", "refx", "refy", "orient",
  "clip-path", "offset", "stop-color",
]);
// Only drawing properties survive in style="…"; nothing that loads anything.
const STYLE_PROPS = /^(fill|stroke|stroke-width|stroke-linecap|stroke-linejoin|stroke-dasharray|font-family|font-size|font-weight|font-style|text-anchor|dominant-baseline|opacity|fill-opacity|stroke-opacity|background-color)$/;

/**
 * Clean an SVG for inline display and draw `ink` in the theme's text colour
 * (`currentColor`), so a schematic is dark on Washi and light on Blueprint.
 */
export function sanitizeSvg(svg: string, ink = "#1c1c1c"): string {
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
  const root = doc.documentElement;
  if (root.nodeName.toLowerCase() !== "svg" || doc.querySelector("parsererror")) return "";
  const inkRe = new RegExp(ink.replace("#", "#?"), "gi");
  const recolor = (v: string) => v.replace(inkRe, "currentColor").replace(/\bblack\b/gi, "currentColor");
  const walk = (el: Element) => {
    for (const child of [...el.children]) {
      if (!SVG_TAGS.has(child.nodeName.toLowerCase())) {
        child.remove();
        continue;
      }
      walk(child);
    }
    for (const a of [...el.attributes]) {
      const name = a.name.toLowerCase();
      if (!SVG_ATTRS.has(name) || /url\s*\(|javascript:/i.test(a.value)) {
        el.removeAttribute(a.name);
        continue;
      }
      if (name === "style") {
        const kept = a.value
          .split(";")
          .map((d) => d.split(":").map((x) => x.trim()))
          .filter(([k, v]) => k && v !== undefined && STYLE_PROPS.test(k.toLowerCase()))
          .map(([k, v]) => `${k}:${recolor(v)}`);
        el.setAttribute("style", kept.join(";"));
      } else if (name === "fill" || name === "stroke") {
        el.setAttribute(a.name, recolor(a.value));
      }
    }
  };
  walk(root);
  return new XMLSerializer().serializeToString(root);
}
