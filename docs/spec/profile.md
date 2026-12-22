# 6.1 Profile: file and body

A profile is a family of language variants. The family holds the id, name, organization, kind, output name pattern and default language. Each variant holds its own Word template and settings: fields, body start, version table, styles and options. A profile holds **Word templates** (one per language), a **theme** (one look for every language), or both. What it holds decides what it can produce (§12, "Outputs").

| Topic | Page |
|---|---|
| Which language applies, proofing language, adding and removing languages | [profile-languages.md](profile-languages.md) |
| Fields: targets, dates, options, defaults, linked properties | [profile-fields.md](profile-fields.md) |
| Layout rules and page numbers | [profile-layout.md](profile-layout.md) |
| Theme part | [profile-theme.md](profile-theme.md) |
| Unknown keys, older and newer versions, formats, originals, limits | [profile-compat.md](profile-compat.md) |
| Store, previews, pending templates | [profile-store.md](profile-store.md) |

## Package

A profile is shared as a single file:

```
corp.formwork-profile          (zip)
├── profile.yaml
├── templates/
│   ├── fr.docx                (.docx or .dotx, one per variant)
│   └── en.docx
├── originals/                 (optional: each template as the user gave it)
│   └── fr.docx                (named by the variant's `original:` key)
├── previews/                  (optional: images of a sample document per variant)
│   └── fr/
│       ├── previews.yaml      (pages, engine, date, profile hash)
│       ├── 1.png
│       └── 2.png
└── theme/                     (optional: the logo, custom.typ, custom.css and other theme files)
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
theme:                       # optional: the theme part, for every language (see the theme page)
  base: report
  accent: "#5E3A8C"

variants:                    # keyed by language code
  en:
    template: templates/en.docx
    body: { start: after-toc }
    fields:
      title: { label: Title, target: "text:TITLE", required: true }
      access: { target: "choice:Access level", options: [Public, Internal, Restricted, Confidential], default: Restricted }
    option_aliases:          # optional: the option labels of other languages, by field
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
      related:    { target: "text:Documents associés", multiple: true }   # several values, one per line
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
      first_h1: title        # title | heading | keep; title when unset (see HDG-05)
      strip_heading_numbers: true  # default: on when the template numbers its headings (HDG-04)
      date_format: "dd/MM/yyyy"
      code_theme: "InspiredGitHub"
      thematic_break: rule   # rule | hidden   (see BRK-01)
      pdf_engine: auto       # auto | word | libreoffice (never theme: see the theme part; never onlyoffice)
      styles_from_samples: true  # styles take the look of the template samples (TPL-16)
      page_break_after_toc: true  # body starts on a new page after the TOC (TPL-18)
      toc_update_on_open: false   # Word asks, then fills the TOC page numbers on open (FLD-01); off when unset
      clean_file_names: true # names from output_name lose accents, spaces and symbols (§12)
      math: true             # $…$, $$…$$ and ```math are formulas (§7); false keeps $ as text (MTH-01)

    typography:              # optional; unset rules follow the variant language (§7.1)
      em_dash: parentheses
      dates: "dd/MM/yyyy"

    layout:                  # optional; unset rules leave the template as it is
      tables:
        width: content       # content | page; unset follows the table style
        split_rows: false    # false: a table row never splits across pages
        cell_padding:        # lengths, 0 to 2 cm
          horizontal: 0.2cm  # left and right
          vertical: 0.05cm   # top and bottom
        borders: grid        # grid | horizontal; only for a table style without borders
        align_numbers: true  # columns of numbers right-aligned without ---:
      images:                # pictures alone in their paragraph, diagrams included
        max_width: 80        # percent of the text width, 10-100
        align: center        # left | center | right
        captions: true       # a numbered caption under each picture with a title
      body:                  # on the style Formwork Body, never on Normal
        first_line_indent: 1cm  # 0 to 5 cm; 0 removes the template's indent
        justify: true        # false aligns left
        line_spacing: 1.15   # 1 to 3 times single spacing
      lists:
        keep_with_intro: true  # a list stays with the paragraph before it, a short one whole
      headings:
        page_break_before: [1]  # levels 1-6 that start a new page; [] removes the template's breaks
        page_break_after: [1]   # levels 1-6 whose next block starts a new page
        keep_with_next: true
        numbering: false     # true numbers the headings, false removes the template's numbers
      widow_control: true
      toc_levels: 3          # 1-9

    page_numbers:            # optional; unset settings follow the template
      enabled: true          # false removes the template's number
      format: page_of_total  # number (3) | of_total (3 / 12) | page_of_total (Page 3 of 12)
      position: right        # left | center | right

    align_proofing: true     # optional: styles in another proofing language take the document's (TPL-14)

    linked_properties: [Title]  # optional: properties bound to the controls of their field (TPL-40)

    theme:                   # optional: what this language changes in the theme (see the theme page)
      footer: "{organization} · Diffusion interne"
```

`profile set` and MCP `set_profile` change the name, organization, kind and output name pattern of an installed profile, and write the rest back unchanged. A pattern with an unclosed or empty `{}` key is refused (PRF-02). `profile template styles` and MCP `template_styles` list the styles of a variant's template that `styles` can name (TPL-15).

`modified` records when the family was last saved, in UTC. Every save sets it; an import keeps the one of the file, and rendering previews leaves it. The profile hash leaves it out. Older files have none and load fine.

## Body location

`body.start`:

| Value | Generated body goes… |
|---|---|
| `marker` | At a content control tagged `formwork:body` (or the paragraph holding it, as a LibreOffice save leaves it), or a paragraph `{{body}}` |
| `after-toc` | After the template TOC. Sample content from there to the end is removed |
| `first-heading` | At the first `Heading 1` paragraph (built-in name or profile mapping). Sample content from there to the end is removed |
| `replace-all` | Replaces the whole template body. Only styles, headers and footers are kept |

Everything outside the body (cover page, info tables, signatures, version table, TOC) is kept.

**First heading** (`first_h1`, HDG-05). Unset means `title`, which takes a leading `# Heading` out of the body only when keeping it would be redundant: without a front matter title, the heading becomes the title; with the same text as the title, it is a duplicate. A different heading stays in the body, without a warning. `heading` keeps the heading in the body and uses it as the title when there is none. `keep` changes nothing.

**Typography** (`typography`): the rules of the variant, rule by rule (§7.1). A rule left unset takes the default of the variant language.

**Other template content.** Custom XML parts from other tools (SharePoint content types) are kept untouched, except that a `cc:` control bound to a node of such a part keeps its binding, and Formwork writes the value into that node too, so Word shows the same value in the control and in the document properties. Document properties that hold the template author's identity are reset from the front matter.

## Default profile

Formwork ships a blank A4 template in `profiles/default/` (`template.docx` and `profile.yaml`), built into the binary as the profile `default`, in format 2 with one variant `en`. An installed profile with that id replaces it. A code generator (`crates/docx/tests/all/default_profile.rs`) writes both files.

The cover holds content controls tagged `title`, `subtitle`, `author`, `date`, `version` and `status`; the title also shows in the header. A version table (`Version | Date | Author | Changes`) and a `Table of Contents` content control (`\o "1-3"`) follow, then the body marker `formwork:body`. Every style role is defined natively, with numbered headings. Users open the template in Word, apply their colors and fonts, and save it as a new profile.
