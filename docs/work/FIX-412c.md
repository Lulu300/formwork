# FIX-412c — Multi-value fields survive a round trip (Sonnet)

Read SPEC §6.1 multiple, §6.2 write-back, §8 changed values and §10 fields. Pitfalls TPL-41, FMT-06, FMT-07 and WRD-11.

Owns: crates/core/src/{front_matter,profile,family}.rs and family/tests.rs, crates/docx/src/template/{read_back,fill}.rs and synthetic/read_back.rs, crates/docx/tests/all/{controls,docx_round_trip}.rs, crates/ops/src/document.rs (form fields only), crates/ops/tests/all/ops.rs (multi-value tests only), corresponding sentences of docs/spec/{profile,front-matter,docx-to-md}.md and docs/pitfalls/TPL.md. Avoid overlap with WP-154 options and FIX-412b. No app changes.

Coordinator-approved addition to Owns: `crates/core/src/message.rs` and `crates/core/src/message/tests.rs` for the localized single-value error only.

## User decisions

- 2026-12-13: "Je suis d'accord avec toi. Peux-tu me donner le message a l'agent qui fait actuellement des taches puis lancer des agnts pour les nouveaux poitns a mettre dans cette phase ?"
- 2026-12-13: "Réglage par champ (Recommandé)"

## Acceptance

- Repeated --set status=Alpha --set status=Bravo with multiple=true currently writes two lines in Word, a scalar in YAML and one line on the next conversion. Keep values separate if compatible with reserved keys. Otherwise refuse unsupported input clearly before writing, without breaking old profiles or silently flattening. Report any UI follow-up.
- For custom lists formatted dd/MM/yyyy, edit the second date in DOCX, reimport both as ISO dates. Preserve the existing warning and fallback when invalid. For comma-joined ["Rate 1,5", "Budget"] editing Budget must not split 1,5. Preserve old author separators and choice behavior. Cover each in regression tests with synthetic data. No WP-00 contract change.
- Branch fix/412c-fields. Follow AGENTS.md. Keep worktree for verification. No push, merge, CI or release. Coordinator owns changelog integration.
