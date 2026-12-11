---
title: Week 03 Report
tags: [weekly-report, verification]
workspace: Internship
due: 2026-12-11
---

# Week 03 Report

**Week:** 7–11 Dec 2026 · **Project:** UART block verification

## Done

- [x] Wrote the UART TX sequence and scoreboard @due(2026-12-08)
- [x] Fixed the baud-rate divider off-by-one found in regression @due(2026-12-09)

> [!result]
> Regression: **142 / 144** tests passing (98.6 %). Code coverage on `uart_tx` is up from 71 % to 89 %.

## In progress

- [ ] Parity error injection test @due(2026-12-11)
- [ ] Coverage closure for the FIFO-full corner case

## Blockers

> [!todo]
> Waiting on the updated register map from the design team before the RX tests can start.

## Next week

- [ ] Start RX path tests @due(2026-12-16)
- [ ] Send this report to my manager @due(2026-12-11)

```tcl {#c-3b10}
# Quick check of the divider value used in the testbench
set clk_hz 50000000
set baud   115200
puts "divider = [expr {round(double($clk_hz) / (16 * $baud))}]"
```

| Test group | Pass | Fail |
|---|---|---|
| TX basic | 48 | 0 |
| TX parity | 30 | 2 |
| Loopback | 64 | 0 |

Background maths for the filter on the RX line: [[MSc/DSP/Lecture 05#Z-transform]].

Nightly regression this week:

[[csv:assets/regression.csv]]
