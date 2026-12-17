# FIX-85 — Gate cleanup: ENC-06 names and wording, other-variant keys, pitfall evidence (Sonnet)

Close the code follow-ups the phase recorded for the gate cleanup ([PHASE-4.14](PHASE-4.14.md) notes on FIX-79 and WP-187b).

## Owns and dependencies

```json
{
  "id": "FIX-85",
  "branch": "fix/85-gate-cleanup",
  "dependsOn": ["FIX-84"],
  "spec": ["§6.2", "§12", "§13"],
  "pitfalls": ["ENC-06", "FMT-06"],
  "owns": [
    "crates/ops/src/files.rs",
    "crates/ops/src/files/**/*",
    "crates/ops/src/convert.rs",
    "crates/ops/src/document.rs",
    "crates/ops/src/bundles.rs",
    "crates/ops/src/marking.rs",
    "crates/ops/src/templates.rs",
    "crates/ops/src/template_check.rs",
    "crates/ops/src/themes.rs",
    "crates/ops/src/variants.rs",
    "crates/ops/tests/all/ops.rs",
    "crates/core/src/message.rs",
    "crates/core/src/message/**/*",
    "docs/pitfalls/ENC.md",
    "docs/pitfalls/FMT.md",
    "docs/spec/front-matter.md",
    "docs/work/pitfall-evidence.json",
    "docs/work/FIX-85-report.md"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Name.** Rename `files::attributes_warning` to a name that covers what it now emits (attributes and `ENC-06.source-overwritten`), across its callers. No behaviour change.
2. **Wording.** A history or document edit refused because the Markdown changed (WP-187b reuses the conversion's ENC-06 message) gets its own wording that does not say "during the conversion", in EN and FR; the conversion keeps its text.
3. **Other-variant keys.** An empty explicit value no longer removes a key that a field of another variant of the same profile family reads; only a key no field of any variant reads is removed. Test both cases. Keeping the key warns (EN and FR, an existing pitfall ID, e.g. FMT-06) and names the key and that another variant reads it; the rule is stated in §6.2 and the pitfall row.
4. **Evidence.** Add FIX-79's ENC-06 tests (and FIX-84's, when merged) to `docs/work/pitfall-evidence.json` under ENC-06.
5. **Flush warning everywhere (after FIX-84).** The ops callers of `ProfileStore::save_flushed`/`install_flushed` that already return warnings (`bundles.rs`, `marking.rs`, `templates.rs`, `template_check.rs`, `themes.rs`, `variants.rs`) surface `ENC-06.flush-weakened` as `profiles.rs` does, through the same helper; update the FIX-84 silent-caller list in your report. Add one test that proves the warning reaches an ops result end to end (an injected unsupported flush).
6. `fw check`, `fw verify`; report in `docs/work/FIX-85-report.md` as a separate last commit.

Out of scope — Docs outside ENC.md (WP-192), other refactors.
