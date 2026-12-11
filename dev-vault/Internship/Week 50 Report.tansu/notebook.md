---
title: "Week 50 Report"
tags: [weekly]
workspace: Internship
week: 2026-W50
---

# Week 50 Report

7 Dec – 13 Dec 2026 · compiled from 5 daily logs

## Done

- Set up the lint flow for the UART block
- Read the AXI4-Lite section of the bus spec
- Reset style agreed: synchronous, active low
- Testbench skeleton for the register slave
- Write the AXI-Lite register slave
- First directed tests pass (read, write, back-to-back)
- Got access to the synthesis server
- Read the CDC guidelines document
- Constrained-random sequences for the slave
- Weekly sync with the team

## In progress

- Nothing logged.

## Blockers

- Waiting for access to the shared synthesis server

## Next week

- [ ] Ask the team which reset style they use (sync or async)
- [ ] Run a first synthesis once the server access is ready
- [ ] Coverage report for the register slave @due(2026-12-16)
- [ ] Prepare the weekly report for Friday
- [ ] Start the SPI master block

## Results

> [!result]
> Register slave passes 12/12 directed tests — Write followed by read on every register; byte strobes checked.

> [!result]
> First synthesis: 1,284 cells, worst slack +0.42 ns at 200 MHz

## Daily logs

- [[2026-12-07 Daily Log]] · Mon
- [[2026-12-08 Daily Log]] · Tue
- [[2026-12-09 Daily Log]] · Wed
- [[2026-12-10 Daily Log]] · Thu
- [[2026-12-11 Daily Log]] · Fri
