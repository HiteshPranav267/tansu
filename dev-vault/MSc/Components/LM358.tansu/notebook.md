---
title: LM358
tags: [component, op-amp]
workspace: MSc
type: part
part: LM358
---

# LM358

Dual general-purpose op-amp that runs from a single supply; inputs work down to the negative rail.

![8-pin DIP pinout](assets/pinout.svg)

| Parameter | Typical |
|---|---|
| Supply | 3–32 V single, ±1.5–±16 V |
| Gain-bandwidth | ≈ 0.7–1 MHz |
| Slew rate | 0.3 V/µs |
| Input offset | 2–3 mV |
| Supply current | ≈ 0.7 mA (both amps) |
| Output swing | 0 V to V+ − 1.5 V |

## Notes

- Not rail-to-rail at the output: it swings to within about 1.5 V of V+.
- Crossover distortion at low load currents; add a pull-down if it matters.
- Fine as a buffer for the [[RC Filter]] at audio frequencies.
