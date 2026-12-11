---
title: RC Filter
tags: [analog, filters]
workspace: MSc
---

# RC Filter

A first-order RC low-pass [@sedra2015]. Move the sliders: the calculation, the Bode plot
and the step response follow. Values are saved with the notebook. Buffer it with
an [[part:LM358]] when the load is heavy.

```param {#c-7e01}
R = slider(100Ω, 100kΩ, 10kΩ, log)
C = slider(1nF, 10µF, 100nF, log)
order = select(1, 2, 3)
```

Cut-off for {{R}} and {{C}}: hover {{f_c}} or {{V_T}} for library cards.
Inline control: {{R_load = slider(1kΩ, 1megΩ, 100kΩ, log)}}

```calc {#c-7e02}
# time constant and cut-off
tau = R * C
f_c = 1 / (2 pi tau)
f_c(R, C) -> kHz
R_par = R || R_load
I = 3.3 V / R -> mA
V_T
```

## Response

```plot {#c-7e03}
bode
G = (1 / (s*R*C + 1)) ** int(order)
title = f"{int(order)}-pole RC, R = {R:.3g} Ω, C = {C:.3g} F"
```

```plot {#c-7e04}
step
G = (1 / (s*R*C + 1)) ** int(order)
```

## Symbolic

```sympy {#c-7e05}
s, R_, C_ = symbols("s R C", positive=True)
H = 1 / (1 + s * R_ * C_)
simplify(abs(H.subs(s, I * symbols("omega", positive=True))))
```

## Circuit

```schemdraw {#c-7e06}
d += elm.SourceSin().up().label("$v_{in}$")
d += elm.Resistor().right().label("R")
d.push()
d += elm.Capacitor().down().label("C")
d += elm.Line().left()
d.pop()
d += elm.Line().right(1.5)
d += elm.Dot(open=True).label("$v_{out}$", "right")
```

## SPICE

The same filter in ngspice. The AC sweep below was saved from an earlier run:
[[spice:assets/rc-ac.raw]]

```spice {#c-7e07}
RC low-pass
V1 in 0 AC 1
R1 in out {R}
C1 out 0 {C}
.ac dec 40 10 10meg
.end
```

## Typesetting

```latex {#c-7e08}
The transfer function is
\[
  H(s) = \frac{1}{1 + sRC}, \qquad f_c = \frac{1}{2\pi RC}.
\]
```
