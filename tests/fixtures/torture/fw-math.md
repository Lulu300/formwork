---
title: Orbis formulas
---

Inline: the energy $E = mc^2$, a fraction $\frac{a}{b}$, a root $\sqrt[3]{x}$, Greek $\alpha + \beta = \gamma$.

Backtick form: $`x_1 + x_2`$.

Display alone in its paragraph:

$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

Display on one line:

$$\sum_{i=1}^{n} i = \frac{n(n+1)}{2}$$

A math fence:

```math
\begin{aligned}
a &= b + c \\
d &= e - f
\end{aligned}
```

Display with rows, wrapped in gathered:

$$
x = 1 \\
y = 2
$$

Matrices and cases: $\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}$ and $|x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}$.

Accents and styles: $\hat{x}$, $\vec{v}$, $\overline{AB}$, $\mathbf{F}$, $\mathbb{R}$, $\mathcal{L}$, $\mathrm{d}x$, $\boxed{42}$, $\binom{n}{k}$, $\underbrace{a+b}_{c}$.

Functions and limits: $\sin x$, $\log_2 n$, $\lim_{x \to 0} \frac{\sin x}{x} = 1$, $\operatorname{argmax}_x f(x)$.

Delimiters: $\left( \frac{1}{2} \right)$, $\left[ x \right]$, $\left\{ y \right\}$.

Text in math: $\text{total} = 3$ and $x \text{ if } y$.

Displaystyle is dropped: $\displaystyle \frac{a}{b}$.

## Heading with $x^2$ inside

- A list item with $a_i$.
  - Nested with $\sqrt{2}$.

1. Ordered with $$\frac{1}{2}$$ inline double dollars.

> A quote with $\pi \approx 3.14$.
>
> $$
> e^{i\pi} + 1 = 0
> $$

| Formula | Value |
|---------|-------|
| $\pi$ | 3,14159 |
| $e$ | 2,71828 |
| $a \| b$ | pipe escaped in math |

Formula next to text: x$^2$ and $2$x and ($x$) and "$y$".

Empty formula: $$ $$ and $ $.

A formula with a footnote.[^f]

[^f]: Footnote with $\frac{x}{y}$.
