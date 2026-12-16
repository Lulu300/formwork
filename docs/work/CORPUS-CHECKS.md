# Corpus checks

Every document the DOCX validity checks open is accounted for (WP-164a, SPEC §15, pitfalls LAY-19 and MTH-01). `scripts/convert-fixtures.sh` writes the corpus; `scripts/libreoffice-check.sh` and `scripts/schema-check.sh` read it. This page says what each step guarantees and holds the comparison baseline for WP-164b.

## What fails

Each failure is printed as `FAIL <name>: <what>` on stderr, and the script exits nonzero.

| Check | Where | Fails on |
|---|---|---|
| Duplicate output name | `convert-fixtures.sh` | Two producers (templates, page-number, controls and marks examples, the torture test, a fixture directory name, the LAY-19 rules case) write the same `<name>.docx`. Each producer writes into its own stage first. |
| Zero-test filter | `convert-fixtures.sh` | The `torture::` cargo filter ran no passing test, or printed no `torture corpus: N documents` line. |
| Missing output | `convert-fixtures.sh` | A fixture conversion leaves no file or an empty one, or a torture document and profile has no export and no expected failure in its `.expect` (`known: convert\|libreoffice\|schema` or `convert-error`). |
| Empty corpus | `convert-fixtures.sh`, `schema-check.sh` | No fixture input, no torture document or no DOCX in the folder. |
| Bad archive | both | A DOCX that is not a readable ZIP (`unzip -Z1`, `unzip -t`) or whose listing lacks `word/document.xml`. `schema-check.sh` stops here, before any schema is fetched. |
| Part not stripped | `schema-check.sh` | `xsltproc` fails on a part. |

The intentional exclusions stay visible in the output: `Excluded by an expected failure: torture-<name>-<profile>`, the line `Torture selection: <documents> documents x 2 profiles: <exported> exported, <excluded> excluded`, and `Fixture selection: <n> documents converted`. Excluded: only `fm-toml` (convert-error, FMT-08), with both profiles. The torture test's own known failures at the steps `back`, `check`, `pdf` and `html` do not affect the export.

The functions live in `convert-fixtures.sh`, which runs `main` only when executed and which the three checks source. `scripts/fw/corpus.test.mjs` exercises them with synthetic archives and logs, stand-ins for `cargo` and `soffice`, and runs `schema-check.sh` on a sealed folder with a valid, a corrupt and a main-part-less archive. No private sample is read; the real corpus is `tests/fixtures/`.

## Shared corpus (WP-164b)

Two modes check the same documents.

- **Shared**, the CI default: `scripts/convert-fixtures.sh --corpus <folder>` writes the corpus once into a new or empty folder, then seals it. With `FORMWORK_CORPUS=<folder>` the three checks read it instead of converting. In CI, every push and pull request and every manual `CI` run with `jobs: linux` (input `corpus: shared`, the default) does this in the linux job.
- **Standalone**, the rollback and the local default: each of `libreoffice-check.sh`, `schema-check.sh` and `pdf-check.sh` runs `convert-fixtures.sh` into its own work folder. A manual `CI` run with `jobs: linux` and `corpus: standalone` uses it, as does any run without `FORMWORK_CORPUS`.

The seal, `formwork-corpus.seal`, is written last (under another name first) and holds `revision <commit>` (plus `+changes-<digest>` of `git diff --binary HEAD` when tracked files changed; untracked files do not count), `profile <cargo profile>` and one `file <path><TAB><sha256>` line per file, including the profiles and Markdown the templates example writes beside its documents. The folder is then made read-only. Root, as in the CI container, can still write it, so the digests are the guard: each check verifies the corpus before reading it and again in its exit trap, on success and failure.

| Rejected | Message |
|---|---|
| A partial generation: no seal | `FAIL corpus: <folder> has no seal: a partial generation, or not a corpus` |
| Another revision or cargo profile | `FAIL corpus: made at revision <a>, not at the checked-out <b>`, `… made with the cargo profile <a>, not <b>` |
| A changed, missing or added file, a link | `FAIL <name>: changed since the corpus was sealed`, `… missing from the sealed corpus`, `… not in the sealed corpus` |
| A check that changed the corpus | the above, then `<check>: the shared corpus changed during the check.` |
| `--corpus` on a used folder, a failed generation, a checkout changed meanwhile | `FAIL corpus: <folder> is not empty`, `Shared corpus: the generation failed; the corpus is not sealed.`, `FAIL corpus: the checkout changed during the generation; …` |

A rejected corpus stops the check before it reads any document (`The shared corpus <folder> is rejected; nothing was checked.`).

Each check writes only into its own `mktemp` folder, removed by its exit trap: the LibreOffice check its PDFs and its own LibreOffice profile (`-env:UserInstallation`), the schema check the stripped parts, the PDF check copies of its six documents, as `pdf_check` writes each PDF next to its DOCX. formwork-pdf runs every export on its own copy of the profile skeleton (PDF-04) in both modes. In CI the corpus is a `mktemp` folder in the job container: the step `Remove the shared corpus` (`if: always()`) removes it after success or failure, and the container's removal does after a cancellation. Locally, remove it with `chmod -R u+w <folder>` then `rm -rf <folder>`.

What the logs show differently: in shared mode, the selection lines (`Excluded by an expected failure: …`, `Torture selection: …`, `Fixture selection: …`, `Corpus: …`) and any build warning come once, from the `Shared corpus` step, instead of once per check; a failed conversion stops the job there, where the standalone LibreOffice check still opens the documents written.

Each check ends with `<check>: <s> s, <KiB> KiB in its work folder.` and `--corpus` with `Shared corpus: <n> documents sealed at <revision>; <s> s, <KiB> KiB.` A work folder only grows, so the peak temporary disk is the largest work folder in standalone mode, and the corpus plus the largest work folder in shared mode. Verifying 292 files takes about 0.1 s.

### Comparison

Local rehearsal on macOS (Apple Silicon, `FORMWORK_CARGO_PROFILE=dev`, shared machine under load, commit `83ab6868`, standalone then shared, warm build):

| Step | Standalone | Shared |
|---|---|---|
| Shared corpus | — | 32 s, 3 836 KiB |
| LibreOffice check | 265 s, 18 952 KiB | 265 s, 15 148 KiB |
| Schema check | 37 s, 14 944 KiB | 16 s, 11 140 KiB |
| PDF check | 39 s, 4 064 KiB | 17 s, 332 KiB |
| Total, peak temporary disk | 341 s, 18 952 KiB | 330 s, 18 984 KiB |

Parity: same selection and exclusion lines (2 excluded, `fm-toml`), LibreOffice opened 292 of 292 in both, 0 of 1 368 parts fail in both, the 292 `manifest` lines equal each other and the baseline below, the six PDF lines are identical, and the only warning is the macOS linker note of the debug build (once per conversion). One conversion costs about 30 s here, so shared mode saves two (about a minute), while the LibreOffice step varies by as much under load; peak disk is unchanged.

Linux CI on `a6d2973a`, same revision, image and runner, `jobs: linux` (step times):

| Step | Run 3811, standalone | Run 3812, shared |
|---|---|---|
| Shared corpus | — | 71 s, 3 976 KiB |
| LibreOffice check | 219 s | 119 s |
| Schema check | 41 s | 23 s |
| PDF check | 27 s | 3 s |
| Corpus steps | 287 s | 216 s |
| Linux job | 11 min 54 s | 9 min 14 s |
| Peak temporary disk | 24 604 KiB (largest work folder) | 24 632 KiB (corpus + largest work folder, 20 656 KiB) |

Parity on Linux: 292 of 292 LibreOffice opens and 0 of 1 368 parts failing in both, the 292 `manifest` lines identical to each other and to the baseline below, the same torture selection and exclusions, 6 of 6 PDFs, the same `ok`, `FAIL` and warning lines, both jobs green. Parity holds and the corpus steps take about 25 % less time at equal peak disk, so `shared` is the CI default; `corpus: standalone` stays as the rollback.

## Baseline for WP-164b

`FORMWORK_CARGO_PROFILE=dev scripts/schema-check.sh` on macOS (Apple Silicon, ECMA-376 5th edition schemas) at commit `398302e7b571975818f78019c59e0187a1889146` (two runs, identical manifests; the commit after it changes only this page). Result: 292 documents (154 torture exports: 78 documents x 2 profiles minus 2 excluded; 119 fixtures; the LAY-19 rules case; 18 synthetic templates and documents), 1368 validated parts, 0 failures. Parts per document: 1 part for 1 document, 2 for 6, 4 for 80, 5 for 195, 6 for 10.

The manifest is the sorted output of the script, `manifest <document> <validated parts>`. A later single-corpus run must print the same lines (the shared-mode rehearsal above does). The CI Linux run of the same SHA must print them too; any difference is a finding, not a baseline change.

```
manifest BRK-01-rule-vs-separator 5
manifest BRK-02-page-break-forms 5
manifest COD-01-whitespace 5
manifest COD-02-multi-line 5
manifest COD-03-fence-inside-code 5
manifest COD-04-language-tag 5
manifest COD-06-unknown-language 5
manifest COD-07-long-line 5
manifest COD-08-indented-block 5
manifest COD-09-short-block 5
manifest COD-12-adjacent-blocks 5
manifest ENC-01-bom 5
manifest ENC-03-tab-indent 5
manifest ENC-04-nfd-path 5
manifest FMT-01-yaml-coercions 5
manifest FMT-03-blank-line-before 5
manifest FMT-03-bom-before-delimiter 5
manifest FMT-04-later-rule 5
manifest FMT-05-unknown-keys 5
manifest FMT-06-author-forms 5
manifest FMT-07-iso-date 5
manifest FMT-08-toml-front-matter 5
manifest FMT-09-title-from-heading 5
manifest FMT-09-title-in-front-matter 5
manifest FTR-01-headings 5
manifest FTR-02-paragraphs 5
manifest FTR-03-emphasis 5
manifest FTR-04-inline-code 5
manifest FTR-05-fenced-code 5
manifest FTR-06-lists 5
manifest FTR-07-task-list 5
manifest FTR-08-blockquote 5
manifest FTR-09-table 5
manifest FTR-10-links 5
manifest FTR-11-image 5
manifest FTR-12-footnote 6
manifest FTR-13-horizontal-rule 5
manifest FTR-14-page-break 5
manifest FTR-15-toc-marker 5
manifest FTR-16-html-comment 5
manifest FTR-17-inline-html 5
manifest HDG-04-manual-numbers 5
manifest HDG-05-first-h1 5
manifest HDG-06-setext 5
manifest HDG-07-trailing-hash 5
manifest HTM-01-crossing-and-empty-tags 5
manifest HTM-01-html-blocks 5
manifest HTM-02-html-comments 5
manifest IMG-01-path-forms 5
manifest IMG-02-native-size 5
manifest IMG-04-image-formats 5
manifest IMG-05-alt-and-title 5
manifest IMG-07-repeated-image 5
manifest IMG-08-remote-url 5
manifest IMG-10-path-case 5
manifest INL-01-nested-emphasis 5
manifest INL-03-intraword-emphasis 5
manifest INL-05-bold-italic 5
manifest INL-07-code-with-backticks 5
manifest INL-10-formatted-link-text 5
manifest INL-11-html-inline-tags 5
manifest INL-12-strikethrough-forms 5
manifest LAY-04-content-width 5
manifest LAY-19-captions 5
manifest LAY-19-captions-rules 5
manifest LAY-20-number-columns 5
manifest LAY-21-list-intro 5
manifest LNK-01-anchor-bookmark 5
manifest LNK-02-accented-slug 5
manifest LNK-03-duplicate-headings 5
manifest LNK-04-link-forms 5
manifest LNK-05-spaces-in-url 5
manifest LNK-08-relative-md-link 5
manifest LST-01-two-lists 5
manifest LST-02-start-value 5
manifest LST-03-nesting 5
manifest LST-04-multi-block-items 5
manifest LST-05-loose-list 5
manifest LST-06-task-items 5
manifest LST-09-list-after-paragraph 5
manifest LST-10-adjacent-lists 5
manifest MER-01-families 5
manifest MER-01-word-saved 5
manifest MER-02-refused 5
manifest MTH-01-currencies 6
manifest MTH-01-math-off 5
manifest MTH-01-prices 5
manifest MTH-02-contexts 6
manifest MTH-02-display 5
manifest MTH-02-inline 5
manifest MTH-02-refused 5
manifest MTH-02-typography 5
manifest MTH-04-title 5
manifest QUO-01-nested-quotes 5
manifest QUO-02-quote-with-blocks 5
manifest QUO-03-alert-markers-and-nesting 5
manifest QUO-04-note-variants 5
manifest QUO-05-alert-with-blocks 5
manifest TBL-02-line-break-in-cell 5
manifest TBL-03-pipe-in-cell 5
manifest TBL-05-alignment 5
manifest TBL-07-header-row 5
manifest TBL-08-extra-cells 5
manifest TBL-09-column-span 5
manifest TBL-09-row-and-column-spans 5
manifest TBL-09-row-span 5
manifest TBL-10-adjacent-tables 5
manifest TXT-01-escaped-characters 5
manifest TXT-02-escaped-line-starts 5
manifest TXT-03-literal-html-and-entities 5
manifest TXT-04-hard-break 5
manifest TXT-05-hard-wrapped 5
manifest TXT-06-french-nbsp 5
manifest TXT-07-typography 5
manifest TXT-10-emoji 5
manifest TXT-11-blank-lines 5
manifest TYP-01-exclusions 5
manifest TYP-02-em-dash 5
manifest TYP-03-dates-and-numbers 5
manifest TYP-04-way-back 6
manifest baked 5
manifest baked-output 5
manifest controls 4
manifest controls-output 4
manifest corp 2
manifest dotx-output 2
manifest first-heading 2
manifest first-heading-output 2
manifest marks-marked 4
manifest marks-output 4
manifest marks-plain 4
manifest marks-unmarked 4
manifest no-styles 1
manifest no-styles-output 2
manifest page-numbers-cover-section 4
manifest page-numbers-first-page 6
manifest page-numbers-rewrite 4
manifest plain 2
manifest torture-cm-code-default 5
manifest torture-cm-code-spans-default 5
manifest torture-cm-code-spans-torture 4
manifest torture-cm-code-torture 4
manifest torture-cm-emphasis-default 5
manifest torture-cm-emphasis-redundant-default 5
manifest torture-cm-emphasis-redundant-torture 4
manifest torture-cm-emphasis-torture 4
manifest torture-cm-escapes-default 5
manifest torture-cm-escapes-torture 4
manifest torture-cm-footnotes-default 6
manifest torture-cm-footnotes-torture 5
manifest torture-cm-footnotes-traps-default 6
manifest torture-cm-footnotes-traps-torture 5
manifest torture-cm-headings-default 5
manifest torture-cm-headings-empty-default 5
manifest torture-cm-headings-empty-torture 4
manifest torture-cm-headings-torture 4
manifest torture-cm-html-comment-multiline-default 5
manifest torture-cm-html-comment-multiline-torture 4
manifest torture-cm-html-default 5
manifest torture-cm-html-empty-blocks-default 5
manifest torture-cm-html-empty-blocks-torture 4
manifest torture-cm-html-torture 4
manifest torture-cm-images-default 5
manifest torture-cm-images-missing-default 5
manifest torture-cm-images-missing-torture 4
manifest torture-cm-images-torture 4
manifest torture-cm-links-default 5
manifest torture-cm-links-empty-url-default 5
manifest torture-cm-links-empty-url-torture 4
manifest torture-cm-links-torture 4
manifest torture-cm-lists-default 5
manifest torture-cm-lists-middle-item-default 5
manifest torture-cm-lists-middle-item-torture 4
manifest torture-cm-lists-quote-default 5
manifest torture-cm-lists-quote-torture 4
manifest torture-cm-lists-table-heading-default 5
manifest torture-cm-lists-table-heading-torture 4
manifest torture-cm-lists-torture 4
manifest torture-cm-paragraphs-default 5
manifest torture-cm-paragraphs-torture 4
manifest torture-cm-quotes-adjacent-nested-default 5
manifest torture-cm-quotes-adjacent-nested-torture 4
manifest torture-cm-quotes-default 5
manifest torture-cm-quotes-torture 4
manifest torture-cm-tables-default 5
manifest torture-cm-tables-torture 4
manifest torture-cm-tasks-default 5
manifest torture-cm-tasks-torture 4
manifest torture-fm-all-keys-default 5
manifest torture-fm-all-keys-torture 4
manifest torture-fm-bom-blank-default 5
manifest torture-fm-bom-blank-torture 4
manifest torture-fm-dates-default 5
manifest torture-fm-dates-torture 4
manifest torture-fm-later-rule-default 5
manifest torture-fm-later-rule-torture 4
manifest torture-fm-none-default 5
manifest torture-fm-none-torture 4
manifest torture-fm-null-values-default 5
manifest torture-fm-null-values-torture 4
manifest torture-fm-theme-keys-default 5
manifest torture-fm-theme-keys-torture 4
manifest torture-fm-theme-mapping-default 5
manifest torture-fm-theme-mapping-torture 4
manifest torture-fm-title-h1-default 5
manifest torture-fm-title-h1-torture 4
manifest torture-fm-title-math-default 5
manifest torture-fm-title-math-torture 4
manifest torture-fm-version-unquoted-default 5
manifest torture-fm-version-unquoted-torture 4
manifest torture-fm-yaml-anchors-default 5
manifest torture-fm-yaml-anchors-torture 4
manifest torture-fw-alerts-default 6
manifest torture-fw-alerts-in-list-default 5
manifest torture-fw-alerts-in-list-torture 4
manifest torture-fw-alerts-torture 5
manifest torture-fw-alerts-unknown-default 5
manifest torture-fw-alerts-unknown-torture 4
manifest torture-fw-markers-default 5
manifest torture-fw-markers-torture 4
manifest torture-fw-math-default 6
manifest torture-fw-math-dollars-default 5
manifest torture-fw-math-dollars-known-default 5
manifest torture-fw-math-dollars-known-torture 4
manifest torture-fw-math-dollars-torture 4
manifest torture-fw-math-double-dollars-default 5
manifest torture-fw-math-double-dollars-torture 4
manifest torture-fw-math-refused-default 5
manifest torture-fw-math-refused-torture 4
manifest torture-fw-math-torture 5
manifest torture-fw-mermaid-broken-default 5
manifest torture-fw-mermaid-broken-torture 4
manifest torture-fw-mermaid-default 5
manifest torture-fw-mermaid-torture 4
manifest torture-fw-typography-en-default 5
manifest torture-fw-typography-en-torture 4
manifest torture-fw-typography-fr-default 5
manifest torture-fw-typography-fr-torture 4
manifest torture-ns-deep-default 5
manifest torture-ns-deep-torture 4
manifest torture-ns-everything-default 6
manifest torture-ns-everything-torture 5
manifest torture-ns-very-deep-default 5
manifest torture-ns-very-deep-torture 4
manifest torture-pf-code-theme-default 5
manifest torture-pf-code-theme-torture 4
manifest torture-pf-date-lang-de-default 5
manifest torture-pf-date-lang-de-torture 4
manifest torture-pf-date-lang-ja-default 5
manifest torture-pf-date-lang-ja-torture 4
manifest torture-pf-fake-toc-default 5
manifest torture-pf-fake-toc-fr-default 5
manifest torture-pf-fake-toc-fr-torture 4
manifest torture-pf-fake-toc-torture 4
manifest torture-pf-front-matter-profile-default 5
manifest torture-pf-front-matter-profile-torture 4
manifest torture-pf-heading-numbers-default 5
manifest torture-pf-heading-numbers-torture 4
manifest torture-pf-html-hostile-default 5
manifest torture-pf-html-hostile-torture 4
manifest torture-pf-html-table-list-cell-default 5
manifest torture-pf-html-table-list-cell-torture 4
manifest torture-pf-html-table-plain-default 5
manifest torture-pf-html-table-plain-torture 4
manifest torture-pf-html-tables-default 5
manifest torture-pf-html-tables-torture 4
manifest torture-pf-options-off-default 5
manifest torture-pf-options-off-torture 4
manifest torture-pf-pdf-engine-theme-default 5
manifest torture-pf-pdf-engine-theme-torture 4
manifest torture-pf-tab-indent-default 5
manifest torture-pf-tab-indent-torture 4
manifest torture-pf-typst-lookalikes-default 5
manifest torture-pf-typst-lookalikes-torture 4
manifest torture-pf-unsafe-links-default 5
manifest torture-pf-unsafe-links-torture 4
manifest torture-tx-bom-default 5
manifest torture-tx-bom-torture 4
manifest torture-tx-control-chars-default 5
manifest torture-tx-control-chars-torture 4
manifest torture-tx-cr-only-default 5
manifest torture-tx-cr-only-torture 4
manifest torture-tx-crlf-default 5
manifest torture-tx-crlf-torture 4
manifest torture-tx-long-lines-default 5
manifest torture-tx-long-lines-torture 4
manifest torture-tx-mixed-eol-default 5
manifest torture-tx-mixed-eol-torture 4
manifest torture-tx-unicode-default 5
manifest torture-tx-unicode-torture 4
manifest torture-tx-xml-lookalikes-default 5
manifest torture-tx-xml-lookalikes-torture 4
```
