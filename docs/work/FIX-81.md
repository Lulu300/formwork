# FIX-81 — Previews name a damaged template; `block_hashes` test gaps (Sonnet)

Close two STATUS open points from the 4.13 gate and WP-178.

## Owns and dependencies

```json
{
  "id": "FIX-81",
  "branch": "fix/81-previews-hashes",
  "dependsOn": ["FIX-78", "FIX-80"],
  "spec": ["§6.1", "§8"],
  "pitfalls": ["PRF-04"],
  "owns": [
    "crates/ops/src/previews.rs",
    "crates/ops/src/convert.rs",
    "crates/ops/tests/all/outputs.rs",
    "crates/ops/tests/all/previews.rs",
    "crates/core/src/family.rs",
    "crates/core/src/message.rs",
    "crates/core/src/message/**/*",
    "crates/docx/src/reuse.rs",
    "crates/docx/tests/all/docx_round_trip.rs",
    "docs/spec/profile.md",
    "docs/pitfalls/PRF.md",
    "docs/work/pitfall-evidence.json",
    "crates/core/src/error.rs"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Damaged template.** A preview of a profile whose stored template fails its checksum or cannot be opened names the profile, the language and the template, as conversion does since WP-175, with a pitfall-ID warning, in the CLI, MCP and the app (through the shared ops error).
2. **`block_hashes`.** Add equality tests for a template whose Normal style is numbered, and one whose list definitions disagree with the bullet or ordered kind. If either shows a wrong hash, fix it in `reuse.rs`.
3. Synthetic fixtures only, both message languages.

Out of scope — Preview rendering, the app.
