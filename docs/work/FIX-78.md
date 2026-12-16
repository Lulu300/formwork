# FIX-78 — Read-back: conflicting Word edits warn, deleted TOC, `join: comma` (Sonnet)

No silent loss when a DOCX edited in Word comes back. [AUDIT-182](AUDIT-182-report.md) gaps 3 and 10, and the STATUS open point on `join: comma`.

## Owns and dependencies

```json
{
  "id": "FIX-78",
  "branch": "fix/78-read-back",
  "dependsOn": [],
  "spec": ["§3", "§8", "§10"],
  "pitfalls": ["WRD-11", "TPL-38", "TPL-41", "FMT-06"],
  "owns": [
    "crates/docx/src/template/read_back.rs",
    "crates/docx/src/lib.rs",
    "crates/docx/src/read/**/*",
    "crates/docx/src/template/synthetic/read_back.rs",
    "crates/core/src/message.rs",
    "crates/core/src/message/**/*",
    "crates/docx/tests/all/field_read_back.rs",
    "crates/docx/tests/all/title_and_history.rs",
    "crates/docx/tests/all/controls.rs",
    "crates/docx/tests/all/docx_round_trip.rs",
    "docs/spec/docx-to-md.md",
    "docs/spec/template-fields.md",
    "docs/pitfalls/WRD.md",
    "docs/pitfalls/TPL.md"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Conflicts.** When two places or two fields reading one key were edited differently in Word (`read_back.rs:233-241`: an unlinked cover title and the Title property, a cover and a footer `text:` place), the first still wins but a WRD-11 warning names the key and both values, as TPL-38 does for bound copies. Same edit in both places: no warning.
2. **Deleted TOC.** Check whether `toc: true` restored from the metadata brings back a TOC the user deleted in Word. If it does, the read-back drops `toc` when the body read has no TOC, with a warning; keep a TOC that the template itself holds.
3. **`join: comma`.** A value newly typed in Word with ", " inside reads as two values (TPL-41). Make the ambiguity visible: when the number of values read differs from the stored list, keep the split but warn with the text read, so the user can fix it. Old files and separators stay readable.
4. Tests with synthetic DOCX for each case, both message languages, spec and pitfall rows updated.

Out of scope — Plain mode (WRD-09, WP-190), the app, the starter.
