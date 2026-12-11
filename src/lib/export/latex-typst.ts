// LaTeX maths (as written in notes, rendered by KaTeX) → Typst maths, for
// PDF export. Covers what engineering notes use: fractions, roots, scripts,
// Greek, operators, accents, text, matrices and cases. Anything unknown is
// kept as upright text, so a strange command never breaks the export.

const SYMBOLS: Record<string, string> = {
  alpha: "alpha", beta: "beta", gamma: "gamma", delta: "delta", epsilon: "epsilon.alt", varepsilon: "epsilon",
  zeta: "zeta", eta: "eta", theta: "theta", vartheta: "theta.alt", iota: "iota", kappa: "kappa", lambda: "lambda",
  mu: "mu", nu: "nu", xi: "xi", pi: "pi", varpi: "pi.alt", rho: "rho", varrho: "rho.alt", sigma: "sigma",
  varsigma: "sigma.alt", tau: "tau", upsilon: "upsilon", phi: "phi.alt", varphi: "phi", chi: "chi", psi: "psi",
  omega: "omega", Gamma: "Gamma", Delta: "Delta", Theta: "Theta", Lambda: "Lambda", Xi: "Xi", Pi: "Pi",
  Sigma: "Sigma", Upsilon: "Upsilon", Phi: "Phi", Psi: "Psi", Omega: "Omega",
  cdot: "dot", times: "times", div: "div", pm: "plus.minus", mp: "minus.plus", le: "<=", leq: "<=", ge: ">=",
  geq: ">=", ne: "!=", neq: "!=", approx: "approx", equiv: "equiv", propto: "prop", sim: "tilde.op",
  simeq: "tilde.eq", cong: "tilde.equiv", ll: "<<", gg: ">>", infty: "infinity", to: "->", rightarrow: "->",
  Rightarrow: "=>", leftarrow: "<-", Leftarrow: "arrow.l.double", leftrightarrow: "<->", Leftrightarrow: "<=>",
  iff: "<==>", implies: "==>", mapsto: "|->", longrightarrow: "-->", longleftarrow: "<--",
  longleftrightarrow: "<-->", Longrightarrow: "==>", Longleftarrow: "<==", Longleftrightarrow: "<==>",
  rightleftharpoons: "harpoons.rtlb", hookrightarrow: "arrow.r.hook", nearrow: "arrow.tr", searrow: "arrow.br", partial: "partial", nabla: "nabla", sum: "sum", prod: "product",
  int: "integral", iint: "integral.double", oint: "integral.cont", ldots: "dots", dots: "dots", cdots: "dots.c",
  vdots: "dots.v", ddots: "dots.down", angle: "angle", in: "in", notin: "in.not", subset: "subset",
  subseteq: "subset.eq", supset: "supset", cup: "union", cap: "sect", emptyset: "emptyset", forall: "forall",
  exists: "exists", neg: "not", land: "and", lor: "or", oplus: "xor", otimes: "times.circle", parallel: "parallel",
  perp: "perp", circ: "circle.stroked.tiny", degree: "degree", ell: "ell", hbar: "planck.reduce", Re: "Re",
  Im: "Im", star: "star", ast: "ast", bullet: "bullet", prime: "prime", langle: "angle.l", rangle: "angle.r",
  lfloor: "floor.l", rfloor: "floor.r", lceil: "ceil.l", rceil: "ceil.r", vert: "bar.v", mid: "bar.v",
  lvert: "bar.v", rvert: "bar.v", Vert: "bar.v.double", "|": "bar.v.double", uparrow: "arrow.t",
  downarrow: "arrow.b", leftharpoonup: "harpoon.lt", top: "top", bot: "bot", therefore: "therefore",
};

const FUNCS = new Set([
  "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "log", "ln",
  "lg", "exp", "max", "min", "sup", "inf", "lim", "limsup", "liminf", "arg", "det", "dim", "ker", "gcd", "deg",
  "Pr", "mod",
]);

const ACCENTS: Record<string, string> = {
  hat: "hat", widehat: "hat", bar: "overline", overline: "overline", vec: "arrow", dot: "dot", ddot: "dot.double",
  tilde: "tilde", widetilde: "tilde", underline: "underline", overrightarrow: "arrow", check: "caron",
  breve: "breve", mathbf: "bold", boldsymbol: "bold", bm: "bold", mathit: "italic", mathcal: "cal",
  mathbb: "bb", mathfrak: "frak", mathsf: "sans", mathtt: "mono",
};

const SPACES: Record<string, string> = { ",": "thin", ":": "med", ";": "med", ">": "med", "!": "", " ": "space", quad: "quad", qquad: "wide" };

type Tok = { t: "cmd"; v: string } | { t: "ch"; v: string } | { t: "open" } | { t: "close" };

function lex(src: string): Tok[] {
  const out: Tok[] = [];
  for (let i = 0; i < src.length; i++) {
    const c = src[i];
    if (c === "\\") {
      const m = src.slice(i + 1).match(/^([A-Za-z]+|.)/);
      if (!m) break;
      out.push({ t: "cmd", v: m[1] });
      i += m[1].length;
      // `\alpha x`: the space only ends the command name.
      if (/^[A-Za-z]/.test(m[1])) while (src[i + 1] === " ") i++;
    } else if (c === "{") out.push({ t: "open" });
    else if (c === "}") out.push({ t: "close" });
    else if (c === "%") {
      while (i < src.length && src[i] !== "\n") i++;
    } else out.push({ t: "ch", v: c });
  }
  return out;
}

const quote = (s: string) => `"${s.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;

class Conv {
  i = 0;
  toks: Tok[];
  constructor(toks: Tok[]) {
    this.toks = toks;
  }

  /** Convert until a closing brace (or the end). */
  seq(stopAtEnd?: string): string {
    const parts: string[] = [];
    let letters = "";
    const flush = () => {
      if (letters) parts.push(letters.split("").join(" "));
      letters = "";
    };
    while (this.i < this.toks.length) {
      const tok = this.toks[this.i];
      if (tok.t === "close") break;
      if (tok.t === "cmd" && tok.v === "end" && stopAtEnd) break;
      if (tok.t === "ch" && /[A-Za-z]/.test(tok.v)) {
        letters += tok.v;
        this.i++;
        continue;
      }
      flush();
      // Numbers stay together: 30, 2.5.
      if (tok.t === "ch" && /[0-9]/.test(tok.v)) {
        let num = "";
        while (this.i < this.toks.length) {
          const t = this.toks[this.i];
          if (t.t !== "ch" || !/[0-9.]/.test(t.v)) break;
          num += t.v;
          this.i++;
        }
        parts.push(num);
        continue;
      }
      parts.push(this.atom());
    }
    flush();
    return parts.filter((p) => p !== "").join(" ");
  }

  /** One group `{…}` or single token, converted. */
  arg(): string {
    const tok = this.toks[this.i];
    if (!tok) return '""';
    if (tok.t === "open") {
      this.i++;
      const inner = this.seq();
      this.i++; // the closing brace
      return inner || '""';
    }
    if (tok.t === "ch" && /[A-Za-z]/.test(tok.v)) {
      this.i++;
      return tok.v;
    }
    return this.atom();
  }

  /** Raw text of a `{…}` group (for \text, \begin names). */
  rawArg(): string {
    if (this.toks[this.i]?.t !== "open") return "";
    this.i++;
    let depth = 1;
    let s = "";
    while (this.i < this.toks.length) {
      const tok = this.toks[this.i++];
      if (tok.t === "open") depth++;
      if (tok.t === "close" && --depth === 0) break;
      s += tok.t === "ch" ? tok.v : tok.t === "cmd" ? (tok.v.length === 1 ? tok.v : `\\${tok.v}`) : tok.t === "open" ? "{" : "}";
    }
    return s;
  }

  /** A script after ^ or _: plain words become upright text (V_out). */
  script(): string {
    const tok = this.toks[this.i];
    if (tok?.t === "open") {
      const save = this.i;
      const raw = this.rawArg();
      if (/^[A-Za-z]{2,}$/.test(raw)) return quote(raw);
      this.i = save;
    }
    if (tok?.t === "cmd" && tok.v === "circ") {
      this.i++;
      return "degree";
    }
    const a = this.arg();
    return /^[A-Za-z0-9.]+$/.test(a) && a.length === 1 ? a : `(${a})`;
  }

  atom(): string {
    const tok = this.toks[this.i++];
    if (tok.t === "open") {
      const inner = this.seq();
      this.i++;
      return inner;
    }
    if (tok.t === "close") return "";
    if (tok.t === "ch") {
      const c = tok.v;
      if (c === "^" || c === "_") {
        const s = this.script();
        return s === "degree" && c === "^" ? "degree" : `${c}${s}`;
      }
      if (c === "~") return "space";
      if (c === "/") return "\\/";
      if (c === ",") return '","';
      if (c === '"' || c === "#" || c === "$") return `\\${c}`;
      if (c === "&") return "&";
      if (c === "'") return "'";
      if (/\s/.test(c)) return "";
      return c;
    }
    const v = tok.v;
    if (v === "\\") return "\\";
    if (v in SPACES) return SPACES[v];
    if (v === "{" || v === "}") return `\\${v}`;
    if (v === "%" || v === "&" || v === "#" || v === "_" || v === "$") return quote(v);
    if (v in SYMBOLS) return SYMBOLS[v];
    if (FUNCS.has(v)) return v === "mod" ? '"mod"' : v;
    if (v === "frac" || v === "dfrac" || v === "tfrac" || v === "cfrac") return `frac(${this.arg()}, ${this.arg()})`;
    if (v === "binom") return `binom(${this.arg()}, ${this.arg()})`;
    if (v === "sqrt") {
      if (this.toks[this.i]?.t === "ch" && (this.toks[this.i] as { v: string }).v === "[") {
        this.i++;
        let n = "";
        while (this.i < this.toks.length && !(this.toks[this.i].t === "ch" && (this.toks[this.i] as { v: string }).v === "]")) n += this.atom();
        this.i++;
        return `root(${n}, ${this.arg()})`;
      }
      return `sqrt(${this.arg()})`;
    }
    if (v === "text" || v === "textrm" || v === "mathrm" || v === "textbf" || v === "textit" || v === "operatorname" || v === "mbox") {
      const raw = this.rawArg();
      if (v === "operatorname") return `op(${quote(raw)})`;
      if (v === "textbf") return `bold(${quote(raw)})`;
      return quote(raw);
    }
    if (v in ACCENTS) return `${ACCENTS[v]}(${this.arg()})`;
    if (v === "left" || v === "right" || v === "big" || v === "Big" || v === "bigg" || v === "Bigg" || v === "bigl" || v === "bigr") {
      const d = this.toks[this.i];
      if (d?.t === "ch" && d.v === ".") {
        this.i++;
        return "";
      }
      return ""; // the delimiter itself follows and is converted normally
    }
    if (v === "begin") return this.env(this.rawArg());
    if (v === "nonumber" || v === "notag" || v === "displaystyle" || v === "limits" || v === "label") {
      if (v === "label") this.rawArg();
      return "";
    }
    return quote(`\\${v}`);
  }

  /** \begin{…}…\end{…}: matrices, cases, aligned. */
  env(name: string): string {
    const body = this.seq("end");
    if (this.toks[this.i]?.t === "cmd") {
      this.i++;
      this.rawArg();
    }
    // Row breaks are a lone `\` (escapes like `\/` have no space after).
    const rows = body.split(/\s*\\(?=\s|$)\s*/).filter((r) => r.trim());
    const delim: Record<string, string> = { pmatrix: '"("', bmatrix: '"["', vmatrix: '"|"', Bmatrix: '"{"', matrix: "none" };
    if (name in delim) {
      return `mat(delim: ${delim[name]}, ${rows.map((r) => r.split(/\s*&\s*/).join(", ")).join("; ")})`;
    }
    if (name === "cases") return `cases(${rows.join(", ")})`;
    // aligned, align, gathered, split, array…: Typst lines up `&` itself.
    return rows.join(" \\ ");
  }
}

export function latexToTypst(src: string): string {
  const toks = lex(src.trim());
  const c = new Conv(toks);
  let out = "";
  // A stray closing brace: skip it and carry on.
  for (;;) {
    out += ` ${c.seq()}`;
    if (c.i >= toks.length) break;
    c.i++;
  }
  // Scripts attach to what comes right before them: `f_c`, not `f _c`.
  return out.replace(/\s+/g, " ").replace(/ ([_^])/g, "$1").trim();
}
