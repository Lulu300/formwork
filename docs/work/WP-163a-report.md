# WP-163a report

Base 23db5761ddfc8750db9986fcd9f53b4691fd7598, tip dbbf4bae701de0b9eceb744bd9c4d8f9f38be30b, tree 0b28485e74d1d1f0f9b9e3245eafcdae511e5753.

1. Registry check: `the_tools_match_spec_13_the_user_guide_and_the_embedded_guide` (crates/cli/tests/all/mcp.rs) compares `tools/list` (35 tools) with the SPEC 13 table and the `### mcp` table of docs/GUIDE.md. A shared `registry_gap` names each tool without a row, each row naming no served tool, and each repeated tool. The embedded guide must still name every tool, and SPEC arguments still match the schemas.
2. Synthetic failure: `the_registry_check_names_a_missing_renamed_or_repeated_row` asserts the exact messages. Real mutation (row `template_styles` removed from docs/GUIDE.md) failed with "docs/GUIDE.md: `template_styles` is served but has no row", then restored.
3. Counts: removed "27 tools" (docs/GUIDE.md) and "24 tools" (README.md); added the eight WP-189 tools to the GUIDE table; SPEC note in docs/spec/mcp.md. Historical counts in version notes kept.
4. Capabilities: copy_template, template_texts, edit_template_texts were already in all three places. docs/GUIDE.md wrongly said `pdf_engine` includes `theme` (the MCP enum is auto, word, libreoffice, onlyoffice); fixed, and added math, mermaid, write_back, `html` refused by convert_docx. The embedded guide now says auto order (Word, LibreOffice, ONLYOFFICE, never theme) and that theme PDF and web page need no office suite.
5. WP-160 routing (requiredSuites of the base fw, synthetic single-path changes): crates/cli/src/mcp/guide.md -> rust, tooling, cli; docs/GUIDE.md, README.md, docs/spec/mcp.md -> rust, tooling, cli, app; docs/work/WP-163a.md -> rust, tooling. CI runs the whole tree anyway (docs/work/FW.md "CI routing").
6. Checks (fw from base archive, temporary FORMWORK_HOME, 3 test threads for the targeted run): fw check scope OK (5 paths); fw verify complete in 306804 ms: cargo test 1961 passed (9 unavailable), tooling 74, npm 549, formwork-app 135 (2 unavailable), build ok, 0 failed. Log: $TMPDIR/formwork-scratch-XXXX.gWUJeuZYAr/verify/WP-163a.log
Open: docs/work/FW.md and WORKFLOW-CHECKS.md still say "when WP-163a lands" (not in Owns); update them at merge.

## Independent review

## Review WP-163a (tip dbbf4bae701de0b9eceb744bd9c4d8f9f38be30b, base 23db5761)
Verdict: PASS (two minor wording notes, no blocker).
Evidence: fw check scope OK (5 paths); fw verify complete: cargo 1961 pass/9 unavailable, node 74, npm 549, app 135/2 unavailable, build ok.
Mutation: renaming the `template_styles` row in docs/GUIDE.md failed with "docs/GUIDE.md: `template_styles` is served but has no row; the row of `template_styles_x` names no served tool"; reverted, tree clean.
Notes:
1. README.md:154 "import remove and set up profiles" lacks a comma ("import, remove").
2. docs/GUIDE.md convert_markdown row: "`theme` makes the PDF and the web page" is loose; the web page also needs formats html.
