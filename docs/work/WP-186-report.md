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
