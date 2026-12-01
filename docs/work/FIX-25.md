# FIX-25 — Font database memory

Goal: converting a document with a Mermaid diagram or an SVG picture no longer loads the whole system-font database into the converting process. Today that costs about 460 MB of resident memory, already in 4.0.0, and the app converts in its own process.

Read:
- AGENTS.md;
- `docs/work/V4.md` (FIX-25 note);
- the WP-62 review measurements, in `<scratchpad>/wp62-verify-r2.md` §7;
- `crates/docx/src/write/image.rs` (`FONTS`, the SVG → PNG fallback, `self_contained_svg`);
- `crates/docx/src/diagram.rs` (the template font lookup);
- `crates/typst-engine/src/fonts.rs` (system fallback);
- `scripts/app-memory.sh`.

Owns:
- `crates/docx/src/write/image.rs`, `crates/docx/src/diagram.rs` and the font lookup code they use;
- tests;
- `docs/PITFALLS.md` (IMG/MER rows if behaviour changes);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Deliver

1. **Measure first:** the peak RSS of a DOCX conversion with 1 diagram, 7 SVG pictures, and plain text, in release, through the CLI and through the app's convert path (the ops call).
2. **Load only what is needed.** For example:
   - find font *files* by family without loading every face's data (fontdb can index without keeping data, or use the OS font lookup);
   - load only the faces an SVG or a diagram actually names, plus the template font, Liberation Sans and one fallback;
   - or move the SVG rasterising into the helper process.
   Keep the output byte-identical where fonts are the same. Pick the simplest approach that gets the memory down, and say why.
3. **Keep the rest unchanged:** the DOCX outputs (fixtures), the theme outputs and the determinism.

## Acceptance

- The peak RSS of the same conversions after the change, against before. The target: well under 100 MB for a document with one diagram.
- `scripts/app-memory.sh` still passes.
- The "Done means" checks pass, with `cargo test --workspace`, `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- The fixture outputs are identical to main's (compare with `scripts/convert-fixtures.sh` on both).
- The CI pushed for your branch is green on Linux.
- Never read `samples/`. Never touch the installed app or the real Formwork folder.
- Branch `fix/25-font-memory` in its own worktree. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.
