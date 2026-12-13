---
title: Signals and Devices
tags: [dsp, toolkits]
workspace: MSc
---

# Signals and Devices

## Elliptic low-pass

```filter {#c-f001}
design = elliptic
band   = lowpass
fs     = 48 kHz
f1     = 5 kHz
order  = 5
ripple = 0.5
atten  = 60
bits   = 12
```

## Equiripple band-pass

```filter {#c-f002}
design     = fir-equiripple
band       = bandpass
fs         = 48 kHz
f1         = 4 kHz
f2         = 9 kHz
taps       = 61
transition = 2 kHz
```

## Constellation

```comms {#c-f003}
type = constellation
mod  = 16qam
ebn0 = 14
```

## Eye diagram

```comms {#c-f004}
type    = eye
levels  = 2
ebn0    = 24
rolloff = 0.5
```

## Bit error rate

```comms {#c-f005}
type = ber
mod  = 16qam
```

## Array pattern

```antenna {#c-f006}
type    = array
freq    = 2.4 GHz
n       = 8
spacing = 0.5
steer   = 60
floor   = -40
```

## MOSFET

```device {#c-f007}
type = nmos
w    = 10 µm
l    = 1 µm
vgs  = 0.8..1.8 step 0.2
```

## pn junction

```device {#c-f008}
type = pn
na   = 1e17
nd   = 1e16
bias = 0.3 V
```

## On the bench

Lists what is connected when you press Run. Needs PyVISA.

```scpi {#c-f009}
*IDN?
```

```trace {#c-f010}
current = 2 A
rise    = 10
copper  = 1
length  = 50 mm
```

```calc {#c-f011}
e24(4.8 kΩ)
divider(12 V, 27 kΩ, 10 kΩ)
trace_width(2 A, 10, 35 µm)
```
