# Formwork: specification index

Read the page your issue cites. Code and issues cite sections by number: the first column says where each number lives. Pitfall IDs such as TPL-07 are in [docs/pitfalls](../pitfalls/README.md).

| Section | Page | Answers |
|---|---|---|
| §1–5, §16, §17 | [overview.md](overview.md) | Purpose, principles, installers, architecture, crates, non-goals |
| §15 | [quality.md](quality.md) | Tests every change must pass, speed and memory targets |
| §6.1 | [profile.md](profile.md) | What a profile file holds, with an example; body start; default profile |
| | [profile-languages.md](profile-languages.md) | Which language applies, proofing language, adding and removing languages |
| | [profile-fields.md](profile-fields.md) | Targets, date formats, options, defaults, property fields, linked properties |
| | [profile-layout.md](profile-layout.md) | Layout rules and page numbers |
| | [profile-theme.md](profile-theme.md) | Theme part: look, texts, words, files |
| | [profile-compat.md](profile-compat.md) | How to add a key, unknown keys and files, originals, limits, format versions |
| | [profile-store.md](profile-store.md) | Store reads and writes, previews and their cache, pending templates |
| §6.2 | [front-matter.md](front-matter.md) | Front matter keys, which value wins, write-back. Also: [dates](front-matter-dates.md), [Markdown starter](front-matter-starter.md) |
| §6.3 | [embedded-metadata.md](embedded-metadata.md) | Metadata in the DOCX, plain mode |
| §6.4 | [review-file.md](review-file.md) | Comments and tracked changes |
| §7 | [md-to-docx.md](md-to-docx.md) | MD → DOCX: elements, headings, TOC. Also: [layout rules](md-to-docx-layout.md), [page numbers](md-to-docx-page-numbers.md), [formulas](md-to-docx-formulas.md), [Mermaid diagrams](md-to-docx-diagrams.md) |
| §7.1 | [typography.md](typography.md) | Typography |
| §8 | [docx-to-md.md](docx-to-md.md) | DOCX → MD |
| §9 | [images.md](images.md) | Images, both ways |
| §10 | [template-fields.md](template-fields.md) | Detection of fields, keys, places |
| | [template-fill.md](template-fill.md) | Filling controls, bound copies, linked properties, `IF` and `STYLEREF` results |
| | [template-marks.md](template-marks.md) | Marked templates, export |
| | [template-replace.md](template-replace.md) | Replacing a template, matching, the check |
| | [template-texts.md](template-texts.md) | Fixed texts of a template, copy from another language |
| | [template-layout.md](template-layout.md) | Layout report |
| | [template-bake.md](template-bake.md) | Baking the layout rules into the template |
| | [version-history.md](version-history.md) | Version bump, which version wins, version table |
| §11 | [pdf.md](pdf.md) | PDF engines, engine choice, Word, LibreOffice. Also: [ONLYOFFICE](pdf-onlyoffice.md), [theme PDF](pdf-theme.md) |
| §12 | [cli.md](cli.md) | CLI commands, results, `info`, Formwork folder. Also: [`convert`](cli-convert.md), [output files and `--write-back`](cli-files.md), [`profile`](cli-profiles.md), [`profile template`](cli-templates.md), [theme commands](cli-themes.md), [web page](web-page.md), [built-in themes](themes.md) |
| §13 | [mcp.md](mcp.md) | MCP server, results, cancel. Also: [document tools](mcp-documents.md), [profile tools](mcp-profiles.md), [template tools](mcp-templates.md) |
| §14 | [app.md](app.md) | App window, look, engine messages, helper processes |
| | [app-home.md](app-home.md) | Home page, history, recent files, pinned folders |
| | [app-convert.md](app-convert.md) | Profile picker, work screen, options, result |
| | [app-document.md](app-document.md) | Field form, version history and check of a document, new document |
| | [app-profiles.md](app-profiles.md) | Profile list, import, inspect, new profile, previews |
| | [app-editor.md](app-editor.md) | Editor: draft, language cards, replace and check, template texts |
| | [app-editor-fields.md](app-editor-fields.md) | Editor: Fields |
| | [app-editor-typography.md](app-editor-typography.md) | Editor: Typography, Advanced |
| | [app-editor-layout.md](app-editor-layout.md) | Editor: Layout, page numbers, bake window |
| | [app-editor-theme.md](app-editor-theme.md) | Editor: Appearance, theme texts, words and preview |
| | [app-settings.md](app-settings.md) | Settings and their keys |
| | [app-updates.md](app-updates.md) | Update check, install, what's new |
| | [app-live-changes.md](app-live-changes.md) | File watch, reload on focus |

Decisions cited in the spec and the code: `V4-Dn` are in the [V4 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/V4.md), `V3 Dn` and a bare `Dn` in the [V3 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/V3.md). IDs such as WP-121, FIX-39 or STUDY-74 name past tasks, whose pages are in [docs/work at v4.14.0](https://github.com/Lulu300/formwork/tree/v4.14.0/docs/work).
