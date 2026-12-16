# FIX-82 — `fw verify` and `fw gate` on any phase base and in a detached checkout (Sonnet)

Remove the two tool limits the 4.13 gate review hit ([GATE-4.13](GATE-4.13.md) "Integrated run").

## Owns and dependencies

```json
{
  "id": "FIX-82",
  "branch": "fix/82-fw-limits",
  "dependsOn": [],
  "spec": [],
  "pitfalls": [],
  "owns": ["scripts/fw.mjs", "scripts/fw/*.mjs", "fw", "docs/work/FW.md"]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. `fw verify <phase>` and `fw gate <phase>` accept a phase base that predates `docs/work/phase.json` by reading the phase file from the head being verified, while package ownership still comes from Git objects at the base. A missing phase file at the head still fails closed.
2. Integrated verification runs in a detached worktree at an exact commit, recording the SHA instead of a branch name. Package verification keeps requiring the assigned branch.
3. Node tests on synthetic repositories for both cases and for the unchanged fail-closed paths. `docs/work/FW.md` updated.

Out of scope — Pitfall evidence (WP-163b), CI workflows.
