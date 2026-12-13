"""Helpers for Tansu's `sympy`, `plot`, `schemdraw`, `loadflow` and `scpi` cells.

Tansu runs those cells in the notebook's Python kernel as
`import tansu_helpers as _tansu; _tansu.plot_cell("<cell text>", globals())`,
so they share variables (and notebook parameters) with `python` cells.
Plots need only numpy + matplotlib; SymPy and Schemdraw are imported on use.
"""

import ast

INK = "#1C1C1C"
RED = "#BC002D"


# ---------------------------------------------------------------- running ---

def _run(src, ns, name):
    """Run cell code; return (value of the last expression or assignment, has_value)."""
    tree = ast.parse(src, mode="exec")
    last = tree.body[-1] if tree.body else None
    if isinstance(last, ast.Expr):
        tree.body.pop()
        exec(compile(tree, name, "exec"), ns)
        return eval(compile(ast.Expression(last.value), name, "eval"), ns), True
    exec(compile(tree, name, "exec"), ns)
    if isinstance(last, ast.Assign) and len(last.targets) == 1 and isinstance(last.targets[0], ast.Name):
        return ns.get(last.targets[0].id), True
    return None, False


# ------------------------------------------------------------------ sympy ---

def sympy_cell(src, ns):
    import sympy
    from IPython.display import Math, display

    # SymPy names are available, but never replace the user's own variables.
    for k in getattr(sympy, "__all__", []):
        ns.setdefault(k, getattr(sympy, k))
    ns.setdefault("sympy", sympy)
    value, has = _run(src, ns, "<sympy>")
    if has and value is not None:
        display(Math(sympy.latex(value)))


# ------------------------------------------------------ transfer functions ---

def _np():
    import numpy as np
    return np


class TF:
    """A transfer function num(s)/den(s), coefficients highest power first.

    `s = TF([1, 0])` lets you write `G = 1 / (s*R*C + 1)`.
    """

    __array_ufunc__ = None  # numpy scalars hand arithmetic over to TF

    def __init__(self, num, den=(1.0,)):
        np = _np()
        num = np.trim_zeros(np.atleast_1d(np.asarray(num, dtype=float)), "f")
        den = np.trim_zeros(np.atleast_1d(np.asarray(den, dtype=float)), "f")
        if den.size == 0:
            raise ZeroDivisionError("transfer function with a zero denominator")
        if num.size == 0:
            num = np.zeros(1)
        self.num, self.den = num / den[0], den / den[0]

    @staticmethod
    def of(x):
        return x if isinstance(x, TF) else TF([float(x)])

    def __add__(self, o):
        np, o = _np(), TF.of(o)
        return TF(np.polyadd(np.polymul(self.num, o.den), np.polymul(o.num, self.den)),
                  np.polymul(self.den, o.den))

    __radd__ = __add__

    def __neg__(self):
        return TF(-self.num, self.den)

    def __sub__(self, o):
        return self + (-TF.of(o))

    def __rsub__(self, o):
        return TF.of(o) + (-self)

    def __mul__(self, o):
        np, o = _np(), TF.of(o)
        return TF(np.polymul(self.num, o.num), np.polymul(self.den, o.den))

    __rmul__ = __mul__

    def __truediv__(self, o):
        np, o = _np(), TF.of(o)
        return TF(np.polymul(self.num, o.den), np.polymul(self.den, o.num))

    def __rtruediv__(self, o):
        return TF.of(o) / self

    def __pow__(self, n):
        r = TF([1.0])
        for _ in range(abs(int(n))):
            r = r * self
        return r if n >= 0 else 1 / r

    def __call__(self, s):
        np = _np()
        return np.polyval(self.num, s) / np.polyval(self.den, s)

    def poles(self):
        return _np().roots(self.den)

    def zeros(self):
        return _np().roots(self.num)

    def __repr__(self):
        return f"TF(num={list(self.num)}, den={list(self.den)})"


def as_tf(g):
    """Accept a TF, (num, den), python-control TransferFunction or a SymPy expression in s."""
    if isinstance(g, TF):
        return g
    if isinstance(g, (tuple, list)) and len(g) == 2:
        return TF(g[0], g[1])
    if hasattr(g, "num") and hasattr(g, "den"):  # python-control
        return TF(g.num[0][0], g.den[0][0])
    try:
        import sympy
        if isinstance(g, sympy.Expr):
            s = sympy.Symbol("s")
            n, d = sympy.fraction(sympy.together(g))
            return TF([float(c) for c in sympy.Poly(n, s).all_coeffs()],
                      [float(c) for c in sympy.Poly(d, s).all_coeffs()])
    except ImportError:
        pass
    return TF.of(g)


def _expm(m):
    """Matrix exponential (scaling and squaring of a Taylor series)."""
    np = _np()
    norm = np.linalg.norm(m, 1)
    k = max(0, int(np.ceil(np.log2(norm))) + 1) if norm > 0 else 0
    x = m / 2 ** k
    e, term = np.eye(len(m)), np.eye(len(m))
    for i in range(1, 24):
        term = term @ x / i
        e = e + term
    for _ in range(k):
        e = e @ e
    return e


def step_response(g, t):
    """Unit-step response at times t (evenly spaced), via a state-space model."""
    np = _np()
    num, den = g.num, g.den
    n = len(den) - 1
    if n == 0:
        return np.full_like(t, num[-1] / den[0])
    if len(num) > n + 1:
        raise ValueError("step response needs a proper transfer function")
    num = np.concatenate([np.zeros(n + 1 - len(num)), num])
    d = num[0]
    c = (num[1:] - d * den[1:]).reshape(1, n)
    a = np.zeros((n, n))
    a[0, :] = -den[1:]
    a[1:, :-1] = np.eye(n - 1)
    aug = np.zeros((n + 1, n + 1))
    aug[:n, :n] = a
    aug[0, n] = 1.0
    e = _expm(aug * (t[1] - t[0]))
    ad, bd = e[:n, :n], e[:n, n:]
    x, y = np.zeros((n, 1)), np.empty_like(t)
    for i in range(len(t)):
        y[i] = (c @ x).item() + d
        x = ad @ x + bd
    return y


# ------------------------------------------------------------------- plots ---

def _eng(v):
    np = _np()
    if v == 0 or not np.isfinite(v):
        return f"{v:g} "
    e = int(np.floor(np.log10(abs(v)) / 3) * 3)
    e = max(-15, min(12, e))
    p = {-15: "f", -12: "p", -9: "n", -6: "µ", -3: "m", 0: "", 3: "k", 6: "M", 9: "G", 12: "T"}[e]
    return f"{v / 10 ** e:.4g} {p}"


def _freqs(g, opts):
    np = _np()
    pz = np.abs(np.concatenate([g.poles(), g.zeros()]))
    pz = pz[pz > 1e-12] / (2 * np.pi)
    lo = opts.get("f_min") or (pz.min() / 100 if pz.size else 0.01)
    hi = opts.get("f_max") or (pz.max() * 100 if pz.size else 100.0)
    return np.logspace(np.log10(lo), np.log10(hi), 800)


def _bode(plt, g, opts):
    np = _np()
    f = _freqs(g, opts)
    h = g(2j * np.pi * f)
    mag = 20 * np.log10(np.maximum(np.abs(h), 1e-300))
    ph = np.degrees(np.unwrap(np.angle(h)))
    fig, (a1, a2) = plt.subplots(2, 1, sharex=True, figsize=(6.4, 4.6))
    a1.semilogx(f, mag)
    a1.set_ylabel("|H| (dB)")
    a2.semilogx(f, ph)
    a2.set_ylabel("phase (°)")
    a2.set_xlabel("f (Hz)")
    below = np.nonzero(mag < mag[0] - 3)[0]
    if below.size and below[0] > 0:
        fc = f[below[0]]
        for ax in (a1, a2):
            ax.axvline(fc, ls="--", lw=0.8, color=RED)
        a1.annotate(f"−3 dB  {_eng(fc)}Hz", (fc, mag[0] - 3), xytext=(6, 6),
                    textcoords="offset points", color=RED)
    return fig


def _step(plt, g, opts):
    np = _np()
    p = g.poles()
    stable = p.size and np.all(p.real < 0)
    t_end = opts.get("t_end")
    if not t_end:
        slow = np.min(np.abs(p.real)) if stable else (np.max(np.abs(p)) if p.size else 1.0)
        t_end = (7.0 / slow) if stable else 10.0 / max(slow, 1e-9)
    t = np.linspace(0, t_end, 1200)
    y = step_response(g, t)
    fig, ax = plt.subplots(figsize=(6.4, 3.4))
    ax.plot(t, y)
    if stable:
        final = g(0).real
        ax.axhline(final, ls="--", lw=0.8, color=RED)
        ax.annotate(f"final {final:.4g}", (t[-1], final), xytext=(-70, 6),
                    textcoords="offset points", color=RED)
    ax.set_xlabel("t (s)")
    ax.set_ylabel("y(t)")
    return fig


def _pz_axes(ax):
    ax.axhline(0, color="#8C8580", lw=0.8)
    ax.axvline(0, color="#8C8580", lw=0.8)
    ax.set_xlabel("Re (rad/s)")
    ax.set_ylabel("Im (rad/s)")


def _pole_zero(plt, g, opts):
    fig, ax = plt.subplots(figsize=(4.8, 4.2))
    _pz_axes(ax)
    p, z = g.poles(), g.zeros()
    ax.scatter(p.real, p.imag, marker="x", s=60, color=RED, label="poles", zorder=3)
    if z.size:
        ax.scatter(z.real, z.imag, marker="o", s=50, facecolors="none", edgecolors=INK,
                   label="zeros", zorder=3)
    ax.legend()
    ax.margins(0.25)
    return fig


def _nyquist(plt, g, opts):
    np = _np()
    f = _freqs(g, opts)
    h = g(2j * np.pi * f)
    fig, ax = plt.subplots(figsize=(4.8, 4.2))
    _pz_axes(ax)
    ax.plot(h.real, h.imag, label="ω > 0")
    ax.plot(h.real, -h.imag, ls="--", lw=0.9, label="ω < 0")
    ax.plot([-1], [0], marker="+", ms=12, color=RED)
    ax.set_xlabel("Re")
    ax.set_ylabel("Im")
    ax.legend()
    return fig


def _root_locus(plt, g, opts):
    np = _np()
    k_max = opts.get("k_max") or 1e4
    ks = np.concatenate([[0], np.logspace(-4, np.log10(k_max), 700)])
    n = len(g.den)
    num = np.concatenate([np.zeros(n - len(g.num)), g.num]) if len(g.num) <= n else g.num
    pts = np.array([np.roots(np.polyadd(g.den, k * num)) for k in ks])
    fig, ax = plt.subplots(figsize=(4.8, 4.2))
    _pz_axes(ax)
    ax.plot(pts.real, pts.imag, ".", ms=1.6, color=INK)
    p, z = g.poles(), g.zeros()
    ax.scatter(p.real, p.imag, marker="x", s=60, color=RED, zorder=3)
    if z.size:
        ax.scatter(z.real, z.imag, marker="o", s=50, facecolors="none", edgecolors=RED, zorder=3)
    return fig


def _xy(plt, env, opts):
    np = _np()
    x = np.asarray(env["x"])
    ys = env["y"]
    fig, ax = plt.subplots(figsize=(6.4, 3.4))
    items = ys.items() if isinstance(ys, dict) else [(None, ys)]
    for label, y in items:
        y = np.asarray(y)
        for row in (y if y.ndim == 2 else [y]):
            ax.plot(x, row, label=label)
    if isinstance(ys, dict):
        ax.legend()
    if opts.get("logx"):
        ax.set_xscale("log")
    if opts.get("logy"):
        ax.set_yscale("log")
    return fig


PRESETS = {"bode": _bode, "step": _step, "pole-zero": _pole_zero, "pz": _pole_zero,
           "nyquist": _nyquist, "root-locus": _root_locus, "rlocus": _root_locus, "xy": None}
SYSTEM_NAMES = ("G", "H", "L", "sys", "T")


def plot_cell(src, ns):
    """First line: the preset (`bode`, `step`, `pole-zero`, `nyquist`, `root-locus`, `xy`).
    The rest is Python. `s` is the Laplace variable; the system is `G` (or H, L, sys, T).
    Options: f_min, f_max, t_end, k_max, title, xlabel, ylabel, logx, logy."""
    import matplotlib.pyplot as plt
    import numpy as np

    lines = src.splitlines()
    preset, body = None, ""
    for i, line in enumerate(lines):
        t = line.strip()
        if t and not t.startswith("#"):
            preset, body = t.lower(), "\n".join(lines[i + 1:])
            break
    if preset not in PRESETS:
        raise ValueError(f"plot: first line should be one of {', '.join(sorted(PRESETS))}, not {preset!r}")
    env = dict(ns)  # reads notebook variables, doesn't change them
    env.update(s=TF([1.0, 0.0]), tf=TF, np=np, pi=np.pi)
    exec(compile(body, "<plot>", "exec"), env)
    opts = {k: env.get(k) for k in ("f_min", "f_max", "t_end", "k_max", "logx", "logy")}
    if preset == "xy":
        if "x" not in env or "y" not in env:
            raise ValueError("plot xy: define x and y (y may be a dict of label: values)")
        fig = _xy(plt, env, opts)
    else:
        # Prefer a system defined in this cell over one from earlier cells.
        defined = [n for n in SYSTEM_NAMES if n in env and (n not in ns or env[n] is not ns[n])]
        present = [n for n in SYSTEM_NAMES if n in env]
        name = (defined or present or [None])[0]
        if name is None:
            raise ValueError("plot: define the system as G = … (e.g. G = 1 / (s*R*C + 1))")
        fig = PRESETS[preset](plt, as_tf(env[name]), opts)
    ax = fig.axes[0]
    if env.get("title"):
        ax.set_title(str(env["title"]), loc="left")
    if env.get("xlabel"):
        fig.axes[-1].set_xlabel(str(env["xlabel"]))
    if env.get("ylabel"):
        ax.set_ylabel(str(env["ylabel"]))
    fig.tight_layout()
    plt.show()


# --------------------------------------------------------------- schemdraw ---

def schemdraw_cell(src, ns):
    """Schemdraw code; `d` is a ready Drawing (`d += elm.Resistor()`), or make your own."""
    import schemdraw
    import schemdraw.elements as elm
    from IPython.display import display

    schemdraw.use("svg")
    schemdraw.config(color=INK, lw=1.4, fontsize=12, bgcolor="none")
    env = dict(ns)
    env.update(schemdraw=schemdraw, elm=elm, d=schemdraw.Drawing(show=False))
    exec(compile(src, "<schemdraw>", "exec"), env)
    drawings = [v for v in env.values() if isinstance(v, schemdraw.Drawing)]
    drawing = env["d"] if isinstance(env.get("d"), schemdraw.Drawing) else (drawings[-1] if drawings else None)
    if drawing is None:
        raise ValueError("schemdraw: nothing drawn (add elements to d)")
    svg = drawing.get_imagedata("svg")
    if isinstance(svg, bytes):
        svg = svg.decode("utf-8")
    display({"application/vnd.tansu.schematic+svg": svg, "text/plain": "<schematic>"}, raw=True)


# --------------------------------------------------------------- load flow ---

def loadflow_cell(src, ns):
    """pandapower code; `net` is an empty network and `pp` is pandapower.
    The power flow runs at the end, unless the cell ran one itself."""
    import pandapower as pp
    from IPython.display import HTML, display

    env = dict(ns)
    env.update(pp=pp, net=pp.create_empty_network())
    exec(compile(src, "<loadflow>", "exec"), env)
    net = env["net"]
    if not len(net.bus):
        raise ValueError("loadflow: add buses to `net` (pp.create_bus(net, vn_kv=20))")
    if not net.get("converged"):
        try:
            pp.runpp(net, numba=False)
        except pp.LoadflowNotConverged:
            raise ValueError("the power flow did not converge: check the slack bus, loads and line data") from None
    ns["net"] = net  # later python cells can use it

    v_min, v_max = env.get("v_min", 0.95), env.get("v_max", 1.05)

    def table(title, element, columns, check):
        res = net.get(f"res_{element}")
        if res is None or not len(res):
            return
        out = res[[c for c in columns if c in res]].round(4).rename(columns=columns)
        names = net[element]["name"].reindex(out.index)
        out.insert(0, "name", [n if isinstance(n, str) and n else f"{element} {i}" for i, n in names.items()])
        out["check"] = [check(res.loc[i]) for i in res.index]
        display(HTML(f"<p><b>{title}</b></p>{out.to_html(index=False, na_rep='')}"))

    def volts(r):
        return "low" if r.vm_pu < v_min else "high" if r.vm_pu > v_max else "ok"

    def load(r):
        return "overloaded" if r.loading_percent > 100 else "ok"

    table("Buses", "bus", {"vm_pu": "V (pu)", "va_degree": "angle (°)", "p_mw": "P (MW)", "q_mvar": "Q (Mvar)"}, volts)
    table("Lines", "line", {"p_from_mw": "P from (MW)", "q_from_mvar": "Q from (Mvar)", "i_ka": "I (kA)", "pl_mw": "loss (MW)", "loading_percent": "loading (%)"}, load)
    table("Transformers", "trafo", {"p_hv_mw": "P hv (MW)", "q_hv_mvar": "Q hv (Mvar)", "pl_mw": "loss (MW)", "loading_percent": "loading (%)"}, load)
    table("Slack", "ext_grid", {"p_mw": "P (MW)", "q_mvar": "Q (Mvar)"}, lambda r: "")
    loss = sum(net[f"res_{e}"]["pl_mw"].sum() for e in ("line", "trafo") if len(net[f"res_{e}"]))
    print(f"Losses {loss:.4g} MW")


# ------------------------------------------------------------- instruments ---

_VISA = {}  # one resource manager per backend


def _seconds(text):
    t = text.strip()
    for unit, k in (("ms", 1e-3), ("min", 60.0), ("s", 1.0)):
        if t.endswith(unit):
            return float(t[: -len(unit)]) * k
    return float(t)


def _stamp():
    import datetime
    return datetime.datetime.now().strftime("%Y%m%d-%H%M%S")


def _save_csv(name, header, rows, kind="csv"):
    """Write assets/<name>.csv (never over an older file) and show it."""
    import json
    import os
    import re
    from IPython.display import display

    base = re.sub(r"[^\w.-]+", "-", name).strip("-.") or "capture"
    os.makedirs("assets", exist_ok=True)
    n, path = 0, f"assets/{base}.csv"
    while os.path.exists(path):
        n += 1
        path = f"assets/{base}-{n}.csv"
    with open(path, "x", encoding="utf-8", newline="\n") as f:
        f.write(",".join(header) + "\n")
        for r in rows:
            f.write(",".join(repr(v) if isinstance(v, float) else str(v).replace(",", ";") for v in r) + "\n")
    display({"application/vnd.tansu.file+json": json.dumps({"kind": kind, "path": path}), "text/plain": path}, raw=True)
    print(f"Saved {path}")


def _waveform(inst, ch, idn):
    """(times, volts) of one scope channel, in the maker's dialect."""
    maker = idn.split(",")[0].upper()
    if "TEKTRONIX" in maker:
        inst.write(f"DATA:SOURCE CH{ch}")
        inst.write("DATA:ENC RIBINARY;WIDTH 1")
        dx, x0, dy, off, zero = (float(inst.query(f"WFMPRE:{q}?")) for q in ("XINCR", "XZERO", "YMULT", "YOFF", "YZERO"))
        raw = inst.query_binary_values("CURVE?", datatype="b")
        y = [(v - off) * dy + zero for v in raw]
    elif "SIGLENT" in maker:
        inst.write("CHDR OFF")
        num = lambda q: float(inst.query(q).split()[-1].rstrip("VSa/s"))
        vdiv, ofst, rate = num(f"C{ch}:VDIV?"), num(f"C{ch}:OFST?"), num("SARA?")
        raw = inst.query_binary_values(f"C{ch}:WF? DAT2", datatype="b")
        dx, x0 = 1.0 / rate, 0.0
        y = [v * vdiv / 25.0 - ofst for v in raw]
    else:  # Rigol and Keysight share these commands, with a different scaling
        rigol = "RIGOL" in maker
        inst.write(f":WAV:SOUR CHAN{ch}")
        if rigol:
            inst.write(":WAV:MODE NORM")
        inst.write(":WAV:FORM BYTE")
        p = [float(v) for v in inst.query(":WAV:PRE?").split(",")]
        dx, x0, dy, yo, yr = p[4], p[5], p[7], p[8], p[9]
        raw = inst.query_binary_values(":WAV:DATA?", datatype="B")
        y = [(v - yo - yr) * dy if rigol else (v - yr) * dy + yo for v in raw]
    return [x0 + i * dx for i in range(len(y))], y


def scpi_cell(src, ns):
    """Talk to an instrument, one line at a time.

        resource = USB0::0x1AB1::0x04CE::DS1ZA1::INSTR    (leave out to list what is connected)
        timeout  = 5 s                                    backend = @py      (optional)
        *IDN?                                             a query prints its answer
        VOLT {vout}                                       {name} takes a notebook variable
        wait 0.5 s
        repeat 20 every 0.5 s: MEAS:VOLT?, MEAS:CURR?     a table, saved in assets/
        waveform 1                                        a scope channel, saved in assets/
    """
    import re
    import time
    import pyvisa

    config, steps = {}, []
    for n, raw in enumerate(src.splitlines(), 1):
        line = re.sub(r"(^|\s)#(?!\d).*$", "", raw).strip()
        if not line:
            continue
        m = re.match(r"(resource|timeout|backend)\s*=\s*(.+)$", line, re.I)
        if m:
            config[m[1].lower()] = m[2].strip()
        else:
            steps.append((n, line))

    backend = config.get("backend", "")
    if backend not in _VISA:
        try:
            _VISA[backend] = pyvisa.ResourceManager(backend)
        except (ValueError, OSError):
            if backend:
                raise
            _VISA[backend] = pyvisa.ResourceManager("@py")  # no NI/Keysight VISA installed
    rm = _VISA[backend]
    if "resource" not in config:
        found = rm.list_resources()
        print("Connected instruments:" if found else "No instruments found. Check the cable, the driver and that the instrument is on.")
        for r in found:
            print(f"  resource = {r}")
        return

    def fill(text):
        def value(m):
            if m[1] not in ns:
                raise NameError(f"{{{m[1]}}} isn't defined in this notebook")
            v = ns[m[1]]
            return f"{v:g}" if isinstance(v, float) else str(v)
        return re.sub(r"\{(\w+)\}", value, text)

    inst = rm.open_resource(config["resource"])
    try:
        inst.timeout = 1000 * _seconds(config.get("timeout", "5 s"))
        inst.read_termination = "\n"
        inst.write_termination = "\n"
        idn = inst.query("*IDN?").strip()
        print(idn)
        for n, line in steps:
            line = fill(line)
            if line.upper() == "*IDN?":
                continue  # already shown
            m = re.match(r"wait\s+(.+)$", line, re.I)
            if m:
                time.sleep(_seconds(m[1]))
                continue
            m = re.match(r"repeat\s+(\d+)(?:\s+every\s+([^:]+?))?\s*:\s*(.+)$", line, re.I)
            if m:
                count, every = int(m[1]), _seconds(m[2] or "0")
                queries = [q.strip() for q in m[3].split(",") if q.strip()]
                if not all(q.endswith("?") for q in queries):
                    raise ValueError(f"line {n}: repeat takes queries, which end in ?")
                rows, t0 = [], time.monotonic()
                for k in range(count):
                    time.sleep(max(0.0, t0 + k * every - time.monotonic()))
                    t = round(time.monotonic() - t0, 4)
                    row = [t]
                    for q in queries:
                        a = inst.query(q).strip()
                        try:
                            row.append(float(a))
                        except ValueError:
                            row.append(a)
                    rows.append(row)
                _save_csv(f"scpi-{_stamp()}", ["time (s)", *(q.rstrip("?") for q in queries)], rows)
                continue
            m = re.match(r"waveform\s+(?:ch(?:an(?:nel)?)?)?\s*(\d)$", line, re.I)
            if m:
                t, y = _waveform(inst, m[1], idn)
                _save_csv(f"scope-ch{m[1]}-{_stamp()}", ["Time (s)", f"CH{m[1]} (V)"], zip(t, y), "scope")
                continue
            if "?" in line:
                print(f"{line}  →  {inst.query(line).strip()}")
            else:
                inst.write(line)
                print(line)
    finally:
        inst.close()
