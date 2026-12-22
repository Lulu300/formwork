## 6. Core concepts

### 6.1 Profile

The [V4 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/V4.md) explains the decisions `V4-Dn` cited here and `D2` on originals, and the [V3 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/V3.md) the decisions `V3 Dn` and `D11`.

A profile is a family of language variants (V3). The family holds the id, name, organization, kind, output name pattern and default language. Since 4.14 the name, organization, kind and output name pattern of an installed profile are changed on their own by `profile set` and MCP `set_profile` (the rest of the profile is written back unchanged; a pattern with an unclosed or empty `{}` key is refused, PRF-02), and the styles of a variant's template that the `styles` mapping can name are listed by `profile template styles` and MCP `template_styles` (TPL-15). Each variant holds its own Word template and settings: fields, body start, version table, styles and options. Since 4.1 (V4-D12, model B) a profile holds **Word templates** ("Modèles Word", one per language), a **theme** ("Thème", one look for every language), or both: what it holds decides what it can produce (§12, "Outputs"). Shared as a single file:

```
corp.formwork-profile          (zip)
├── profile.yaml
├── templates/
│   ├── fr.docx                (.docx or .dotx, one per variant)
│   └── en.docx
├── originals/                 (4.1, optional: each template as the user gave it)
│   └── fr.docx                (named by the variant's `original:` key)
├── previews/                  (V3, optional: images of a sample document per variant)
│   └── fr/
│       ├── previews.yaml      (pages, engine, date, profile hash)
│       ├── 1.png
│       └── 2.png
└── theme/                     (4.1, optional: the logo, custom.typ, custom.css and other theme files)
```

```yaml
format_version: 2
id: corp
name: Corporate document
organization: ACME           # optional; profiles without one show under "Sans organisation"
kind: Report                 # optional kind of document
output_name: "{title}-V{version}"        # output file name pattern, shared by the variants
default_lang: fr             # the variant used when no language is asked for
modified: 2026-11-15T10:03:00Z  # last save, UTC; set by Formwork, absent in older files
theme:                       # 4.1, optional: the theme part, for every language (below)
  base: report
  accent: "#5E3A8C"

variants:                    # keyed by language code
  en:
    template: templates/en.docx
    body: { start: after-toc }
    fields:
      title: { label: Title, target: "text:TITLE", required: true }
      access: { target: "choice:Access level", options: [Public, Internal, Restricted, Confidential], default: Restricted }
    option_aliases:          # 4.0.4, optional: the option labels of other languages, by field
      access: { Libre: Public, Groupe: Internal, Limitée: Restricted, Confidentielle: Confidential }
  fr:
    template: templates/fr.docx      # path inside the package

    body:
      start: after-toc       # marker | after-toc | first-heading | replace-all  (proposed by inspect)

    fields:                  # front matter key → place in the template
      title:      { label: Titre, target: "text:TITRE", required: true }
      version:    { target: "text:x.yz", format: "x.yz" }
      scope:      { target: "text:Groupe XXX" }
      applicable: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy", default: { date: file } }
      issued:     { source: date, target: "text:XX juin 2026", format: "d MMMM yyyy", default: { date: conversion } }
      owner:      { target: "text:Prénom NOM et rôle#1" }
      approvers:  { target: "text:Prénom NOM et rôle#2" }
      access:     { target: "choice:Accessibilité", options: [Libre, Groupe, Limitée, Confidentielle], default: Limitée }
      related:    { target: "text:Documents associés", multiple: true }   # 4.12: several values, one per line
      status:     { disabled: true }

    version_table:
      header: [Version, Date, Suivi des versions]   # header row; may sit inside a larger table
      columns: [version, date, changes]             # history keys, same order
      date_format: "MM/yy"
      order: oldest-first

    styles:                  # overrides only; defaults otherwise (see §7)
      code_block: "Code Block"
      table: "Table Grid Light"
      table_text: "Texte tableau"

    options:
      first_h1: title        # title | heading | keep; title when unset (see PITFALLS HDG-05)
      strip_heading_numbers: true  # default: on when the template numbers its headings (HDG-04)
      date_format: "dd/MM/yyyy"
      code_theme: "InspiredGitHub"
      thematic_break: rule   # rule | hidden   (see PITFALLS BRK-01)
      pdf_engine: auto       # auto | word | libreoffice (never theme: see the theme part; never onlyoffice)
      styles_from_samples: true  # styles take the look of the template samples (TPL-16)
      page_break_after_toc: true  # body starts on a new page after the TOC (TPL-18)
      toc_update_on_open: false   # Word asks, then fills the TOC page numbers on open (FLD-01); off when unset
      clean_file_names: true # names from output_name lose accents, spaces and symbols (§12)
      math: true             # $…$, $$…$$ and ```math are formulas (§7); false keeps $ as text (MTH-01)

    typography:              # optional; unset rules follow the variant language (§7.1)
      em_dash: parentheses
      dates: "dd/MM/yyyy"

    layout:                  # optional (V4); unset rules leave the template as it is
      tables:
        width: content       # content | page; unset follows the table style (4.12)
        split_rows: false    # false: a table row never splits across pages
        cell_padding:        # 4.7: lengths, 0 to 2 cm
          horizontal: 0.2cm  # left and right
          vertical: 0.05cm   # top and bottom
        borders: grid        # 4.7: grid | horizontal; only for a table style without borders
        align_numbers: true  # 4.12: columns of numbers right-aligned without ---:
      images:                # 4.7: pictures alone in their paragraph, diagrams included
        max_width: 80        # percent of the text width, 10-100
        align: center        # left | center | right
        captions: true       # a numbered caption under each picture with a title
      body:                  # 4.7: on the style Formwork Body, never on Normal
        first_line_indent: 1cm  # 0 to 5 cm; 0 removes the template's indent
        justify: true        # false aligns left
        line_spacing: 1.15   # 1 to 3 times single spacing
      lists:                 # 4.12
        keep_with_intro: true  # a list stays with the paragraph before it, a short one whole
      headings:
        page_break_before: [1]  # levels 1-6 that start a new page; [] removes the template's breaks
        page_break_after: [1]   # 4.5: levels 1-6 whose next block starts a new page
        keep_with_next: true
        numbering: false     # 4.7: true numbers the headings, false removes the template's numbers
      widow_control: true
      toc_levels: 3          # 1-9

    page_numbers:            # 4.1, optional; unset settings follow the template
      enabled: true          # false removes the template's number
      format: page_of_total  # number (3) | of_total (3 / 12) | page_of_total (Page 3 of 12)
      position: right        # left | center | right

    align_proofing: true     # 4.4, optional: styles in another proofing language take the document's (TPL-14)

    linked_properties: [Title]  # 4.10, optional: properties bound to the controls of their field (TPL-40)

    theme:                   # 4.1, optional: what this language changes in the theme (below)
      footer: "{organization} · Diffusion interne"
```

**Format 1** (Formwork 2.0.0) is still read: a `profile.yaml` without `format_version` is one variant's keys at the top level (`id`, `name`, `template`, `output_name`, then `body`, `fields`… as in a variant). It loads as a family with that one variant. Its language is the template's default proofing language, reduced to its primary subtag (`fr-FR` → `fr`): the `w:lang` of its `Normal` style (the paragraph style with `w:default="1"`) in `styles.xml`, else the one of the default run properties (`w:docDefaults`), else `und`. Word users set the proofing language on `Normal` and often leave English in the defaults. The same rule gives the language of `profile new` without `--lang` and the proofing language that `info` reports for a plain Word file. Loading never rewrites a stored file; saving, importing or editing writes format 2. Formwork 2.0.0 cannot read format 2.

**Variant choice**, by primary language subtag (`fr-FR` finds `fr`): the explicit language (`--lang`, MCP `lang`), else the front matter `lang` of a Markdown file, else `default_lang`. For a DOCX, the variant language recorded in its metadata (`ProfileRef.lang`) comes before its embedded front matter `lang`: it is the variant the file was built with, and the front matter `lang` only serves files written by 2.0.0, which record none. A language the family lacks gives the `default_lang` variant + warning naming both languages (PRF-03). The document's language counts only for a family with several variants: a family of one variant has no choice to make, so a document `lang` gives it no PRF-03; an explicit language it lacks does. The engine converts with one variant merged with the family data.

**Proofing language.** The output proofs in the document `lang`, else in the language asked for the conversion (`--lang`, MCP `lang`) as given, region included, else in the variant language when the template proofs in another one (a variant copied from another language's template). It replaces the template's proofing language (as found above: `Normal`, else the defaults) in the document defaults and in every style that holds it, except the code styles; a style in another language keeps it. A bare subtag is written with the template's tag for that language, else its usual region (`de` → `de-DE`), since Word proofs no text in a bare one; a bare subtag with no known region leaves the template's language + warning (TPL-14).
- **One proofing language** (`align_proofing`, 4.4): a variant key, `true` or absent (off). On, every style the template sets in another proofing language takes the document's as well (an English `Heading 2` in a French template is proofed in French), except the code styles and the styles that are not proofed (`w:noProof`), which keep theirs. Off, the styles keep their language as above, and `inspect`, `profile new`, `profile template check` and a template replace warn, naming them and the option (TPL-14). A variant without it is written byte for byte as before; it is a variant key, not an `options` key, so that Formwork 4.3 and older keep it as a key they do not know (PRF-06) and convert without it. It counts in the profile hash. A variant mapping (`profile save`, MCP `save_profile`) sets it, and one that leaves it out keeps it.

**Typography** (`typography`, V3): the typography rules of the variant, rule by rule (§7.1). A variant without the record, or a rule it leaves unset, takes the default of the variant language.

**Layout** (`layout`, V4-D3): the layout rules of the variant, applied to the output at conversion; the profile's template never changes.
- **Unset means "as the template".** The boolean rules and the heading levels have three states: as the template, on, off. Off exists so that a profile can remove what the template does (a page break before every `Heading 2`). The table width is the one rule without an "off": unset follows the profile's table style, which gives `content` unless the style is 100 % wide (4.12, below).
- `tables.width`: `content`, the columns fit their content; `page`, the table spans the text width with equal columns, as in Formwork 3.0. Unset (4.12), the table follows the profile's table style: `page` when its `w:tblW` (along `w:basedOn`) is 100 % wide, as a bake writes it (§10), else `content` as before (LAY-09). A bake into the table style also changes the template's own tables that use it (cover, header, version table).
- `tables.split_rows: false`: a row of a body table never splits across pages; `true` lets rows split. Unset, rows may split unless the profile's table style says otherwise; from 4.12 a style that keeps rows whole (`w:cantSplit` in its `w:trPr`) gets `w:cantSplit` written on each row, so LibreOffice, which ignores it in a style, keeps them whole too (LAY-09).
- **Table rules and the template.** Formwork writes the body tables itself and never copies the template's sample tables, so what those samples do (fit their content, keep rows whole) never reaches the output. Detection reports the table style alone (100 % wide, whole rows: what an unset rule writes), as a hint; a table rule is never marked a no-op. What reaches the output is the profile's table style: its borders, cell padding, and from 4.12 its full width and whole rows, as above.
- `headings.page_break_before`: the heading levels (1 to 6, each once) whose headings start a new page; the levels left out never do, so `[]` removes the breaks of the template's heading styles.
- `headings.page_break_after` (4.5): the heading levels (1 to 6, each once) after which the next block starts a new page (LAY-12). No template style can do it, so it has two states only: unset or `[]` breaks after no heading.
- `headings.keep_with_next`: a heading stays on the same page as the paragraph after it.
- `widow_control`: widow and orphan control for the whole document.
- `toc_levels`: how many heading levels the TOC lists, 1 to 9. Unset, a template TOC keeps its own depth (TPL-10), and a TOC Formwork writes lists 3 levels.
- **Lengths (4.7)** are a number with at most two decimals and a unit, `cm`, `mm`, `pt` or `in` (`1.25cm`, `6pt`, `0.5in`); a bare `0` needs none. They are written back in the unit given, without trailing zeros (`1.50cm` → `1.5cm`).
- `tables.cell_padding` (4.7, LAY-15): the space between the border of a body table's cells and their text, `horizontal` (left and right) and `vertical` (top and bottom), each 0 to 2 cm. A side pair left unset follows the table style.
- `tables.borders` (4.7, LAY-16): the borders of a body table whose table style draws none: `grid` (around the table and between every row and column) or `horizontal` (above and below the table and between its rows). A table style with borders keeps its own, so the rule then does nothing. Unset, such a table has no borders, as before.
- `images.max_width` (4.7, LAY-13): the widest a picture may be, 10 to 100 percent of the text width; unset is 100, the cap of IMG-02.
- `images.align` (4.7, LAY-14): where a picture alone in its paragraph goes, `left`, `center` or `right`. Unset, it follows the body style's alignment, as before.
- `images.captions` (4.7, LAY-19): `true` puts a numbered caption under each picture that has a title (`![alt](file.png "Title")`, a diagram's `accTitle`): `Figure 1: Title`, with the label of the variant's language. No template captions the pictures Formwork writes, so it has two states only: unset or `false` writes none.
- `body` (4.7, LAY-17): the body paragraphs. `first_line_indent`, 0 to 5 cm (`0` removes the template's indent); `justify`, `true` (justified) or `false` (aligned left); `line_spacing`, 1 to 3 times single spacing, with at most two decimals (`1.15`). The rules go on a paragraph style of their own, `Formwork Body`, which the body paragraphs take, never on `Normal` or another style of the template, which the cover, the tables and the other roles inherit (§7).
- `tables.align_numbers` (4.12, LAY-20): `true` right-aligns each column of a body table whose non-empty body cells are all numbers or amounts (`1 234,50 €`, `1,234.50`, `1.234,50`, `-12 %`), its header cells too. A column the Markdown aligns (`:--`, `---:`) keeps its alignment. No template aligns the tables Formwork writes, so it has two states only: unset or `false` aligns nothing.
- `lists.keep_with_intro` (4.12, LAY-21): `true` keeps the paragraph right before a list on the page of its first item, and a list of at most 8 items, nested items counted, on one page with it: Word moves them to the next page together. No style can tell a list's introduction, so it has two states only: unset or `false` keeps nothing.
- **Word only.** The layout rules shape the Word output and the PDF made from it; the themes (PDF through Typst, web page) do not apply them, `tables.align_numbers` and `lists.keep_with_intro` included.
- `headings.numbering` (4.7, LAY-18): `false` removes the numbers of the template's heading styles, `true` numbers the heading styles of a template that does not (`1`, `1.1`, `1.1.1`…). Unset, the headings are numbered as the template numbers them.
- A level, a TOC depth, a width, a length or a line spacing out of range, a level listed twice, a length that is not one (`1,5cm`, `2`), or an unknown value (`width: wide`, `align: justify`) is an error naming the key. Unknown keys are ignored, as in the rest of the profile.
- **Compatibility.** The profile format stays 2: Formwork 3.0.x reads and converts such a profile without the rules, but drops the record when it imports or saves the profile. A variant without `layout:` is written exactly as before. Formwork 4.4 and older read and convert a record with `headings.page_break_after` without it, but drop it when they save the profile, as they drop any key of `layout:` they do not know. In the same way, Formwork 4.6 and older read and convert a record with the 4.7 keys (`tables.cell_padding`, `tables.borders`, `images`, `body`, `headings.numbering`) without them, and drop them when they save; a record without them is written byte for byte as by 4.6. Formwork 4.11 and older do the same with the 4.12 keys (`tables.align_numbers`, `lists`). A template baked with the body rules (§10) holds `Formwork Body`, which 4.6 does not use: its body paragraphs stay in the body style. The record counts in the profile hash, so previews rendered before a layout change count as stale.
- **Bypass.** `enabled: false` in the record skips every rule, the table width included: the output is laid out as in Formwork 3.0. A conversion request can set it for that conversion only, without changing the profile.

**Page numbers** (`page_numbers`, 4.1): the page number in the footer of the body section's pages, applied to the output at conversion (§7).
- A variant key of its own, next to `layout:`, not inside it: Formwork 4.0 keeps the variant keys it does not know (PRF-06) but drops unknown keys inside `layout:`, so a 4.0 user who saves the profile keeps the setting. 4.0 converts without it.
- Each setting is optional, unset meaning "as the template": `enabled` (`true`, `false`); `format`, `number` ("3"), `of_total` ("3 / 12") or `page_of_total` ("Page 3 of 12", "Page 3 sur 12" in a French variant); `position`, `left`, `center` or `right`. An unknown value is an error naming the key.
- `layout.enabled: false` (and `--layout off`, MCP `layout: false`) skips it too. The record counts in the profile hash.

**Theme part (4.1, V4-D12).** The family `theme` record is the look of the PDF made through Typst and of the web page (§11, §12), for every language. Its presence, even empty (`theme: {}`), gives the profile a theme part. Every key is optional; an unset one takes the value of `base`.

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
  notice: DIFFUSION INTERNE  # 4.2: one line above the title (texts: below)
  cover_note: "Document préparé par **{organization}** pour un usage interne."   # 4.2
  closing: "Pour toute question : [support](mailto:support@acme.example)"        # 4.2
  page: a4                   # a4 | letter
  html: { color_scheme: auto, fonts: embed }   # auto | light | dark; embed | system
  custom: { typst: theme/custom.typ, css: theme/custom.css }   # advanced, theme API 1
variants:
  en:
    template: templates/en.docx
    body: { start: marker }
    theme:                   # this language's override: texts, words, typography and pdf
      footer: "{organization} · Internal"
      notice: INTERNAL USE   # 4.2
      cover_note: ""         # 4.2: no cover note in this language
      words: { contents: Table of contents }   # 4.2: the changed words only
      typography: { space_before: nbsp }       # 4.2: the theme's own rules (unlinked)
      pdf: default           # this language's PDF comes from the theme by default
  es:                        # no Word template: the theme alone serves it (format 3)
    fields: { title: { label: Título, required: true } }
```

- **One look per profile.** Only the texts (header, footer and, 4.2, notice, cover note and closing), the words, the typography and the PDF default differ per language, in the variant `theme` override, which needs a family theme. An override that sets any of them, even only `words` or only `typography`, is one; one that sets nothing (`theme: {}`) is removed on save. Built-in themes are not profiles (V4-D11); `default` has no theme.
- **Theme texts (4.2, V4-D13).** `notice` (one line above the title, or at the top of the cover), `cover_note` (under the title block, or at the foot of the cover) and `closing` (after the body, before the footnotes) are strings, on the family and in each override, as `header` and `footer`. A language uses its override's text, else the family's: an empty string (`""`) shows nothing in that language, which differs from an unset key. A text holds plain text, inline Markdown (emphasis, strong, code, links) and field tokens (`{title}`, `{organization}`, `{date}`, any field key), filled as in the header and footer (SMP-15); links follow SMP-11. `cover_note` and `closing` take paragraphs separated by a blank line; in `notice` a line break is a space. A picture, raw HTML or block syntax shows as plain text + warning (SMP-20).
- **Theme words (4.2).** `words` in a variant's override maps a word key (`contents`, `page`, `of`, `draft`…) to this language's text for it, holding only the words that differ from the built-in ones. It is never on the family record, where a `words` key is unknown (SMP-04), and never inherited by another language. A word key this Formwork does not know is kept, with no effect. A word the document's language has no built-in text for and the profile does not set shows in English + warning (SMP-19).
- **Theme typography (4.2).** `typography` in a variant's override has the shape of the variant's `typography` (§7.1). Absent, the theme outputs use the variant's rules (linked); present, even `{}`, they use it alone (unlinked). It is never inherited. `--typography off` (MCP `typography: false`) turns both off for one conversion.
- **4.2 and 4.1.** The 4.2 keys add no format: a profile that uses none of them is written byte for byte as by 4.1. Formwork 4.1 keeps them as unknown keys of the `theme` records through load, save, import and export, with no effect + SMP-04 each, so its theme follows the Word typography as if linked and shows its own words; an override that holds only them stays one.
- **The theme PDF default** of a language is `pdf: default` in its `theme` override. It is never `options.pdf_engine: theme`, which Formwork 4.0 refuses. A new mapping (`profile save`, MCP `save_profile`) that sets `pdf_engine: theme` or `typst` is an error naming the key and the right one. A stored profile that has it, as 3.x and 4.0 saved `typst` from a mapping, loads with the option unset + warning (PRF-09); its next save drops it.
- **ONLYOFFICE is never a profile option** (4.10, user decision 2026-12-11): Formwork 4.9 cannot read `options.pdf_engine: onlyoffice`, so the engine is chosen for the conversion only (`--pdf-engine onlyoffice`, MCP `pdf_engine`, the app's Settings, §11). A new mapping that sets it is an error naming the key and those three ways; a profile file written by hand that has it loads with the option unset + warning (PRF-09), and its next save drops it. No profile file Formwork writes holds it, so 4.9 reads every profile 4.10 writes.
- **A language without a Word template** has no `template` and no `body`; its fields need no `target` (the theme shows their values on its cover and in its header and footer, by label). A variant with a template needs its `body`. A variant without a template, or with a theme override, in a profile without a theme is an error. Such a language makes a DOCX an error and its PDF comes from the theme (PRF-08).
- **What each setting does in the theme outputs.** `fields` (without their targets), `typography` (unless the override has its own, 4.2), `output_name` and the options `first_h1`, `date_format`, `math`, `mermaid` and `clean_file_names` apply as for Word. `layout`, `page_numbers`, `body`, `styles`, `version_table`, `code_theme`, `styles_from_samples`, `page_break_after_toc`, `strip_heading_numbers` and `thematic_break` are Word settings, ignored by the theme.
- **Checks.** An unknown `base`, an accent that is not `#RRGGBB`, a TOC depth out of 1–6, a file outside `theme/`, or an unknown value (`page: a5`) is an error naming the key. An unknown key of a `theme` record is kept, with no effect + warning (SMP-04).
- **Parts.** What a family or a language produces is its parts: `word`, `theme` or `word+theme` (`parts` in the JSON of `profile list`, MCP `list_profiles` and `get_profile`, and bundle dry runs).
- **Theme files (4.1 S6).** The package entries under `theme/` are the theme's own: the `logo` (an SVG, PNG or JPEG picture), and the custom Typst and CSS (`custom`, theme API 1: GUIDE "Themes"). The custom Typst may read only these named files. They travel in the package and its bundles, are read with the same safe-path rule and the same 64 MB bound in all as unknown entries, and at most 256 of them (PRF-07), so Formwork 4.0 keeps them whole, and are written after the previews. A file the theme names that the package lacks gives a warning each time the package is read, and that setting has no effect (SMP-16). Their existence and size are checked when they are set (`profile theme set --look`, MCP `save_profile`, the app): a logo that is not a picture, a custom Typst file that is not UTF-8, or files that would take the package past its bounds are refused with an error. A package made elsewhere is checked at conversion instead: a bad logo is left out + warning, a custom Typst file that is not UTF-8 is an error of the theme PDF, never of the web page. Custom Typst and CSS can change or hide what a document shows: the import dry run and the import result say which profiles carry them (`custom_theme`).
- **Hash.** The theme counts in the profile hash, its 4.2 texts, words and typography included (a profile that uses none of them hashes as in 4.1), and so do the `theme/` files since 4.1 (after the templates: each path, then its size and bytes), so that a new logo or custom file makes the previews stale. A package without `theme/` files keeps the hash it had in 4.0, as every profile saved before 4.1 has none. Formwork 4.0 hashes a 4.1 package without its `theme/` files: the hash recorded in a DOCX is never compared, so a 4.1 DOCX reads in 4.0 as any other, and previews rendered by one version show as stale ("Update the preview") in the other.

**Forward compatibility (V4 F0, PRF-06).** Formwork keeps what a later Formwork adds to a profile, as 4.0 keeps the theme part of 4.1 (`theme:` on the family and on a variant, files under `theme/`).
- **Unknown keys.** A key of the family or of a variant that this version does not know is kept with its value through load, edit, save, import, export and template replace. It is written back in its record, after the known keys of a variant and before `variants:` for the family; the writer chooses quotes and flow or block style, and a number such as `1.10` comes back as `1.1`. Its value must be plain YAML: mappings with plain scalar keys (a number or boolean key comes back as a string), sequences and scalars, without tags. An edit that leaves such a key out (the app, a variant mapping) keeps it; a whole family mapping that gives one replaces that key. The kept keys count in the profile hash.
- **Strict and open records.** Only the family, the variants and, since 4.1, the `theme` records (SMP-04) keep unknown keys. Inside the other records this version reads (`body`, each field, `version_table`, `styles`, `options`, `typography`, `layout`, `page_numbers`), an unknown key is ignored and dropped on save, as before; a known key keeps its checks, and a field `default` mapping still allows only `date`. An unknown value of a known key (`pdf_engine: theme`, a new style role) makes the whole profile unreadable.
- **The rule for later versions.** So, in a format 2 file, a later Formwork adds new settings only under new top-level or variant keys, such as `theme:`; never as new keys or values inside the existing records, nor as new values of their enums. A theme-PDF default, for example, goes under the variant `theme:` record rather than in `options.pdf_engine`. Anything else needs a new format. The exceptions are new keys of `layout:` (4.5, 4.7, and in 4.12 `tables.align_numbers` and `lists.keep_with_intro`), the key `toc_update_on_open` inside `options` (4.12) and the field keys `multiple` and `join` (4.12, "Options and several values" above), and the use of a field's `options` list for fields other than `choice:` (4.12): an older Formwork converts without them and drops them when it saves, which only loses those rules, or makes the field one value again with no list.
- **Originals (4.1, D2).** A variant with a Word template may keep the file as the user gave it, `originals/<lang>.docx` (`.dotx` after its template), named by the optional variant key `original:`, next to the template in `templates/`, which is the marked copy Formwork works with (§10). The key and the file are new optional entries, so a 4.1 profile has no new required key and 4.0 converts it as before. Formwork 4.0.4 (read in `family.rs` of that tag) keeps an unknown variant key and every package entry it does not know through load, edit, save, import and export, within the same 64 MB as the theme files (PRF-07): the file goes in a folder that 4.0 does not manage, which is why it is not under `templates/`, where 4.0 drops entries no variant uses. What 4.0.x cannot do: replace the original when it replaces a template (the original then stays the old file), remove it with its variant (a left-over entry that 4.1 does not write), and keep it past 64 MB with the theme files (the entry is left out + warning there). The first copy of a variant by 4.0 also copies the key; 4.1 sees it names another language and takes it off (PRF-11). A save of 4.1 warns when the theme files and kept entries pass 80 % of 64 MB (PRF-10). A variant keeps an original while it names a file of its language that the package holds; the originals no variant names are not written. The original does not count in the profile hash.
- **Import checks.** A package file inside a bundle larger than 100 MB is left out + warning (PRF-07), by the import and by its dry run, which warns for every package it leaves out. An enabled field without a target in a variant with a Word template is disabled at import + warning (PRF-12), as a save would refuse it.
- **Unknown files.** A package entry outside `profile.yaml`, the templates the variants use and the `templates/`, `previews/` and, since 4.1, `theme/` folders (and the originals above) is kept as it is and written back after the theme files. It does not count in the profile hash. An entry with an unsafe path (absolute, with a colon, `..`, `.`, an empty part or a backslash) is left out + warning (PRF-07), and so is one that would take the kept entries past 64 MB in all; its size is checked before it is read.
- **Size limits.** Every package entry that Formwork reads (`profile.yaml`, a template, a preview image) is at most 100 MB, checked before and while reading: a larger template is an error, a larger preview image leaves the previews out (PRF-05).
- **Format 3** (4.1) is reserved for one case: a `profile.yaml` with a language without a Word template, which Formwork 3.x and 4.0 cannot use. A profile stays format 2 while every language has a Word template, theme or not: 3.x and 4.0 read it and convert with its Word part, and 4.0 keeps its theme. Formwork writes the format of the file it saves, so removing the last language without a template brings it back to 2. Formwork 4.0 refuses format 3 with "needs Formwork 4.1 or later", 3.x with "reads up to 2". Another reason for a new format takes format 4. Loading a later format than 3 fails with "this profile needs a later Formwork"; `profile list` skips it + warning, and a bundle import skips that package + warning and imports the others.
- A profile without unknown keys or files is written byte for byte as before, with the same hash and previews.

**Variants (V3).** A variant can be added: a copy of another variant (the default one unless named), with its fields, body start, version table, styles, options, typography, layout, page numbers, theme override and template, under `templates/<lang>.docx`; it can get its own template at once, and the fields of a copied Word variant then follow it as when a template is replaced (§10): found, matched at the same position (TPL-22) or lost (TPL-20). A copy of a language without a Word template has none either; with a template file, it takes the body location `inspect` finds, and its fields are not matched. In a profile with a theme, a language can be added without a Word template (4.1): it copies the fields, options, typography and theme override, and none of the Word settings. A variant can be removed, but not the last one; when the default variant goes, the first remaining one becomes the default + warning (PRF-04). The default language can be changed to any variant. An existing language with a Word template can also take the Word template of another language (4.7, §10 "Copying a template from another language", TPL-36): the template only, its fields matched as by a replace, its other settings kept. The fixed texts of a variant's template (cover, TOC title, version table header, headers, footers) can then be listed and edited line by line (4.7, §10 "Template texts").

**Option aliases** (`option_aliases`, 4.0.4): for the fields of a variant that have `options` (`choice:` checkbox groups and `cc:` drop-down lists, and since 4.12 any field with a list), by field key, the option labels of other languages, each mapped to the option at the same position (`Limitée: Restricted`). A value that names an alias checks the box or picks the item of its option, unless it is one of the variant's own options, which wins. Formwork writes them when a checkbox group or drop-down list is matched at the same position in a new template (TPL-22), or associated by hand, even when it changes kind (a checkbox group in the old template, a drop-down list in the new one, or the reverse): in that variant, the old options to the new ones. Converting, a variant with a Word template also takes as aliases the options and aliases of every other variant with a Word template that has the field with as many options, whatever its kind (a checkbox group in one language and a drop-down list in another give each other aliases), each naming the option at the same position, so one Markdown file converts in every language of the family (`access: Limitée` checks Restricted, or picks it in a drop-down list, in the English variant, and a German label too; a value that is no option and no alias still warns, TPL-25 for a list). Reading a Word file back, the front matter gets the option the document shows, in the language of the variant read, never an alias. A language without a Word template has none and gives none: its theme outputs show the value as written. A variant without them is written as before. It is a variant key: Formwork 4.0.x keeps it as a key it does not know and converts without it (PRF-06); 3.x ignores it and drops it when it saves.

**Modification date (V3).** `modified` records when the family was last saved, in UTC. Every save sets it; an import keeps the one of the file, and rendering previews leaves it, since the profile itself does not change. It is not content: the profile hash leaves it out. Files saved before 3.0.0 have none and load fine.

**Field labels** (`label`, V3): the name shown in the conversion form. Without one, the app shows its usual name for a reserved key, else the key.

Target syntax:

| Target | Meaning |
|---|---|
| `cc:<tag>` | Word content control with this tag or title. A control tagged `formwork:<key>` marks the field `<key>` (4.1, §10) |
| `prop:<name>` | Document property (also shows in SharePoint columns): a standard one, case aside, or a custom one. Standard (4.10): the core `Title`, `Subject`, `Author` (`Creator`), `Keywords`, `Description` (`Comments`), `Category`, `Status`; the extended `Company`, `Manager`; the cover page `Abstract`, `PublishDate`, `CompanyAddress`, `CompanyPhone`, `CompanyFax`, `CompanyEmail` (Word's custom XML part, created when missing). Any other name is a custom property |
| `text:<placeholder>` | Literal text, searched in body, headers and footers. `#n` picks the n-th occurrence. Only the placeholder is replaced (`Version : x.yz` keeps its label) |
| `choice:<label>` | Group of checkboxes next to a label. The option matching the value is checked, the others unchecked; with several values (`multiple`, 4.12), the option of each value. A group marked `formwork:<key>` is found by its mark first, then by the label (4.1, §10) |

Field keys: `source` reads another front matter key (default: the field key). `format` sets the date format, guessed from the placeholder (`JJ/MM/AAAA` → `dd/MM/yyyy`); a placeholder that does not look like a date, such as `[Nom du vérificateur]`, gets none. An empty `format` (`format: ""`, 4.0.4) makes the field free text: its value is shown as written, without date formatting (§6.2). A version is always shown exactly as written. Its `format` (`x.y`, `x.yz` or `x.y.z`, V3) only shapes the first version, when the document has none yet (`1.0`, `1.00`, `1.0.0`).

**Date formats** (LDML letters, V3 D9): `d` (day, `5`), `dd` (`05`), `M` (month, `3`, 4.1), `MM` (`03`), `MMM` (abbreviated month: `Nov` in English, `nov.` in French), `MMMM` (`novembre`), `yy` (`26`), `yyyy` (`2026`), `EEE` (abbreviated weekday, `jeu.`, 4.1) and `EEEE` (weekday, `jeudi`); other characters are copied. Word's weekday letters `ddd` and `dddd` read as `EEE` and `EEEE` (4.1, TPL-26). Month and day names exist in English, French, German, Spanish, Italian, Dutch and Portuguese. They follow the document `lang`, else the language of the profile variant; a language without names gives English, with a warning only when the document asked for it (FMT-07). The app shows custom formats with French letters (JJ, MM, AAAA…) and stores them in LDML.

**Options and several values** (4.12, TPL-41). `options` lists the values a field offers, in template order: the boxes of a `choice:` group, the items of a drop-down list (TPL-25), or, since 4.12, a list for any other place, which the conversion form offers to pick from. A value outside them keeps the rule of its place: a `choice:` group leaves its boxes (TPL-06), a drop-down list writes it (TPL-25), and any other place writes it + warning (TPL-41). Option aliases (`option_aliases`) count as options.
- `multiple: true`: the field holds several values. The front matter gives them as a YAML list; an explicit value (`--set`, given once per value, which a repeated key without `multiple` refuses, §12; MCP `values`, the app's form) and a fixed default give one value per line. A scalar is one value. A date field formats each value.
- `join` (`line` or `comma`; `line` when unset): how a text place or a content control shows the values, one per line, or on one line separated by `, `. A `choice:` group checks the box of each value and unchecks the others; a drop-down list holds one item and gets the first value + warning (TPL-41). A theme shows them on one line, separated by `, `. In a marked template (§10), the mark of a field with `options` or a date format is a drop-down list or a date picker only when the field holds one value; with `multiple` it is a plain text control, which takes several lines (`w:multiLine`) with `join: line`, and a save or a re-mark that turns `multiple` on or off changes the kind of the mark (TPL-29). `multiple` on a field whose source holds one value (`date`, `version`, `lang`, `profile`, `toc`) stays in the file as written, and the form, the fill, the marking (a date field keeps its picker) and the read-back ignore it; the editor shows it off-limits and lets the user turn it off. The editor offers "Several values" for such a field; only another tool's drop-down list (`drop_down` in its place) holds one value.
- A reserved key other than `author` is no list (§6.2). `title`, `subtitle` and `status` hold the values as lines of their text; `date`, `version`, `lang`, `profile` and `toc` hold one value, so several are refused and the form offers one.
- DOCX → MD gives the values back as `source` holds them: split on the line breaks or on `, ` as `join` says (a value such as `1,5` stays whole), each date in ISO form, and the checked options of a `choice:` group. A field without `multiple` reads back as one value, as before. Extra values typed in Word for a key that holds one value are not read back: WRD-11 warns and the key keeps its value. With `join: comma`, a value that holds `, ` ("Paris, France") stays whole as long as the front matter still holds it: a run of items that joins to a value the document held is that value again, so editing a neighbour keeps it. A value typed in Word with `, ` inside cannot be told from two values and comes back as two, without a warning: choose `line` (one per line) for such values.
- Both keys are written only when set, so a profile without them is written byte for byte as before. They are new keys inside a field record (Forward compatibility, below): Formwork 4.11 and older read the field as one value, joining a list with the author separator (FMT-06), and drop the two keys when they save the profile.

**Field defaults** (`default`, V3 D8): a fixed text (`default: Limitée`), or for a date field `{date: conversion}` (the day of the conversion) or `{date: file}` (the day the input file was last modified, in local time). A default is used only when the document has no value (§6.2). A number written without quotes is read as its text; quote `"1.10"` to keep its zeros.

**Property fields (4.10).** A new profile with a Word template gets one optional field per standard document property (above) that no field targets yet, so that `formwork new` and the conversion form list them, ready to fill: `title`, `subject` (reading `subtitle`), `author`, `keywords`, `description`, `category`, `status`, `company`, `manager`, `abstract`, `publish-date` (format `yyyy-MM-dd`), `company-address`, `company-phone`, `company-fax`, `company-email`, each a `prop:` target with the property's name. A field that targets the property already, enabled or not, keeps its key and gets no twin; a key taken by another field gives `key-2`, which reads the front matter key `key` (§10): a `title` text place gives `title-2: { source: title, target: "prop:Title" }`. Each `prop:` field of the new profile without a default then takes the value the template sets for its property (`Company: ACME` gives `default: ACME`), except `Title`, `Subject` and `Author`, which describe the template and which every conversion resets (TPL-12). Every path that creates a profile does it: `profile new`, MCP `save_profile` with a template, with or without a mapping, `inspect` and MCP `inspect_template` (the proposal), the app's new profile from a template or from the blank one. Existing profiles are not changed. To leave one out of a new profile, disable it. A theme-only language has no Word properties and gets none.

**Linked properties** (`linked_properties`, 4.10, TPL-40): the standard properties, by name, that Formwork binds to the content controls showing their value (§10, "Linked properties"), so that Word keeps the property and every place in sync, as Insert > Quick Parts > Document Property does: `linked_properties: [Title, Company]`. A property is linked through its `prop:` field: the controls are those of the enabled fields that read the same front matter key, such as `title` (`cc:formwork:title`) for `title-2: { source: title, target: "prop:Title" }`. Formwork writes the value into the property and the controls at each conversion. A custom property, a property no field targets or a value that shows in no content control cannot be linked: TPL-40 warns and the places are filled as before. A variant without links is written as before. It is a variant key: Formwork 4.9 and older keep it as a key they do not know and convert without the links (PRF-06); they also write the extended and cover page `prop:` names as custom properties.

**Empty fields.** An optional field without a value shows nothing: a `cc:` control loses its placeholder text and look, and a `text:` placeholder is removed while its label stays. `prop:` and `choice:` targets keep their template value. No warning. A required field without a value stops the conversion; with `--allow-missing`, it keeps its template text, with a warning (TPL-01, TPL-06).

**First heading** (`first_h1`, HDG-05). Unset means `title`, which takes a leading `# Heading` out of the body only when keeping it would be redundant: without a front matter title, the heading becomes the title; with the same text as the title, it is a duplicate. A different heading stays in the body, without a warning. `heading` keeps the heading in the body and uses it as the title when there is none. `keep` changes nothing.

**Body location** (`body.start`):

| Value | Generated body goes… |
|---|---|
| `marker` | At a content control tagged `formwork:body` (or the paragraph holding it, as a LibreOffice save leaves it, 4.1), or a paragraph `{{body}}` |
| `after-toc` | After the template TOC. Sample content from there to the end is removed |
| `first-heading` (V2) | At the first `Heading 1` paragraph (built-in name or profile mapping). Sample content from there to the end is removed |
| `replace-all` | Replaces the whole template body. Only styles, headers and footers are kept |

**Previews** (V3, D11). A variant may carry PNG images, about 800 px wide, of the first 4 pages of a sample document made from it, and a record: the sample's page count, the engine that exported it (`word` or `libreoffice`), when (local time), and the hash of the profile it was rendered from (absent in older records). The sample is Markdown converted with the variant, every enabled field filled: today for a date, the default or first option for a choice, the first version of the field's format for the version (with one history entry, so the version table shows), else the field label, else a readable form of its key in the variant's language (English, French and German words; English otherwise); fields that read the same key share the value of the first of them. Its body is short, with two heading levels, so the table of contents shows. It is exported to PDF like a conversion (§11), and `formwork-pdf` draws the pages with `hayro`, a PDF renderer in pure Rust, the same on every OS. The images travel with the export and import of the profile; the profile hash ignores them. Nothing renders on its own: `profile new` and `profile import` never start an engine. A failed render keeps the template and the earlier images, and returns the engine error; a retry is a new render. Replacing a variant's template removes its images, which show the old one. Previews that cannot be read (a broken record, a missing image, a file that is not a PNG) are left out with a warning, and the profile stays usable (PRF-05); at most 4 images per variant are read. For the app, the images are copied to `cache/previews/<id>/<lang>/<key>/<n>.png` in the Formwork folder, where the key comes from what the Word pages draw (the hash text and each template) and the images, by the size and CRC-32 that the package's zip directory declares for each entry (4.13), so that an edit that keeps both the size and the CRC-32 of every entry reuses the cached images: new images get new paths, a copy shown before shows again with only `profile.yaml`, the zip directories and the preview record read, and each copy removes what is stale in the profile's folder (other images of the variant, removed variants, theme previews of a removed language or theme part). The folders of every profile no longer installed go when the cache is pruned: at `profile remove`, MCP `remove_profile` and the app's start. **The built-in `default` ships with its previews** (`profiles/default/previews/en/`, built into Formwork with its template), so it shows its pages as soon as Formwork is installed, with no render on the user's machine. The maintainers render them with `scripts/default-previews.sh` (Word when present, else LibreOffice) whenever `profiles/default/` changes; a test fails while the hash in their record differs from the built-in profile's. Rendering the built-in `default` never installs it, since an installed copy would stop later releases from updating it: while no installed profile replaces it, the new images and record live in `cache/previews/default/<lang>/<hash>/`, under the hash of the built-in profile, and show instead of the shipped ones (also when the cached ones cannot be read, with PRF-05). An installed `default` shows its own previews, or none: its first save keeps the shipped ones, since its template is the same. A new profile started from the blank template takes none: it renders its own.

**Profile store.** A package is found by its file name, `<id>.formwork-profile`. `list` skips a package whose file name differs from the `id` in its `profile.yaml`, like a corrupt file, with a PRF-01 warning naming the file. So `list` and `load` always agree. Reading less (4.13): `list` checks a template stored as Formwork writes it from the zip directories alone, its own read in place, never inflating it (a compressed template is read whole), with the same errors and warnings as a load, except that damaged bytes inside a template or a preview image fail only the read of that whole entry. One language (`load_variant`: conversions, theme renders) reads `profile.yaml`, that language's template and previews and the theme files whole, never the originals, the other languages' previews or the files this version does not know, and the other templates only a piece at a time, for the profile hash; one language's Word previews (`load_previews`) read those previews whole and the templates a piece at a time, for the Word hash. The theme previews and web page in the cache are keyed in the same way, by what the hash covers, so a render made before shows with only `profile.yaml` and the zip directories read. A template whose bytes are damaged fails only the whole read of it: a conversion, a preview render or a read of previews then gives one error `PRF-13.template-damaged` that names the profile, the language and the template, in the CLI, the MCP server and the app. A save writes a temporary file in the same folder, then renames it over the package, so a reader never sees half a file (V3). Where the store lives: §12.

**Pending templates (4.1, TPL-23).** While a replaced template (§10) is not accepted, the store keeps what the variant was before, outside every package: `.pending/<id>/<lang>/` in the profile folder holds `previous.formwork-profile`, the package file as it was before the first replace not yet accepted, byte for byte (absent when the profile was the built-in one, not installed), and `replace.json`, the report of the last replace with the SHA-256 of the template it installed, whose presence makes the variant pending. A second replace keeps the first previous file. Accepting deletes the folder; going back installs the previous file as it was, or, when the profile changed otherwise since, puts back that variant only (its template, settings and previews); removing the profile or that language, importing a profile over it, or `profile new --force` deletes its pending templates. A variant whose template is no longer the one the replace installed (a bake, which so ends the pending state and keeps the baked template; an edit by an older Formwork; a profile folder copied over) is not pending: its pending state is deleted when it is next listed, checked, accepted or restored, so going back never puts an old variant over another one. Older Formwork versions read neither: a store lists only the `*.formwork-profile` files of its folder itself, and export, bundles and import handle packages alone, so a pending template never leaves the computer. When the app copies or moves the profiles to another folder (§12), it takes the packages only: a pending template stays in the old folder, and the new template stays installed. An id or a language is a plain file name on every system (no `/`, `\`, `:`, `<>"|?*` or control character, not `.` or `..`), so `.pending` paths never leave the folder.

Everything outside the body (cover page, info tables, signatures, version table, TOC) is kept.

**Other template content:** custom XML parts from other tools (SharePoint content types) are kept untouched, except for one case (V2): a `cc:` control bound to a node of such a part keeps its binding, and Formwork writes the value into that node too, so Word shows the same value in the control and in the document properties. Document properties that hold the template author's identity are reset from the front matter.

**Default profile.** Formwork ships a blank A4 template in `profiles/default/` (`template.docx` and `profile.yaml`), built into the binary as the profile `default`, in format 2 with one variant `en`; an installed profile with that id replaces it. A code generator (`crates/docx/tests/all/default_profile.rs`) writes both files. The cover holds content controls tagged `title`, `subtitle`, `author`, `date`, `version` and `status`; the title also shows in the header. A version table (`Version | Date | Author | Changes`) and a `Table of Contents` content control (`\o "1-3"`) follow, then the body marker `formwork:body`. Every style role is defined natively, with numbered headings. Users open the template in Word, apply their colors and fonts, and save it as a new profile.
