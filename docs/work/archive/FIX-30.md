# FIX-30: torture corpus findings, Markdown → outputs (4.1)

## Goal

The WP-69 torture corpus found 20 failures. This brief fixes the ones met while converting Markdown to DOCX, theme PDF and web page: items 1, 2, 8, 10, 11, 14, 15 and 16 of `docs/work/archive/WP-69-report.md`. FIX-31 fixes the ones on the way back, in parallel. Item 3 was FIX-28; PORT-404 removes its `known` lines.

## Read

- AGENTS.md;
- `docs/work/archive/WP-69-report.md`: each item gives its case, what happens, where, and a suggested fix;
- `tests/fixtures/torture/README.md` (the sidecar and `known` formats);
- `crates/cli/tests/torture.rs`;
- PITFALLS LNK-01/04, FMT-01, HDG-04, ENC-02, SMP-11.

## Owns

- `crates/typst-writer/src/` (link output);
- `crates/html-writer/src/` (link policy);
- `crates/docx/src/markdown.rs` (`check`, `lint`, the HDG-04 warning);
- `crates/docx/src/write/xml.rs` (control characters);
- in `crates/core/src/front_matter.rs`, the parse and load path only: line endings, YAML anchors, aliases and merge keys. FIX-31 owns the writer path of the same file: keep your edits there small and local;
- the torture sidecars and `known` lines of your cases;
- tests; `docs/PITFALLS.md`; one `CHANGELOG.md` line per user-visible fix, under the unreleased 4.1 section.

## Deliver

Follow the report's suggested fix unless a simpler one meets the same goal.

1. **Item 1.** A link with an empty URL gives its text only in the theme PDF, as in the DOCX. LNK-04.
2. **Item 2.** YAML anchors, aliases and merge keys are resolved on load. They are not an error.
3. **Item 8.** The conversion warns HDG-04 when it strips a manual heading number, as `check` does.
4. **Item 10.** `formwork check` reports what the conversion would warn. Share the checks or run the writer into a discarded package. Keep `check` fast: report its time on the torture corpus before and after.
5. **Item 11.** One link policy for every output.
   - Script schemes (`javascript:`, `vbscript:`, `data:` on links) are dropped with a warning in the DOCX, the theme PDF and the web page alike: SMP-11, or a new LNK ID if SMP-11 is theme-only.
   - A dangling internal link (`#top`) warns LNK-01 in every output.
6. **Item 14.** YAML nulls (`empty:`, `null`, `~`) load as no value. With FIX-31, check that they also come back as no value.
7. **Item 15.** Control characters and noncharacters that XML cannot hold still become U+FFFD, but with one warning per document listing the code points. Add a new ID TXT-12.
8. **Item 16.** A lone CR line ending is normalised to LF on input, so the front matter is found. Record this as ENC-02.

Each fixed case's `known` lines are removed, so the torture test proves the fix.

## Acceptance

- The Done-means checks pass, with `cargo test --workspace` (torture included), `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- CI on Linux is green (ci.yml).
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - never open a browser tab;
  - no VMs, `docker` or `rustup`;
  - never write a real organization name.
- Branch `fix/30-torture-outputs` from `main` after PORT-404, in `../md2docx-fix30`.
- Report in at most 15 lines; clean up per Disk hygiene.
