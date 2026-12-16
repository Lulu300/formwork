# FIX-83 — WP-177 stop test on Linux CI, helper comment (Sonnet)

The gate integration review found push run 3853 red: `a_running_job_stops_with_the_processes_it_started` (`app/src-tauri/src/commands.rs`) failed on Linux with "the engine … outlived its helper". The test checks the killed background process at once with `kill -0`, which succeeds on a zombie (the CI container has no init to reap it) or before the kill lands. Windows skips this Unix test and the Mac passes it.

## Owns and dependencies

```json
{
  "id": "FIX-83",
  "branch": "fix/83-stop-test",
  "dependsOn": ["WP-177"],
  "spec": ["§14"],
  "pitfalls": [],
  "owns": ["app/src-tauri/src/commands.rs", "crates/ops/src/convert.rs", "docs/work/FIX-83-report.md"]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. The test waits (bounded, a few seconds) until the engine process is gone, and counts a zombie (state `Z`) as gone; it still fails if the process really survives. First make sure the product code itself does not leave a zombie it should reap (the helper or the app waits for what it starts); if it does, fix that rather than the test.
2. The comment at `crates/ops/src/convert.rs` (~94) says `diagram_cli` is never read from JSON, but the `app-job` helper reads it (`crates/cli/src/main.rs` ~1630): correct the comment.
3. Run the test 20 times in a row on the Mac, and in a Linux container without init (`docker run` without `--init`, a `formwork-` named container removed after) if practical; report both. `fw check` and `fw verify`. Report in `docs/work/FIX-83-report.md` as a separate last commit.

Out of scope — Other tests, the helper protocol.
