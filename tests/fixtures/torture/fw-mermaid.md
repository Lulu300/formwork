---
title: Globex diagrams
---

A flowchart:

```mermaid
flowchart LR
  A[Acme] --> B{Orbis?}
  B -->|yes| C[Globex]
  B -->|no| D[(Database)]
```

A sequence diagram with accessibility lines:

```mermaid
sequenceDiagram
  accTitle: Order flow
  accDescr: Acme sends an order to Orbis, which confirms it.
  Acme->>Orbis: Order
  Orbis-->>Acme: Confirmation
```

The same flowchart again, embedded once:

```mermaid
flowchart LR
  A[Acme] --> B{Orbis?}
  B -->|yes| C[Globex]
  B -->|no| D[(Database)]
```

A pie chart with French labels:

```mermaid
pie title Répartition « été »
  "Acme" : 45
  "Orbis" : 30
  "Globex" : 25
```

In a list:

- Step one:

  ```mermaid
  flowchart TD
    S[Start] --> E[End]
  ```

In a quote:

> ```mermaid
> stateDiagram-v2
>   [*] --> Draft
>   Draft --> Approved
> ```

A class diagram with special characters:

```mermaid
classDiagram
  class Invoice {
    +amount : float
    +currency : "€ & $"
  }
```
