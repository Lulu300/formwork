Eight diagram families, each drawn as a picture in the template's font.

```mermaid
flowchart TD
  accTitle: Acme order flow
  accDescr: An order goes from Acme to Globex when Orbis says yes
  A[Acme] --> B{Orbis?}
  B -->|yes| C[Globex]
  B -->|no| D[**Back** to Acme]
```

```mermaid
sequenceDiagram
  Acme->>Orbis: Order "A-12"
  Orbis-->>Acme: Done
```

```mermaid
classDiagram
  class Order {
    +String id
    +total() Money
  }
  Customer --> Order : places
```

```mermaid
stateDiagram-v2
  [*] --> Draft
  Draft --> Sent : submit
  Sent --> [*]
```

```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : places
  CUSTOMER {
    string name
  }
```

```mermaid
gantt
  title Orbis rollout
  dateFormat YYYY-MM-DD
  section Plan
  Scope :a1, 2026-01-05, 10d
  Build :after a1, 12d
```

- A pie chart in a list item:

  ```mermaid
  pie title Orders
    "Acme" : 42
    "Orbis" : 31
    "Globex" : 27
  ```

> A mind map in a quote:
>
> ```mermaid
> mindmap
>   root((Launch))
>     Acme
>     Orbis
>       Globex
> ```
