---
title: Bench Session
tags: [lab, hardware]
workspace: MSc
---

# Bench Session

Files from the bench, each shown with its own viewer. The data is made up for trying things out.

## Scope

A 5 kHz square wave into 1 kΩ and 22 nF. Put cursor A on the rising edge, then Shift+click
where CH2 reaches 2.09 V to read the time constant.

[[scope:assets/rc-step.csv]]

## Logic analyser

I²C write to the display at address `0x3C`:

[[logic:assets/i2c-oled.sr]]

## Serial monitor

```serial {#c-8a01}
port =
baud = 115200
```

## S-parameters

A third-order low-pass filter with its corner at 1 GHz.

[[sparam:assets/lpf-1ghz.s2p]]

## Packets

[[pcap:assets/board-boot.pcap]]

## Mounting bracket

[[3d:assets/bracket.stl]]
