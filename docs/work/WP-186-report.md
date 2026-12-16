# WP-186 report: per-conversion options on every surface

Base `33ba553c` (after FIX-79; first base `672f9621`, then `e1eed17d`), code tip `95a225dd`, Opus implementer. Review round 1 (FIX) addressed.

1. **Math and Mermaid.** `ConvertRequest` gains `math` and `mermaid` (`Option<bool>`, Markdown only), applied by `PreparedMarkdown::override_options` (Owns widened, coordinator, 2026-12-16): request, then front matter `formwork:`, then profile. The DOCX's embedded front matter records the choice, so DOCX → MD reads the body as made and shows that `formwork:` key (§7, §12, §13, guide). CLI `--math on|off`, `--mermaid on|off`; MCP `math`, `mermaid`. The input is never changed.
2. **MCP write-back.** `convert_markdown` takes `write_back` (default `false`) with the CLI's guarded write (ENC-06); its reply always has `input_updated`, `convert_docx` still leaves it out. mcp.md says new keys written back from `values` follow key order.
3. **Parity.** Layout off, typography off, PDF engine and output mean the same in CLI and MCP (`--pdf-engine theme` = `pdf: theme`, `--pdf-engine auto` = `pdf: word`). **WP-187a must expose** these `ConvertRequest` JSON fields (no Tauri change): `output`, `pdf_engine` (`auto|word|libreoffice|onlyoffice|theme`), `skip_layout`, `skip_typography`, `math: bool|null`, `mermaid: bool|null`; `api.ts` lacks the last four. Send the last four for Markdown only: a DOCX warns PDF-10.
4. **`multiple` in MCP.** `values` takes a string or a list, through the CLI's shared TPL-41 check (`several_values`, `set_values` in `crates/cli/src/main.rs`).
5. **Tests.** Unit `mth_01_mer_01_the_request_wins_and_the_docx_records_it`, `pdf_10_names_the_markdown_options_a_docx_ignores`; CLI `mth_01_mer_01_math_and_mermaid_switch_for_one_conversion`, `mth_01_mer_01_the_request_and_the_front_matter_win_over_the_profile` (review item 1), `pdf_10_markdown_options_for_a_docx_are_warned`; MCP `mth_01_mer_01_convert_markdown_switches_math_and_mermaid`, `enc_06_convert_markdown_writes_values_back`, `tpl_41_convert_markdown_takes_a_list_for_a_multiple_field`.
6. **DOCX input.** `math`, `mermaid`, layout off and typography off give one `PDF-10.options-unused` warning (EN, FR) naming them, from the conversion, so every caller gets it; MCP `convert_docx` takes none of them. PDF-10 row widened. The cli.md `--write-back` paragraph follows FIX-79.

Open points: none. Cleanup: earlier verify scratch and drafts removed; worktree `target/` (13 GB) and `app/node_modules` (107 MB, from `npm ci`) kept for review; evidence in a private scratch folder (296 KB).

## Evidence

`fw verify WP-186 --base 33ba553c…` from fw archived at the base, `RUST_TEST_THREADS=3`, 1-minute load 9.3 at start: complete in 283.6 s at tip `95a225dd`, tree `bf545e6d`, branch `wp/186-conversion-options`, clean, `cliPresent: true`.

| Suite | Result |
|---|---|
| rust (`fmt`, `clippy`, `cargo test --locked`) | ok, 1938 passed, 0 failed, 9 unavailable (ECMA schemas, Typst render dir, Word, ONLYOFFICE) |
| tooling (`node --test`) | ok, 74 passed |
| cli (`cargo build -p formwork`) | ok |
| app (`npm ci/check/test/build`, native) | ok, npm 549 passed; `formwork-app` 135 passed, 2 unavailable |

Logs: `<scratch>/evidence/WP-186.{json,txt,log}`.

## Independent review

### Round 1

### WP-186 review: FIX (one test gap, no code defect)

Revision: base e1eed17dd2ddf986f76e4ff3d871e0b2b813498f, tip 9328c8a41714e43197afb7c3d8a741b15b3c7151 (code 597c74e1), tree e001b4bd, clean.
Evidence: context.txt, check.txt ("scope OK, 11 changed paths"), WP-186.{json,txt,log}, verify.log.
`fw verify` from fw archived at the base, 3 test threads: complete, 310 s. cargo test 1927 passed / 0 failed / 9 unavailable (ECMA schemas, Typst render dir, Word, ONLYOFFICE); node 71 passed; cargo build ok; npm 535 passed; formwork-app 134 passed / 2 unavailable. No ignored tests added. Word/ONLYOFFICE not run (not needed here).

#### Findings
1. Precedence: the third level "request > profile" is not tested at conversion. Tests cover request > front matter (ops `convert::tests::mth_01_mer_01_the_request_wins_and_the_docx_records_it`, CLI `mth_01_mer_01_math_and_mermaid_switch_for_one_conversion`) and no-override (unit). The MCP test `mth_01_mer_01_convert_markdown_switches_math_and_mermaid` has no profile or front matter setting math, so it proves "off over the default" only. Front matter > profile is tested only for `check` (ops.rs:478-505), not for conversion. Code at crates/docx/src/template/convert.rs:146-149 looks right (`math.or(self.options.math)`), but add one test (ops or CLI) with a profile `options.math: false` and request `true` (and mermaid), plus profile false with front matter true unchanged by an unset request. Test-only fix, in Owns (crates/ops/src/convert.rs tests or crates/cli/tests/all/cli.rs).

#### Judged OK
- Round trips: ops, CLI and MCP tests convert to DOCX, back to Markdown, assert the `formwork:\n  math: ...` key, the unchanged `$x$`/mermaid fence and the unchanged input. Probe with the built CLI (synthetic `$x$` + mermaid fence, `--math off --mermaid off`, then back): DOCX kept both as text/code, returned Markdown has `formwork:\n  math: false\n  mermaid: false`, body as written; without the flags no `formwork:` key. Matches the coordinator decision; documented in cli.md, md-to-docx.md, mcp.md and the guide.
- Write-back writes `job.front_matter`, not the prepared copy (convert.rs:1288-1292), so the override never reaches the input. MCP `enc_06_convert_markdown_writes_values_back` covers written, `input_updated: true`, and the read-only refusal with ENC-06 and the outputs kept (skipped when running as root, as stated). Without `write_back`: `input_updated` false and the file unchanged (mcp.rs test edit). `convert_docx` still omits `input_updated` (mod.rs:1528).
- MCP lists: `FieldValue` untagged string|list; the TPL-41 check is shared (`set_values`/`several_values`, main.rs), the CLI path moved onto it without change. `tpl_41_convert_markdown_takes_a_list_for_a_multiple_field` covers list, newline string and refusal of a list for a single-value field before any write.
- Parity: layout, typography, pdf engine and output exist on both surfaces with the same meaning; the report lists the exact `ConvertRequest` fields for WP-187a. Guide and the three specs updated; guide test against the reserved keys passes.
- Limit 1, DOCX input ignores math/mermaid: acceptable. It is documented (cli.md "as it ignores --layout") and matches the existing `--layout` behaviour, which is also silent. No warning is emitted; optional follow-up.
- Limit 2, MCP `values` as a sorted map: not a FIX. `values` was already a `BTreeMap` in the MCP before this WP; `front_matter::update` keeps existing keys in place and appends only new keys, so only the relative order of NEW keys differs (alphabetical, not as given). Harmless, but undocumented in the specs and guide; a one-line note in mcp.md would be good (optional).
- Scope: `fw check` OK; no change to ops/lib.rs, core, app/src-tauri; report is the last commit.

### Round 2 at f5cda4c3 (rebased on FIX-79, PDF-10.options-unused)

### WP-186 review round 2: PASS
Base 33ba553cd3a85538d1115ef33ae91efee26909dd, tip f5cda4c3a914aa161c5eb9ed84bc75894179d776 (tree d4ec5658), clean, base is an ancestor.
fw from base: check OK (14 paths); verify complete 238 s at 3 threads: cargo 1938 passed/0 failed/9 unavailable (Word, ONLYOFFICE, schemas, Typst dir), node 74, build ok, npm 549, app 135 (2 unavailable).
- FIX-79 intact: diff in crates/ops touches only convert.rs, removing 3 lines (two doc comments, `let prepared`); the write-back code is untouched; mcp write_back test passes.
- Earlier finding fixed: cli.rs `mth_01_mer_01_the_request_and_the_front_matter_win_over_the_profile` (profile off: stays off; request on wins; front matter on wins).
- Item 6: ops `unused_options` (convert.rs, DOCX path) gives one PDF-10.options-unused naming math, mermaid, layout, typography; unit `pdf_10_names_the_markdown_options_a_docx_ignores`; CLI `pdf_10_markdown_options_for_a_docx_are_warned` (exactly one warning, args list). Catalog EN+FR in core/src/message.rs:883-886, EN pinned in message/tests.rs; FR not pinned (existing convention). PDF.md row widened; cli.md write-back paragraph matches FIX-79; MCP convert_docx takes none of the options (noted in PDF.md).
- Minor, optional: no MCP-level test (no MCP path can give these to a DOCX).
