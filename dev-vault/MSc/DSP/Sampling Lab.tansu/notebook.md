---
title: Sampling Lab
tags: [dsp, lab]
workspace: MSc
---

# Sampling Lab

Sample a 5 Hz sine at $f_s = 50$ Hz and look at what aliasing does when
$f_s$ drops below the Nyquist rate $2 f_{max}$. Variables stay alive between
cells because Python runs in a Jupyter kernel.

```python {#c-5a10}
import numpy as np

f, fs, T = 5.0, 50.0, 1.0
t = np.arange(0, T, 1 / fs)
x = np.sin(2 * np.pi * f * t)
print(f"{len(t)} samples, max {x.max():.3f}")
```

```python {#c-5a11}
import matplotlib.pyplot as plt

tt = np.linspace(0, T, 2000)
plt.figure(figsize=(7, 2.6))
plt.plot(tt, np.sin(2 * np.pi * f * tt), lw=1, label="continuous")
plt.stem(t, x, basefmt=" ", label="samples")
plt.xlabel("t (s)")
plt.legend(loc="upper right")
plt.show()
```

The aliased frequency for $f_s = 8$ Hz is $|f - f_s| = 3$ Hz:

```python {#c-5a12}
fs_low = 8.0
abs(f - fs_low)
```

Measured alias frequencies from the bench, typed straight into a table cell:

```table {#c-5a13}
fs_hz,expected_hz,measured_hz
50,5,5.0
12,5,5.1
8,3,2.9
6,1,1.0
```

+++

## Tooling checks

Shell, PowerShell and Tcl cells run as subprocesses in the notebook folder.

```shell {#c-5a20}
echo "running in: $(basename "$PWD")"
ls
```

```powershell {#c-5a21}
"{0:N2} kB in assets" -f ((Get-ChildItem assets -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1KB)
```

```tcl {#c-5a22}
set fs 50.0
puts [format "Ts = %.1f ms" [expr {1000.0 / $fs}]]
```

The same sampling grid in C++, compiled and run with g++:

```cpp {#c-5a23}
#include <cmath>
#include <cstdio>
#include <numbers>

int main() {
    const double f = 5.0, fs = 8.0;
    for (int n = 0; n < 4; ++n)
        std::printf("x[%d] = %+.3f\n", n, std::sin(2 * std::numbers::pi * f * n / fs));
}
```
