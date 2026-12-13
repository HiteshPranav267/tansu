---
title: Power and Machines
tags: [power, toolkits]
workspace: MSc
---

# Power and Machines

## Buck converter

```converter {#c-e001}
type     = buck
vin      = 12 V
vout     = 5 V
iout     = 2 A
fsw      = 500 kHz
ripple_i = 30
ripple_v = 1
vd       = 0.5 V
rds_on   = 20 mΩ
dcr      = 20 mΩ
t_sw     = 30 ns
```

## Phasors

```phasor {#c-e002}
V = 230 V ∠ 0
Z = 3 + j4 Ω
I = V / Z
S = V * conj(I)
```

An unbalanced set split into its sequence components:

```phasor {#c-e003}
Va = 100 V ∠ 0
Vb = 80 V ∠ -130
Vc = 110 V ∠ 115
Vs = seq(Va, Vb, Vc)
```

## Per unit

```perunit {#c-e004}
s_base = 100 MVA
v_base = 132 kV
z      = 8.7 + j34.8
```

## Induction motor

```motor {#c-e005}
type  = induction
v     = 460 V
f     = 60 Hz
poles = 4
r1    = 0.641 Ω
x1    = 1.106 Ω
r2    = 0.332 Ω
x2    = 0.464 Ω
xm    = 26.3 Ω
p_rot = 1.1 kW
slip  = 2.2
```

## Transformer

```transformer {#c-e006}
s = 15 kVA
```

## Battery pack

```battery {#c-e007}
chemistry = li-ion
s         = 13
p         = 4
capacity  = 2.6 Ah
load      = 350 W
```

## Load flow

Needs pandapower. Press Run.

```loadflow {#c-e008}
grid = pp.create_bus(net, vn_kv=110, name="Grid")
hub  = pp.create_bus(net, vn_kv=20, name="Station")
far  = pp.create_bus(net, vn_kv=20, name="Factory")
pp.create_ext_grid(net, grid, vm_pu=1.02)
pp.create_transformer(net, grid, hub, std_type="25 MVA 110/20 kV")
pp.create_line(net, hub, far, length_km=12, std_type="NAYY 4x150 SE", name="Feeder")
pp.create_load(net, far, p_mw=4, q_mvar=1.2)
```

## LTspice

[[ltspice:assets/rc-step.asc]]

[[ltspice:assets/rc-step.raw]]
