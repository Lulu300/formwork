# FIX-412b — Protect sources and output files during conversion (Sonnet)

Goal: preserve edits during write-back and make fail / keep-both safe with two concurrent conversions. Read SPEC §6.2 write-back, §12 existing files, §11 partial exports and FMT-09, ENC-02, IMG-08. Reuse existing atomic write helpers where suitable.

Owns: crates/ops/src/{convert,files,document}.rs and private file helper submodules, crates/ops/tests/all/{outputs,ops,pdf}.rs, crates/core/src/{home,message}.rs and message/tests.rs for atomic helpers and warnings only, the corresponding sections of docs/spec/cli.md and docs/pitfalls/ENC.md. Avoid unrelated edits. WP-153 edits layout tests in convert.rs.

## User decisions

- 2026-12-13: "Je suis d'accord avec toi. Peux-tu me donner le message a l'agent qui fait actuellement des taches puis lancer des agnts pour les nouveaux poitns a mettre dans cette phase ?"

## Acceptance

- When the Markdown changes or disappears while the PDF export runs, preserve the current source, keep completed outputs and report input_updated=false with a bilingual warning and pitfall ID (ENC-06 available). Preserve normal write-back. Avoid direct truncation and coordinate between Formwork writers. Explain limits involving external writers.
- Two jobs targeting the same path under fail must never silently clobber. Under keep-both, use different names with one common suffix per job across formats. Preserve replace, the same-file guard, existing image handling, review files, partial PDF outcomes and failed-job cleanup. Prefer short critical sections, no global serialization of rendering.
- Deterministic regressions in existing tests for source edits and conflicting writers, no sleeps. No public contract change. Report uncovered cases candidly. If too large, land a clean verified source fix first and identify the remaining output work.
- Branch fix/412b-writes. Follow AGENTS.md. Keep worktree for verification. No push, merge, CI or release. Coordinator owns changelog integration.
