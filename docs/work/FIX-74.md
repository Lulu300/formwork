# FIX-74 — Output consistency (Sonnet)

Make fields keep their kind and values the same way across saves, versions and round trips. Close three open points in STATUS. Read SPEC §6.1 `multiple`, §6.2 and §10.

## Owns and dependencies

```json
{
  "id": "FIX-74",
  "branch": "fix/74-output-consistency",
  "dependsOn": ["WP-170", "WP-171"],
  "spec": ["§6.1", "§6.2", "§10"],
  "pitfalls": ["PRF-06", "TPL-41", "FMT-06", "FMT-07"],
  "owns": ["app/src/**/*", "crates/core/src/front_matter.rs", "crates/core/src/profile.rs", "crates/docx/src/template/read_back.rs", "crates/docx/src/template/fill.rs", "crates/docx/src/template/mark.rs", "crates/docx/tests/all/marks.rs", "docs/GUIDE.md", "crates/ops/src/document.rs", "crates/ops/tests/all/ops.rs", "crates/ops/tests/all/forward_compat.rs", "crates/docx/tests/all/controls.rs", "crates/docx/tests/all/docx_round_trip.rs", "docs/spec/profile.md", "docs/spec/front-matter.md", "docs/pitfalls/PRF.md", "docs/pitfalls/TPL.md"]
}
```

## User decisions

- 2026-12-14: "Oui, ton découpage me paraît bon, pas d'Astra 6.3 cette fois-ci. Pour le point 3, que tu me parles, pour les étiquettes, je suis d'accord avec toi. Et pour le point 2, il me semble que c'était comme ce que tu avais interprété dans Fix74. Tu peux nous démarrer, s'il te plaît?"

## Acceptance

1. A hand-written `multiple: true` on a `date` or `version` field no longer turns its date picker into a text box at the next save. Either the field keeps its picker with several dates, or the editor refuses `multiple` for that kind with a clear reason. The profile file keeps what the user wrote. Vitest and a core test cover it.
2. Check whether the 4.11.0 app drops a field's `options` when it saves a 4.12 profile, using the v4.11.0 source built in a temporary worktree and synthetic profiles only. Record the result under PRF-06. If 4.12 or later can repair the loss on read, do so. Otherwise document it.
3. With `join: comma`, a value containing a comma followed by a space round-trips without being split, in both directions and through Word edits. Keep old files and the existing separators readable. Regression tests use synthetic data. The coordinator writes the CHANGELOG lines.

Out of scope — New field kinds, app redesign and the memory work of WP-170 and WP-174.
