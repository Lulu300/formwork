---
title: Orbis refused formulas
---

An unknown command: $\foo{x}$.

A tag: $$a = b \tag{1}$$

A colour: $\color{red}{x}$.

A macro:

$$
\newcommand{\R}{\mathbb{R}} \R
$$

A math fence with an unknown command:

```math
\unknowncommand
```

A refused formula in a table:

| Formula |
|---------|
| $\lVert x \rVert$ |

A refused formula in a list:

- $\def\x{1} \x$
