A diagram with a syntax error stays a code block, with a warning.

```mermaid
flowchart TD
  A[Acme --> B[Orbis]
```

A fence of no known diagram type too:

```mermaid
notadiagram
  Acme --> Globex
```
