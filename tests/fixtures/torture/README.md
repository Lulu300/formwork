# Torture corpus

Synthetic Markdown documents that stress every construct Formwork reads, its extensions, the
text traps and deep nesting (WP-69). The harness is `crates/cli/tests/all/torture.rs`; it runs
each document end to end through the `formwork` binary with two profiles: the built-in
`default`, and `torture`, a synthetic French profile with a template of its own (numbered
headings, a cover, a TOC, a version table and a header).

```sh
cargo test -p formwork --test all torture::                # the corpus
FORMWORK_TORTURE_KEEP=1 cargo test -p formwork --test all torture:: -- --nocapture
                                                       # keeps every output and names the folder
```

`scripts/convert-fixtures.sh` also runs it with `FORMWORK_TORTURE_DOCX=<folder>`, so the
LibreOffice and schema checks open every torture DOCX.

## Layout

The folder is flat, so the per-pitfall fixture scanner of `crates/docx/tests/common` does not
read it.

- `<name>.md`: a document. Its name has no other dot. The prefix tells the family:
  `cm-` CommonMark and GFM, `fw-` Formwork extensions (math, Mermaid, alerts, markers,
  typography), `fm-` front matter, `tx-` text traps (encodings, line endings, control
  characters), `ns-` nesting, `pf-` a pitfall that needs a document of its own.
- `<name>.expect`: the sidecar, when the document needs more than the defaults.
- `<name>.back.md`: the Markdown DOCX → MD must give, when it is not the source byte for
  byte (a documented normalisation). The same for both profiles.
- Images (`*.png`, `*.jpg`, `*.gif`, `*.tiff`, `*.svg`): synthetic, made for this corpus.
- `.gitattributes`: keeps the line endings of the `tx-` documents that test them.

## Steps

For each profile: `convert` (MD → DOCX), `back` (DOCX → MD). Then once per document:
`check`, `pdf` (theme PDF) and `html` (web page). `libreoffice` and `schema` name the DOCX
validity checks of `scripts/`.

- Every step must give exactly the expected warning IDs. `MER-03` and `SMP-08` are ignored:
  they depend on the fonts of the computer.
- Every word of the document's text and code (three letters or more) must show in the DOCX
  and in the web page, unless the sidecar drops it. No text is lost silently.
- The web page must pass the safety checks: a strict CSP, no script, frame, object, form or
  `on*` attribute, no `javascript:` or remote URL, one inline style sheet without imports.

## Sidecar

One `key: value` per line; `#` starts a comment. `key@<profile>: value` overrides the key for
one profile. Without a sidecar, every step must pass with no warning and the Markdown must
come back byte for byte.

| Key | Value | Default |
|---|---|---|
| `warnings` | IDs of `convert`, space-separated | none |
| `back-warnings` | IDs of `back` | none |
| `check` | IDs of `check` | the `warnings` of the `default` profile |
| `theme` | the built-in theme of `pdf` and `html` | `paper` |
| `pdf-warnings`, `html-warnings` | IDs of the theme outputs | none |
| `equations` | Word equations in the DOCX body and footnotes | not counted |
| `html-equations` | equations in the web page (the DOCX TOC copies heading formulas) | `equations` |
| `dropped` | words the outputs may leave out, space-separated | none |
| `<step>-error` | part of the error message a step must fail with | the step must pass |
| `known` | `<step>[@profile] <ID> <what happens>` | none |

A `known` line marks a failure that is reported but not fixed yet, with its pitfall ID. It is
strict: when the step passes, the test fails and asks to remove the line. A `known` line on
`libreoffice` or `schema` keeps that DOCX out of the validity checks.
