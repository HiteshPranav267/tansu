---
title: "Lecture 05: The Z-transform"
tags: [dsp, z-transform, exam]
workspace: MSc
---

# Lecture 05: The Z-transform

The Z-transform does for discrete-time signals what the Laplace transform does for
continuous ones: it turns difference equations into algebra.

## Z-transform

> [!def]
> The (two-sided) Z-transform of a sequence $x[n]$ is
> $$X(z) = \sum_{n=-\infty}^{\infty} x[n]\, z^{-n}$$
> defined for the values of $z$ where the sum converges: the **region of convergence** (ROC).

For a causal exponential $x[n] = a^n u[n]$:

$$
X(z) = \sum_{n=0}^{\infty} \left(a z^{-1}\right)^n = \frac{1}{1 - a z^{-1}}, \qquad |z| > |a|
$$

> [!formula]
> Time shift: $x[n-k] \;\longleftrightarrow\; z^{-k} X(z)$

> [!trap]
> The same $X(z)$ can belong to two different sequences. Always state the ROC:
> $|z| > |a|$ gives the causal one, $|z| < |a|$ gives the anti-causal one.

+++

## Poles, zeros and stability

A causal LTI system is stable when every pole of $H(z)$ lies **inside** the unit circle.

![Pole-zero plot of H(z)](assets/pole-zero.svg)

```python {#c-7f3a}
import numpy as np

# H(z) = (1 - 0.5 z^-1) / (1 - 1.2 z^-1 + 0.72 z^-2)
b = [1, -0.5]
a = [1, -1.2, 0.72]
poles = np.roots(a)
print("poles:", np.round(poles, 3))
print("|p|  :", np.round(np.abs(poles), 3))
print("stable:", bool(np.all(np.abs(poles) < 1)))
```

## Flashcards

Q: What does the ROC of a causal sequence look like? :: A: The outside of a circle, |z| > r_max.

Q: When is a causal LTI system BIBO stable in terms of poles? :: A: When all poles lie strictly inside the unit circle.

See also the lab write-up in [[Internship/Week 03 Report]].

The pairs sheet handed out in class:

[[pdf:assets/z-pairs.pdf#page=1]]
