# WP-93a: nested Markdown safety, no crash and no lost text (Opus)

Goal: nested or hostile Markdown never overflows the stack, explodes in memory, swallows text or loses content silently, in parsing and in the DOCX → Markdown round trip.

Read:
- AGENTS.md (principle 8: no silent content loss);
- SPEC §7 (`docs/spec/md-to-docx.md`), §8 (`docs/spec/docx-to-md.md`);
- `docs/pitfalls/INL.md`, `HTM.md`, `FTN.md`, `MTH.md` (MTH-01), `QUO.md`, `TYP.md`;
- `crates/docx/src/{markdown.rs, html_table.rs, typography.rs, emit.rs}`;
- `crates/docx/src/read/mod.rs` (`marked_alert`).

Owns:
- `crates/docx/src/markdown.rs`, `html_table.rs`, `typography.rs` (only `keep_code_tags`), `emit.rs`;
- `crates/docx/src/read/mod.rs` (only `marked_alert`);
- `crates/core/src/message.rs` (only for a new warning; reuse existing pitfall IDs where possible);
- the matching pitfall rows in `docs/pitfalls/` if a rule changes;
- tests and fixtures in `crates/docx/tests/` and `tests/fixtures/`.

## Deliver

1. **Depth and footnote caps (`markdown.rs`, `html_table.rs`).**
   - Cap `TagStack` depth (64 levels, as in `crates/math`) in `markdown.rs:627-652` and `html_table.rs:794`, so `<u><u>…</u></u>` cannot build an AST that overflows recursive walkers or `Drop`. Flatten deeper wrappers with a warning; keep the text.
   - `open_footnotes` (`markdown.rs:1098-1111`): cap the expanded footnote nodes and depth per document (`[^1]: [^2][^2]`, …) with an `FTN-*` warning instead of exhausting memory. Warn when a duplicate footnote definition replaces an earlier one (`markdown.rs:77-83`).
2. **Self-closing and cross-nested HTML.**
   - Recognize a trailing `/` in `tag_name` (`markdown.rs:1030-1042, 1189-1198`) and `html_table.rs:431-434`, so `<u/>`, `<td/>` and `<table/>` never open a tag (`<table/>` currently swallows the rest of an outer table).
   - Cross-nested Markdown and inline HTML (`*a <u>b* c</u>`, `markdown.rs:963-1017`) keeps all text, without double warnings when a clean pairing exists.
3. **Formula text in `<kbd>`, `<code>` and alt text.** `inlines_text` (`markdown.rs:689-702, 1115-1130`) and `plain_text` (`466-475, 994-998`) keep `Inline::Math` / `NodeValue::Math` text instead of `""`; warn when a line break, image or footnote inside `<kbd>` cannot be kept.
4. **No panic in `keep_code_tags`** (`typography.rs:150-151`): replace the unbounded regex alternation (`Regex::CompiledTooBig` panic) with a literal scan that cannot panic.
5. **Emitter and reader nesting (`emit.rs`, `read/mod.rs`).**
   - Escape a leading `[!NOTE]` (and other alert markers) in a plain `Block::Quote` (`emit.rs:123, 836-840`).
   - `indent_item` must not break fenced code, tables or headings that start a task item (`148-166, 286-300`) or a footnote (`20-26`).
   - `Inline::Math` starting with a space or `reads_as_text` punctuation (`733`) uses the ``$`…`$`` form; `Block::Math` containing `$$` (`142`) stays valid.
   - `marked_alert` (`read/mod.rs:599-617`): nested alerts of the same kind no longer merge into their parent.

## Tests

Add to `crates/docx/tests/all/`:
- 500 nested `<u>` completes with a warning, no stack overflow.
- A 25-step footnote DAG completes in milliseconds with a warning.
- `<table/>` in an HTML table cell keeps the following rows; `<u/>` keeps the following text.
- `<kbd>$x$</kbd>` and `![area $A = \pi r^2$](fig.png)` keep the formula text.
- Hundreds of HTML `<code>` tags do not panic in `typography.rs`.
- Round trips: plain quote starting with `[!NOTE]`, task and footnote starting with code or a table, `$ .5$`, nested alerts of the same kind.

## Acceptance

- "Done means" passes, plus `scripts/libreoffice-check.sh` and `scripts/schema-check.sh`. Existing fixtures and round trips pass.
- No real organization name; never read `samples/`.
- Branch `wp/93a-markdown-nesting-safety` from `main`, in `../md2docx-wp93a`.
- Report in at most 15 lines, with what you cleaned up.
