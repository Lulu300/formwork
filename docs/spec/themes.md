# 12. Built-in themes

Seven looks, each the same in the PDF and the [web page](web-page.md) as far as each output allows (V4-D11).

## How a theme is made

A theme is a manifest (`formwork_docx::theme::look`), a Typst file over the `fw-*` base (theme API 1, draft) and a CSS file over the base CSS. The manifest holds its design tokens (accent, text, headings, code and math fonts, size, cover, numbering, TOC show and depth, dark colours) and the front matter keys it reads. The tokens reach Typst through the `fw-document` dictionary the writer passes, and the CSS through `:root` variables. No theme holds its own copy of the shared defaults.

- `organization` falls back on the profile family's.
- The `to`, `from` and `abstract` keys may hold lists: names joined with ", ", abstract items as paragraphs. A mapping is left out + warning (SMP-14).
- The words a theme shows follow the document's `lang` ([words](profile-theme.md#per-language)).
- ISO dates show with month names (`20 November 2026`, `20 novembre 2026`) when Formwork has them for the language.
- A picture alone in its paragraph is a figure whose alt text is its caption, numbered in `article`, `report` and `spec`.

## The seven themes

- `paper` (default): GitHub's Markdown look. Inter, IBM Plex Mono. Title, subtitle and the values on one line; contents in a box; dark colours.
- `article`: a LaTeX article. Computer Modern (CMU Serif and CMU Typewriter Text, with Libertinus Math), justified text with indented paragraphs, centred title block with the `abstract`, numbered sections, contents with dot leaders, booktabs tables. Light only.
- `report`: a cover with an accent band (`organization`, title, subtitle), the `abstract` and the values; then the `history` table and the contents on their own page; serif text, sans headings in the accent colour, numbered; header with the title and version, footer with the organization, status and "Page x of y" counted after the cover. The web page shows the cover as a band. Light only.
- `memo`: a MEMO header with the `organization`, To (`to`), From (`from`, else the authors), Date (with the version) and Subject (title — subtitle); IBM Plex; no contents unless the theme shows it (`toc: { show: always }`).
- `spec`: `organization` · Specification above the title, a document control table, the `history`, the contents (the body starts on the next page), headings numbered to 1.1.1 with the number in the margin, gridded tables, line-numbered code, a DRAFT watermark while `status` starts with the word "draft" or "brouillon" (any case), header with the title, version and status.
- `docs`: online documentation. The web page has a top bar (organization, title, version) and its contents in a sticky sidebar on wide screens; the PDF a coloured top bar on each page and a contents card. Dark code blocks.
- `handout`: in the spirit of Tufte. A narrow text column and a wide margin that holds the footnotes as numbered sidenotes, the contents and the picture captions, in both outputs. Italic headings, full-width diagrams.
  - In the PDF, each page's margin is laid out in one pass: items go below one another from where they are called, and what no longer fits continues at the top of the next page. What fits on no page before the end of the body is printed after it + warning (SMP-13), so a note never overlaps another nor vanishes.
  - In the web page, the notes fall inline on a narrow screen. A footnote with more than paragraphs, or in a table, stays an endnote.

## Settings each theme honours

`accent`, `fonts`, `cover`, `toc` (`show`, `depth`), `numbering`, `header`, `footer`, `page`, `html` (`color_scheme`, `fonts`), `logo` and `custom` ([§6.1](profile-theme.md)).

- **Fonts.** A text font set alone also sets the headings of a theme that uses one family.
- **Cover.** The title page; a band in the web page.
- **Header and footer** hold field tokens and replace the theme's own text; page numbers stay. `{date}` shows as in the title block, `{organization}` falls back on the profile's, and a token that is no field nor front matter key gives SMP-15. A header or footer set by a language's `theme` override replaces the family's in that language.
- **Logo.** It shows at the top of the title block or cover in every theme, in the running header of the PDF themes that have one (`report`, `spec`, `docs`, `handout`) and in the top bar of the `docs` web page. Its alt text is the organization, else "Logo".
- **Not usable.** A setting a theme cannot use is kept and ignored + warning (SMP-12): dark colours for `report` and `article`.
