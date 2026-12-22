# 6.1 Profile: theme part

The family `theme` record is the look of the PDF made through Typst and of the web page (§11, §12), for every language (V4-D12). Its presence, even empty (`theme: {}`), gives the profile a theme part. Every key is optional; an unset one takes the value of `base`. Built-in themes are not profiles (V4-D11), and `default` has no theme.

```yaml
theme:
  base: report               # built-in theme it starts from: paper (default), article, report, memo, spec, docs, handout
  accent: "#5E3A8C"          # #RRGGBB
  fonts: { text: Source Serif 4, headings: Inter, code: IBM Plex Mono }
  logo: theme/logo.svg       # a file of the package under theme/
  cover: true
  toc: { show: auto, depth: 2 }     # show: auto (the document's `toc`) | always | never; depth 1-6
  numbering: true
  header: "{title}"          # field tokens, as in output_name
  footer: "{organization} · Diffusion interne"
  notice: DIFFUSION INTERNE  # one line above the title (see "Texts")
  cover_note: "Document préparé par **{organization}** pour un usage interne."
  closing: "Pour toute question : [support](mailto:support@acme.example)"
  page: a4                   # a4 | letter
  html: { color_scheme: auto, fonts: embed }   # auto | light | dark; embed | system
  custom: { typst: theme/custom.typ, css: theme/custom.css }   # advanced, theme API 1
variants:
  en:
    template: templates/en.docx
    body: { start: marker }
    theme:                   # this language's override: texts, words, typography and pdf
      footer: "{organization} · Internal"
      notice: INTERNAL USE
      cover_note: ""         # no cover note in this language
      words: { contents: Table of contents }   # the changed words only
      typography: { space_before: nbsp }       # the theme's own rules (unlinked)
      pdf: default           # this language's PDF comes from the theme by default
  es:                        # no Word template: the theme alone serves it (format 3)
    fields: { title: { label: Título, required: true } }
```

## Per language

Only the texts, the words, the typography and the PDF default differ per language, in the variant `theme` override, which needs a family theme. An override that sets any of them is one; one that sets nothing (`theme: {}`) is removed on save.

**Texts.** `header`, `footer`, `notice` (one line above the title, or at the top of the cover), `cover_note` (under the title block, or at the foot of the cover) and `closing` (after the body, before the footnotes) are strings, on the family and in each override.

- A language uses its override's text, else the family's. An empty string (`""`) shows nothing in that language, which differs from an unset key.
- A text holds plain text, inline Markdown (emphasis, strong, code, links) and field tokens (`{title}`, `{organization}`, `{date}`, any field key; SMP-15). Links follow SMP-11.
- `cover_note` and `closing` take paragraphs separated by a blank line; in `notice` a line break is a space. A picture, raw HTML or block syntax shows as plain text + warning (SMP-20).

**Words.** `words` maps a word key (`contents`, `page`, `of`, `draft`…) to this language's text for it, holding only the words that differ from the built-in ones. It is never on the family record, where a `words` key is unknown (SMP-04), and never inherited by another language. A word key this Formwork does not know is kept, with no effect. A word the document's language has no built-in text for and the profile does not set shows in English + warning (SMP-19).

**Typography.** `typography` in an override has the shape of the variant's `typography` (§7.1). Absent, the theme outputs use the variant's rules (linked); present, even `{}`, they use it alone (unlinked). It is never inherited. `--typography off` (MCP `typography: false`) turns both off for one conversion.

**PDF default.** `pdf: default` makes the theme the source of that language's PDF. It is never `options.pdf_engine: theme`, which Formwork 4.0 refuses. A new mapping (`profile save`, MCP `save_profile`) that sets `pdf_engine: theme` or `typst` is an error naming the key and the right one. A stored profile that has it loads with the option unset + warning (PRF-09), and its next save drops it.

**ONLYOFFICE is never a profile option** (user decision, 2026-12-11), since Formwork 4.9 cannot read `options.pdf_engine: onlyoffice`. It is chosen for the conversion only (`--pdf-engine onlyoffice`, MCP `pdf_engine`, the app's Settings, §11). A new mapping that sets it is an error naming the key and those three ways. A file written by hand that has it loads as above (PRF-09).

## A language without a Word template

It has no `template` and no `body`, and its fields need no `target`: the theme shows their values on its cover and in its header and footer, by label. A variant with a template needs its `body`. A variant without a template, or with a theme override, in a profile without a theme is an error. Such a language makes a DOCX an error, and its PDF comes from the theme (PRF-08).

## Settings in the theme outputs

- **Apply as for Word**: `fields` (without their targets), `typography` (unless the override has its own), `output_name`, and the options `first_h1`, `date_format`, `math`, `mermaid` and `clean_file_names`.
- **Ignored**: `layout`, `page_numbers`, `body`, `styles`, `version_table`, `code_theme`, `styles_from_samples`, `page_break_after_toc`, `strip_heading_numbers` and `thematic_break`.

**Checks.** An unknown `base`, an accent that is not `#RRGGBB`, a TOC depth out of 1–6, a file outside `theme/`, or an unknown value (`page: a5`) is an error naming the key. An unknown key of a `theme` record is kept, with no effect + warning (SMP-04).

**Parts.** What a family or a language produces is its parts: `word`, `theme` or `word+theme` (`parts` in the JSON of `profile list`, MCP `list_profiles` and `get_profile`, and bundle dry runs).

## Theme files

The package entries under `theme/` are the theme's own: the `logo` (SVG, PNG or JPEG), and the custom Typst and CSS (`custom`, theme API 1: GUIDE "Themes"). The custom Typst may read only these named files.

- **Bounds.** They are read with the safe-path rule and the 64 MB bound of [unknown entries](profile-compat.md#unknown-files), and there are at most 256 of them (PRF-07). They are written after the previews.
- **Missing file.** A file the theme names that the package lacks gives a warning each time the package is read, and that setting has no effect (SMP-16).
- **When set** (`profile theme set --look`, MCP `save_profile`, the app), a logo that is not a picture, a custom Typst file that is not UTF-8, or files that would take the package past its bounds are refused.
- **Made elsewhere**, a package is checked at conversion: a bad logo is left out + warning, a custom Typst file that is not UTF-8 is an error of the theme PDF, never of the web page.
- **Trust.** Custom Typst and CSS can change or hide what a document shows: the import dry run and the import result say which profiles carry them (`custom_theme`).

**Hash.** The theme counts in the profile hash, and so do the `theme/` files (after the templates: each path, then its size and bytes), so that a new logo or custom file makes the previews stale. A package without `theme/` files keeps the hash it had in 4.0. Formwork 4.0 hashes a package without its `theme/` files. The hash recorded in a DOCX is never compared, so such a DOCX reads in 4.0 as any other, and previews rendered by one version show as stale in the other.

**Older versions.** Formwork 4.1 keeps `notice`, `cover_note`, `closing`, `words` and `typography` as unknown keys of the `theme` records, with no effect + SMP-04 each. Its theme then follows the Word typography and shows its own words.
