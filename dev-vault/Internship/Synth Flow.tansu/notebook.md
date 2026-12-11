---
title: Synth Flow
tags: [flow, logs]
workspace: Internship
---

# Synth Flow

A flow cell runs a TCL script (tclsh, or Vivado in batch mode when it is
installed). Its log opens in the log viewer; reports written to
`$env(TANSU_OUT)` are collected below it. Timing terms follow [@bhasker2009];
the clock-crossing checks follow [@cummings2008; @weste2010].

```flow {#c-91a1}
set out $env(TANSU_OUT)
puts "INFO: \[Synth 8-7079\] Multithreading enabled for synth_design"
puts "WARNING: \[Synth 8-7129\] Port clk_en in module uart_tx is either unconnected or has no load"
puts "CRITICAL WARNING: \[Constraints 18-1056\] Clock 'sys_clk' completely overrides clock 'clk_in'"
set f [open "$out/utilization.rpt" w]
puts $f "| Site Type | Used | Available | Util% |"
puts $f "| LUT       |  412 |     20800 |  1.98 |"
puts $f "| FF        |  518 |     41600 |  1.25 |"
puts $f "WARNING: 2 unplaced IO ports"
close $f
puts "INFO: \[Common 17-206\] Exiting synth_design"
```

Yesterday's run, pasted:

```log {#c-91a2}
INFO: [Synth 8-6157] synthesizing module 'top'
WARNING: [Synth 8-6014] Unused sequential element cnt_reg was removed.
ERROR: [Synth 8-439] module 'fifo_async' not found
CRITICAL WARNING: [Timing 38-282] The design failed to meet the timing requirements.
INFO: [Common 17-83] Releasing license: Synthesis
synth_design failed
```

The full simulator log from the regression is an asset: [[log:assets/sim.log]]
