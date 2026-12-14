---
title: Digital Design
tags: [rtl, toolkits]
workspace: MSc
---

# Digital Design

Cells that replace the usual pile of scratch paper. Click one to edit its text.

## Register map

```regmap {#c-d001}
name  = UART
width = 32
base  = 0x40000000

CTRL    0x00  RW        Control
  EN      0      RW  0      Enable
  MODE    2:1    RW  0b01   Mode
  PARITY  4:3    RW  0      Parity
  DIV     31:16  RW  0x1B   Baud rate divider
STATUS  0x04  RO        Status
  BUSY    0      RO  0      Transmitter is busy
  DONE    1      W1C 0      Frame sent
  LEVEL   11:8   RO  0      Characters in the FIFO
```

## State machine

```fsm {#c-d002}
name     = arbiter
encoding = onehot
inputs   = req[1:0], done
outputs  = grant[1:0], busy
reset    = IDLE

IDLE : busy = 0
GNT0 : busy = 1, grant = 1
GNT1 : busy = 1, grant = 2
IDLE -> GNT0 : req[0]
IDLE -> GNT1 : req[1]
GNT0 -> IDLE : done
GNT1 -> IDLE : done
```

## Number formats

```numfmt {#c-d003}
value = 0x3F800000
width = 32
```

```numfmt {#c-d004}
value = -3.25 as q8.8
```

## Timing report

[[report:assets/timing.rpt]]
