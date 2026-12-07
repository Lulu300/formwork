# WP-94b: nested Markdown correctness across DOCX, HTML and Typst writers (Opus)

Goal: fix nested Markdown rendering bugs across all three output writers (DOCX, HTML, Typst) and eliminate redundant per-occurrence image/diagram work in the DOCX writer.

Needs: WP-93b and WP-94a merged to `main`.

Read:
- AGENTS.md;
- SPEC §7 (`docs/spec/md-to-docx.md`);
- `docs/pitfalls/INL.md`, `docs/pitfalls/LNK.md`, `docs/pitfalls/FTN.md`, `docs/pitfalls/LST.md`, `docs/pitfalls/QUO.md`, `docs/pitfalls/COD.md` (COD-12), `docs/pitfalls/SMP.md`, `docs/pitfalls/FLD.md`;
- `crates/docx/src/write.rs`, `crates/docx/src/write/numbering.rs`;
- `crates/html-writer/src/writer.rs`;
- `crates/typst-writer/src/{body.rs, lib.rs}`.

Owns:
- `crates/docx/src/write.rs`, `crates/docx/src/write/numbering.rs`;
- `crates/html-writer/src/writer.rs` (all non-SVG-ID parts);
- `crates/typst-writer/src/body.rs`, `crates/typst-writer/src/lib.rs`;
- tests in `crates/docx`, `crates/html-writer` and `crates/typst-writer`.

## Deliver

1. **DOCX writer (`crates/docx/src/write.rs`, `write/numbering.rs`).**
   - **Inline nesting:** preserve hyperlink visual formatting on ``[`code`](url)`` (`write.rs:1255-1258`) instead of blindly overwriting `Hyperlink` with `CodeChar`; prevent invalid nested `<w:hyperlink>` (`1264-1299`, e.g. from nested `<a>` in HTML tables); propagate applicable run formatting or emit clean fallback where `Inline::Math` sits inside styled/linked runs.
   - **Lists inside alerts & nested alerts (`write.rs:934-1013`):** keep lists inside `Block::Alert` within the callout border/shading instead of breaking out to plain `ListBullet`, and indent nested `Block::Alert` inside another `Block::Alert`.
   - **Numbering levels (`write/numbering.rs:71-80`):** verify that a reused `template_abstract` actually defines levels `1..=8` (or synthesize missing levels) so deeply nested lists never emit `ilvl` pointing to undefined levels.
   - **Footnotes (`write.rs:551-575, 626-629, 1469-1490`):** do not index headings inside footnotes into document TOC/bookmarks (Word TOC cannot target `footnotes.xml`); ensure `<w:footnoteRef/>` is emitted in a visible leading paragraph rather than landing inside cell `(0,0)` of a leading table or inside a `w:vanish` comment paragraph.
   - **Footnote starting with a code block (left by WP-93a):** after a round trip through Word without the stored Markdown source, the first code line gains one leading space, from the space run written after the footnote mark. Fix it in `write.rs` (or in `crates/docx/src/read/inline.rs`, which this WP may change for this point only) and add a round-trip test.
   - **Perf nits in `write.rs`:**
     - Lazy `code::theme(...)` (`805-808`): skip initializing `THEMES` when `language` is `None`.
     - Check `ends_with_code` *before* evaluating `starts_with_code` (`1554`, which runs LaTeX→OMML on every `Block::Math`).
     - Cache loaded images by `src` (`1332-1352`) and rasterized Mermaid SVGs by source (`1356-1367`) before `image::load` / `image::render_svg`; move `Picture` bytes into `Package` without `.to_vec()` (`1456`).
     - Replace linear `bookmark_for` (`1302-1308`) and `image_entries` scans with a `HashMap`, and hoist `find_style_id` out of `toc_entries_xml` (`173-175`).
2. **HTML writer (`crates/html-writer/src/writer.rs`).**
   - **No invalid nested `<a>` tags (`733-768, 808-818`):** track `in_link: bool` on `Writer`. Inside a link, move or render `Inline::Footnote` reference outside the inner anchor (or close/reopen `<a>` around `<sup class="fn-ref">`), render remote images as plain text/alt without a nested `<a class="remote-image">`, and flatten nested `Inline::Link`.
   - **Fix `handout` sidenotes (`751-762, 972-976`):** tighten `sidenote_fits` to reject footnotes containing nested footnotes or standalone image paragraphs (so `<figure>` is never emitted inside `<span class="sidenote">` inside `<p>`).
   - **State save/restore & nesting consistency:** save/restore `in_table` and `capitals` in `footnote()` (`789-803`); handle `Block::Toc` inside nested blocks (`203, 227`) so `<!-- toc -->` in a quote/alert is not silently dropped; make standalone images consistent between single-paragraph and multi-paragraph list items (`600-616`) and avoid tagging plain items with `task-list` styling when mixed (`581-599`).
3. **Typst writer (`crates/typst-writer/src/body.rs`, `lib.rs`).**
   - **Fix `<fw-hN>` label collision (`body.rs:174-179`):** capture `let n = self.headings;` *before* calling `self.inlines(out, content)` so a heading containing a footnote with a heading gets its own unique label.
   - **Fix tight list detection (`body.rs:263`):** a list whose items are `[Paragraph]` or `[Paragraph, List]` is still tight (matching `emit.rs:277-283`), instead of marking any list with a sublist loose.
   - **Mixed task lists (`262-268`):** render task items without emitting both a bullet and a checkbox when mixed with plain items.
   - **Nested links & footnote figures (`375-406, 180-184`):** track `in_link` so a remote image inside a link does not emit `#link` inside `#link`, and emit inline/plain image (not numbered `#fw-figure`) for standalone images inside footnotes.
   - **Nested `Block::Toc` (`lib.rs:167-171`):** inspect nested blocks consistently when deciding TOC placement.

## Tests

Add to each crate's existing test binary:
- DOCX: ``[`code`](url)``, nested `<a>` in HTML table, list inside alert, nested alerts, footnote starting with a table or comment, heading inside footnote excluded from TOC, template missing `ilvl > 0`, repeated image/Mermaid dedup.
- HTML: `[text[^1]](url)`, `[![alt](https://example.com/a.png)](url)`, `handout` footnote with standalone image or nested footnote (valid HTML5, no `<figure>` in `<span>` and no nested `<a>`), `<!-- toc -->` inside a quote.
- Typst: heading with footnote containing a heading compiles cleanly with distinct `<fw-hN>` labels; tight list with nested sublist stays tight; mixed task/bullet list has no double marker; remote image inside link has no nested `#link`.

## Acceptance

- "Done means" passes, including `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`.
- No real organization name; never read `samples/`.
- Branch `wp/94b-writers-nesting` from `main`, in `../md2docx-wp94b`.
- Report in at most 15 lines, with what you cleaned up.
