# 12. The web page (`--to html`)

`--to html` writes one self-contained `.html` file from Formwork's own writer (`formwork-html`), never from raw HTML (V4-D11). It needs a theme ([outputs](cli-convert.md#outputs)). The page works offline.

## Content

Semantic HTML for every element of the model. The document is read as for the theme PDF: fields, `first_h1`, typography as for a DOCX (§7.1), formulas, diagrams.

- A title block shows the title, the subtitle and the other fields' values, as the theme PDF does. A leading `# Heading` becomes the title (HDG-05).
- Headings carry their GitHub slug as `id`, so `#slug` links work (LNK-01…03).
- Tables are rebuilt from the parsed table, merged cells included (TBL-09).
- Code is highlighted with CSS classes (`syntect`).
- Footnotes become endnotes with links back, task lists disabled checkboxes, GitHub alerts `div.alert` with `role="note"`.
- `<!-- toc -->`, `toc: true` or the theme's `toc: { show: always }` gives a `nav` down to the theme's TOC depth (3 by default).
- Comments stay HTML comments (SMP-01).
- **Formulas** become MathML Core, with the preparation and refusals of the other outputs. A refused formula stays code + warning (MTH-02).
- **Local pictures** are `data:` URIs, read as for the theme PDF: an SVG is redrawn self-contained, and never reads a file outside its own folder (IMG-04). A remote one is not fetched: its alt text links to it (SMP-02).
- **Mermaid diagrams** are the renderer's SVG, inline, their text as outlines and their ids prefixed per diagram. The DOCX, the theme PDF and the page of one conversion share each drawing. A refused diagram stays code (MER-02).

## Safety

Every text and attribute is escaped. Raw HTML keeps only its text (HTM-01). A link that could run code keeps only its text (SMP-11). The page holds no script.

Its Content-Security-Policy allows nothing from outside the page: only its own `<style>`, by its hash (`style-src-elem 'sha256-…'`), the `style` attributes of its tables and MathML (`style-src-attr 'unsafe-inline'`; MathML needs them for `\boxed` and the columns of `aligned` and `cases`), `data:` pictures and fonts, and no `<base>` or form target.

## Look

The CSS of the [theme](themes.md) over a base CSS, with `fw-*` tokens on `:root` that carry the theme's accent, fonts and size, light and dark.

- `html: { color_scheme: auto }` follows the reader's system. A theme with light colours only stays light (SMP-12).
- The words the look shows (alert titles, the contents title, the history and memo labels) are the theme outputs' shared ones, so the page and the theme PDF agree.
- `numbering: true` numbers the headings. The code colours come only with highlighted code.
- The profile's custom CSS (`custom.css`, theme API 1) comes after the theme's, each `<` written as the CSS escape `\3c ` so that it never leaves the `<style>` element. The page policy makes the reader's browser refuse anything it loads from outside the page (SMP-17).

## Fonts

The page embeds, as `@font-face` `data:` URIs, only the faces it shows: the regular text face, and the italic, bold, semibold, code and math faces only when it uses them. Each is reduced to the characters it shows in that face (`skera`). The text and headings families carry each other's characters and weights, since a theme sets some text in either (a kicker, a table, a caption).

- Only the `formwork` CLI holds the shipped fonts (`formwork-fonts`). Every caller makes the page without its fonts (`formwork-html-writer`) and sends only the faces it shows to the CLI's hidden `render-page` helper, which returns their `@font-face` rules. The caller then writes the page, whose body and pictures never reach the helper. The app links no font.
- A family Formwork does not ship is named first, then the base theme's shipped family stands in (SMP-03).
- Without a CLI, or when the helper fails, the page names its fonts without carrying them (SMP-07).
- `html: { fonts: system }` embeds none, needs no helper and gives the smallest file.

## File

The page follows the rules of [output files](cli-files.md). It is rendered in memory before anything is written, so its failure writes nothing. It is written before the PDF: a PDF that fails beside it is a partial result whose `output` is the page (D18).
