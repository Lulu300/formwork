# WP-96a: shared multi-format pipeline and slim render-page IPC (Opus)

Goal: parse Markdown once for multi-format conversions, stop sending whole HTML pages to `render-page`, and drop needless reads and kills in `ops` conversions.

Needs: WP-95 merged to `main` (prepared-document API).

Read:
- AGENTS.md;
- SPEC §11 (`docs/spec/pdf.md`), §12 (`docs/spec/cli.md`), §15 (`docs/spec/README.md`);
- `docs/pitfalls/SMP.md` (SMP-03, SMP-07, SMP-19);
- the prepared-document API added by WP-95;
- `crates/ops/src/{convert.rs, web_page.rs, theme_pdf.rs}`, `crates/cli/src/web_page.rs`.

Owns:
- `crates/ops/src/{convert.rs, web_page.rs, theme_pdf.rs, helper.rs, summary.rs}`, and `diagram.rs` only to call the shared `stop`;
- `crates/cli/src/web_page.rs`;
- `crates/docx/src/theme.rs` (only to add `theme_input_prepared`, a call to WP-95's crate-internal `template::convert::read_prepared`);
- tests in `crates/ops` and `crates/cli`.

## Deliver

1. **Slim `render-page` IPC (`ops/src/web_page.rs`, `cli/src/web_page.rs`).** Send only the face requests (`job.faces`) to `formwork render-page`, not the whole `PageJob` (body and base64 images up to 256 MB). The helper returns `{ css, missing }`; the parent assembles `job.page(&css)` (`web_page.rs:96-103, 158-176`). Bump `PROTOCOL` (both sides ship together).
2. **Parse once (`convert.rs`).**
   - `markdown_job` (`701-771`): get the fallback leading H1 title without parsing the body a second time (`document_title`).
   - `from_markdown` (`902-972`): use WP-95's prepared document (`PreparedMarkdown`, `prepare_markdown`, `markdown_to_docx_prepared`, and `theme_input_prepared`, which you add in `theme.rs`) so `--to docx,pdf,html` parses front matter, the AST and typography once instead of 3 to 5 times.
   - Running independent outputs in parallel (`std::thread::scope`) is allowed only if a timing shows a clear gain and peak memory does not grow noticeably. Warning order must stay deterministic, with a single `SMP-19` (FIX-37).
   - `check` (`781-834`): no repeated parses, and no `add_block_hashes` or Deflate `docx.save()` for output that is thrown away.
3. **Fewer copies and opens.**
   - `export_to` (`629-638`): rename the PDF from the temp folder to the destination; copy only on a cross-device error.
   - `docx_to_markdown` (`1113-1162`) and `Document::read` (`summary.rs`, left by WP-96b): open the DOCX ZIP once, using WP-95's `OpenedDocx` and `docx_to_markdown_opened`.
   - Helper clients (`web_page.rs:173`, `theme_pdf.rs:249`): WP-92a added `stop` in `diagram.rs` (wait up to a short grace after a clean exchange, then kill; kill at once on timeout or error). Move it to `helper.rs` and use it in all three clients. WP-97b already added `Cancel` and `next_line` there: build on them. Also fix the web-page cancel test in `crates/ops/tests/all/themes.rs`, whose "nothing cached" assert looks at the theme PDF cache instead of the page cache.

## Tests

Add to the existing test binaries:
- The `render-page` round trip sends only faces and embeds the same fonts into a page with large inline images.
- `--to docx,pdf,html` gives the same outputs and warnings as before, with a single `SMP-19`.
- `check` returns exactly the same warnings as before.

## Acceptance

- "Done means" passes; all CLI and MCP tests pass.
- No real organization name; never read `samples/`.
- Branch `wp/96a-shared-pipeline` from `main`, in `../md2docx-wp96a`.
- Report in at most 15 lines, with a before/after multi-format timing and what you cleaned up.
