---
title: Counter Testbench
tags: [verilog, self-study]
workspace: Personal
---

# Counter Testbench

A 4-bit up-counter with synchronous reset, and a small testbench that dumps a VCD.
The counter wraps at $N_{max} = 2^n - 1 = 15$.

```systemverilog {#c-91bd top=tb_counter}
module counter #(parameter int N = 4) (
  input  logic         clk,
  input  logic         rst,
  output logic [N-1:0] q
);
  always_ff @(posedge clk)
    if (rst) q <= '0;
    else     q <= q + 1'b1;
endmodule

module tb_counter;
  logic clk = 0, rst = 1;
  logic [3:0] q;
  counter dut (.clk, .rst, .q);

  always #5 clk = ~clk;

  initial begin
    $dumpfile("dump.vcd");
    $dumpvars(0, tb_counter);
    #12 rst = 0;
    #200 $finish;
  end
endmodule
```

The expected timing, drawn by hand:

```wavedrom {#c-02aa}
{ signal: [
  { name: "clk", wave: "p......." },
  { name: "rst", wave: "10......" },
  { name: "q",   wave: "x.====.=", data: ["0", "1", "2", "3", "4"] }
]}
```

+++

## Reset FSM

```mermaid {#c-5e21}
stateDiagram-v2
  [*] --> RESET
  RESET --> COUNT: rst = 0
  COUNT --> COUNT: clk
  COUNT --> RESET: rst = 1
```

A captured run is saved with the notebook: [[vcd:assets/counter.vcd]]

> [!trap]
> `q <= q + 1` with a 1-bit literal is fine here, but mixing widths in comparisons
> (`q == 16`) silently never matches for a 4-bit `q`.

Q: What causes metastability? :: A: A setup or hold time violation on a flip-flop input, so the output settles late or to an undefined level.

Q: Blocking or non-blocking assignments in `always_ff`? :: A: Non-blocking (`<=`).

- [ ] Add an assertion that `q` never skips a value
