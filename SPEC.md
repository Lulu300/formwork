# Formwork — Specification

Status: 4.0.0 (V4 phases 15 to 17 complete, release after the 4.0 gate; 3.0.4 released 2026-11-27) · 2026-11-28 · License: MIT OR Apache-2.0
Related: [docs/PITFALLS.md](docs/PITFALLS.md) (Markdown ⇄ Word traps and the rule for each)

---

## 1. Purpose

AI agents write good Markdown. Companies need `.docx` files that follow their Word template.

Formwork:
- converts Markdown to DOCX using a company template, and to PDF;
- converts a DOCX edited in Word back to Markdown;
- fills cover page, version table and document fields from the Markdown front matter.

## 2. Users and entry points

| User | Entry point |
|---|---|
| Non-technical user | Desktop app |
| Technical user, scripts | CLI |
| AI agent | MCP server |

All three call the same core library and offer the same features, unless noted otherwise.

## 3. Principles

1. **Local and offline.** No network calls for the work itself, no telemetry. The only planned exception, after V3, is the app's update check, which the user can turn off.
2. **Markdown is the source of truth.** The DOCX is an output that can come back.
3. **The template wins.** DOCX → MD keeps what Markdown can express and drops the rest (custom colors, fonts, sizes, layout).
4. **The round trip preserves meaning, not bytes.** MD → DOCX → MD gives an equivalent document. Unchanged blocks keep their original source (V2).
5. **No silent loss.** Every drop, fallback or guess produces a warning.
6. **Cross-platform.** macOS, Windows, Linux from one codebase. OS-specific code only where needed (PDF via Word).
7. **Light.** Fast startup, low memory, low battery use.

## 4. Releases

| | Content |
|---|---|
| **V1** | CommonMark + GFM ⇄ DOCX · GitHub alerts (callouts) · multiple profiles, created from a company template (`inspect`, `profile new`), shared as `.formwork-profile` files (import, export) · template injection (cover page, fields, version table) · version history (`version bump`) · TOC · syntax highlighting · embedded metadata · images · footnotes · `check` lint · CLI + MCP server (8 tools) · app with the Convert screen and profile import · macOS installer (released 2026-11-04) |
| **V2** | App screens for profiles (list, new, mapping, export, remove) and settings · engine messages in French in the app · PDF (Word, LibreOffice) · review file (comments, tracked changes) · source reuse · field values edited in Word read back · body start at the first heading · merged table cells both ways · content controls keep their data binding · heading chain through profile style mappings · OOXML schema check in CI · installers for Windows and Linux |
| **V3** | New app design (home page with recent files and pinned folders, profile picker, profile editor, settings, three themes) · profile format 2: language variants, organization and document kind, field labels and default values, template previews · typography rules per language · file name cleaning, existing-file policy, partial results · several profiles per import or export file · configurable profile folder · the CLI and MCP for each (MCP: 17 tools) · previews shipped with the built-in profile. Details: `docs/work/V3.md` |
| **V4** | **4.0:** layout rules per variant (table width, split rows, heading page breaks, keep with next, widow control, TOC levels, page break after the TOC) with a detection report, CLI `--layout off`, MCP `layout`, and the app's Layout tab · math (LaTeX ⇄ native Word equations, `math: false`) · Mermaid diagrams as pictures in the template's font, drawn by the CLI for the CLI, MCP and app, back by picture hash (`mermaid: false`) · profiles keep what later versions add (PRF-06, PRF-07) · third-party notices in the installers · the macOS CLI inside the app. **4.1:** themes (PDF through Typst, HTML pages), "bake into the template". Details: `docs/work/V4.md`. App updates from the GitHub mirror come after V4 |

The app's visual design comes in V3. It covers the empty window shown for a few seconds at launch.

**Installers.** Each one installs the app and the CLI. None is signed, so each OS warns at first opening; the README says how to proceed.

| OS | Installer | Since |
|---|---|---|
| macOS 11+ (Apple Silicon, Intel) | `Formwork-<version>-macos-universal.pkg`: `/Applications/Formwork.app`, with the CLI inside it since V4, and `/usr/local/bin/formwork`, a link to that CLI since V4 | V1 |
| Windows 10+ (x64) | `Formwork-<version>-windows-x64-setup.exe`, per-user install; puts `formwork` on the user `PATH` | V2 |
| Linux (x64) | `formwork_<version>_amd64.deb`: the app and `/usr/bin/formwork`. Also `formwork-<version>-linux-x64.tar.gz`, the CLI alone | V2 |

CI builds and checks each installer on its OS: the Mac, Linux and Windows Forgejo runners.

## 5. Architecture

```
             ┌──────────────────────────────┐
             │  core (Rust library)         │
             │  parse · write · read · emit │
             │  profiles · metadata         │
             └───────┬──────────┬───────────┘
                     │          │          │
               Desktop app     CLI      MCP server
              (Tauri+Svelte) (formwork) (formwork mcp)
```

| Layer | Choice | Why |
|---|---|---|
| Core | Rust | Native speed, single binary per OS |
| Markdown parser | `comrak` | CommonMark + GFM, front matter, footnotes, alerts, math |
| DOCX read/write | Own layer on `zip` + `quick-xml` | Full control over template injection and reading |
| YAML | A YAML 1.2 parser (e.g. `saphyr`) | Avoid YAML 1.1 coercions; `serde_yaml` is unmaintained |
| Syntax highlighting | `syntect` | Bundled grammars, emits colors per token |
| LaTeX ⇄ OMML (V4) | `formwork-math`, vendored from `easydoc-math` 0.1.2 (Apache-2.0) and fixed | Word equations from Markdown math; refuses what it cannot convert without loss |
| Mermaid → SVG (V4) | `formwork-mermaid`, on `merman` 0.11.0 (pinned) | All Mermaid 12.3.0 families offline, with no browser; safe SVG that Word and LibreOffice draw alike |
| SVG → PNG | `resvg` | Fallback images for SVG |
| MCP | `rmcp` (official Rust SDK), stdio transport | |
| Desktop app | Tauri 2 + Svelte | Small install, low RAM, modern UI |
| PDF fallback (V4) | Typst | Embeddable, offline, fast |

**Layering.** `core` knows no output format. `docx` depends on `core`, and on `math` through one module, `crates/docx/src/math.rs`, so that the converter can be replaced behind it. Diagrams reach `docx` through the `DiagramRenderer` trait of `core` (`crates/docx/src/diagram.rs` is the seam); only the CLI links `formwork-mermaid` (V4-D9). `ops` depends on `core` and `docx` and is the only API the CLI, the MCP server and the app call. The workspace uses one date crate, `chrono`, which reads the local date reliably on macOS, Linux and Windows.

Pandoc is used only in tests, as a reference. It is not shipped.

**Repository layout**

```
crates/core/         format-neutral: profiles, metadata, front matter, images, slugs
crates/docx/         Markdown ⇄ DOCX; public API: the functions of `lib.rs` and `model`
crates/math/         LaTeX ⇄ OMML; vendored, Apache-2.0, changes in its CHANGES.md
crates/mermaid/      Mermaid → safe SVG, on merman; linked by the CLI only
crates/ops/          file operations shared by the CLI, the MCP server and the app
crates/pdf/          PDF engines
crates/typst-writer/ document model → Typst markup for the theme PDF; no Typst dependency
crates/typst-engine/ Typst compiler for the theme PDF; linked by the CLI only
assets/fonts/        fonts of the theme outputs (SIL OFL), with their sources
crates/cli/          `formwork` binary (CLI + `mcp` subcommand); calls `ops` only
app/                 Tauri + Svelte desktop app
profiles/default/    blank template + default profile
tests/fixtures/      Markdown, DOCX and round-trip corpus
docs/PITFALLS.md     conversion traps and rules
samples/             private real-world files (git-ignored)
```

## 6. Core concepts

### 6.1 Profile

A profile is a family of language variants (V3). The family holds the id, name, organization, kind, output name pattern and default language. Each variant holds its own Word template and settings: fields, body start, version table, styles and options. Since 4.1 (V4-D12, model B) a profile holds **Word templates** ("Modèles Word", one per language), a **theme** ("Thème", one look for every language), or both: what it holds decides what it can produce (§12, "Outputs"). Shared as a single file:

```
corp.formwork-profile          (zip)
├── profile.yaml
├── templates/
│   ├── fr.docx                (.docx or .dotx, one per variant)
│   └── en.docx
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
      pdf_engine: auto       # auto | word | libreoffice (never theme: see the theme part)
      styles_from_samples: true  # styles take the look of the template samples (TPL-16)
      page_break_after_toc: true  # body starts on a new page after the TOC (TPL-18)
      clean_file_names: true # names from output_name lose accents, spaces and symbols (§12)
      math: true             # $…$, $$…$$ and ```math are formulas (§7); false keeps $ as text (MTH-01)

    typography:              # optional; unset rules follow the variant language (§7.1)
      em_dash: parentheses
      dates: "dd/MM/yyyy"

    layout:                  # optional (V4); unset rules leave the template as it is
      tables:
        width: content       # content | page; content when unset
        split_rows: false    # false: a table row never splits across pages
      headings:
        page_break_before: [1]  # levels 1-6 that start a new page; [] removes the template's breaks
        keep_with_next: true
      widow_control: true
      toc_levels: 3          # 1-9

    page_numbers:            # 4.1, optional; unset settings follow the template
      enabled: true          # false removes the template's number
      format: page_of_total  # number (3) | of_total (3 / 12) | page_of_total (Page 3 of 12)
      position: right        # left | center | right

    theme:                   # 4.1, optional: what this language changes in the theme (below)
      footer: "{organization} · Diffusion interne"
```

**Format 1** (Formwork 2.0.0) is still read: a `profile.yaml` without `format_version` is one variant's keys at the top level (`id`, `name`, `template`, `output_name`, then `body`, `fields`… as in a variant). It loads as a family with that one variant. Its language is the template's default proofing language, reduced to its primary subtag (`fr-FR` → `fr`): the `w:lang` of its `Normal` style (the paragraph style with `w:default="1"`) in `styles.xml`, else the one of the default run properties (`w:docDefaults`), else `und`. Word users set the proofing language on `Normal` and often leave English in the defaults. The same rule gives the language of `profile new` without `--lang` and the proofing language that `info` reports for a plain Word file. Loading never rewrites a stored file; saving, importing or editing writes format 2. Formwork 2.0.0 cannot read format 2.

**Variant choice**, by primary language subtag (`fr-FR` finds `fr`): the explicit language (`--lang`, MCP `lang`), else the front matter `lang` of a Markdown file, else `default_lang`. For a DOCX, the variant language recorded in its metadata (`ProfileRef.lang`) comes before its embedded front matter `lang`: it is the variant the file was built with, and the front matter `lang` only serves files written by 2.0.0, which record none. A language the family lacks gives the `default_lang` variant + warning naming both languages (PRF-03). The document's language counts only for a family with several variants: a family of one variant has no choice to make, so a document `lang` gives it no PRF-03; an explicit language it lacks does. The engine converts with one variant merged with the family data.

**Proofing language.** The output proofs in the document `lang`, else in the language asked for the conversion (`--lang`, MCP `lang`) as given, region included, else in the variant language when the template proofs in another one (a variant copied from another language's template). It replaces the template's proofing language (as found above: `Normal`, else the defaults) in the document defaults and in every style that holds it, except the code styles; a style in another language keeps it. A bare subtag is written with the template's tag for that language, else its usual region (`de` → `de-DE`), since Word proofs no text in a bare one; a bare subtag with no known region leaves the template's language + warning (TPL-14).

**Typography** (`typography`, V3): the typography rules of the variant, rule by rule (§7.1). A variant without the record, or a rule it leaves unset, takes the default of the variant language.

**Layout** (`layout`, V4-D3): the layout rules of the variant, applied to the output at conversion; the profile's template never changes.
- **Unset means "as the template".** The boolean rules and the heading levels have three states: as the template, on, off. Off exists so that a profile can remove what the template does (a page break before every `Heading 2`). The one exception is the table width: unset means `content`, the default for every profile, existing ones included.
- `tables.width`: `content`, the columns fit their content; `page`, the table spans the text width with equal columns, as in Formwork 3.0.
- `tables.split_rows: false`: a row of a body table never splits across pages; `true` lets rows split. Unset, rows may split unless the profile's table style says otherwise.
- **Table rules and the template.** Formwork writes the body tables itself and never copies the template's sample tables, so what those samples do (fit their content, keep rows whole) never reaches the output. Detection reports them as a hint, but a table rule that matches them is never a no-op.
- `headings.page_break_before`: the heading levels (1 to 6, each once) whose headings start a new page; the levels left out never do, so `[]` removes the breaks of the template's heading styles.
- `headings.keep_with_next`: a heading stays on the same page as the paragraph after it.
- `widow_control`: widow and orphan control for the whole document.
- `toc_levels`: how many heading levels the TOC lists, 1 to 9. Unset, a template TOC keeps its own depth (TPL-10), and a TOC Formwork writes lists 3 levels.
- A level or a TOC depth out of range, a level listed twice, or an unknown value (`width: wide`) is an error naming the key. Unknown keys are ignored, as in the rest of the profile.
- **Compatibility.** The profile format stays 2: Formwork 3.0.x reads and converts such a profile without the rules, but drops the record when it imports or saves the profile. A variant without `layout:` is written exactly as before. The record counts in the profile hash, so previews rendered before a layout change count as stale.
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
  page: a4                   # a4 | letter
  html: { color_scheme: auto, fonts: embed }   # auto | light | dark; embed | system
  custom: { typst: theme/custom.typ, css: theme/custom.css }   # advanced, theme API 1
variants:
  en:
    template: templates/en.docx
    body: { start: marker }
    theme:                   # this language's override: header, footer and pdf only
      footer: "{organization} · Internal"
      pdf: default           # this language's PDF comes from the theme by default
  es:                        # no Word template: the theme alone serves it (format 3)
    fields: { title: { label: Título, required: true } }
```

- **One look per profile.** Only the header and the footer differ per language, in the variant `theme` override, which needs a family theme. Built-in themes are not profiles (V4-D11); `default` has no theme.
- **The theme PDF default** of a language is `pdf: default` in its `theme` override. It is never `options.pdf_engine: theme`, which Formwork 4.0 refuses. A new mapping (`profile save`, MCP `save_profile`) that sets `pdf_engine: theme` or `typst` is an error naming the key and the right one. A stored profile that has it, as 3.x and 4.0 saved `typst` from a mapping, loads with the option unset + warning (PRF-09); its next save drops it.
- **A language without a Word template** has no `template` and no `body`; its fields need no `target` (the theme shows their values on its cover and in its header and footer, by label). A variant with a template needs its `body`. A variant without a template, or with a theme override, in a profile without a theme is an error. Such a language makes a DOCX an error and its PDF comes from the theme (PRF-08).
- **What each setting does in the theme outputs.** `fields` (without their targets), `typography`, `output_name` and the options `first_h1`, `date_format`, `math`, `mermaid` and `clean_file_names` apply as for Word. `layout`, `page_numbers`, `body`, `styles`, `version_table`, `code_theme`, `styles_from_samples`, `page_break_after_toc`, `strip_heading_numbers` and `thematic_break` are Word settings, ignored by the theme.
- **Checks.** An unknown `base`, an accent that is not `#RRGGBB`, a TOC depth out of 1–6, a file outside `theme/`, or an unknown value (`page: a5`) is an error naming the key. An unknown key of a `theme` record is kept, with no effect + warning (SMP-04).
- **Parts.** What a family or a language produces is its parts: `word`, `theme` or `word+theme` (`parts` in the JSON of `profile list`, MCP `list_profiles` and `get_profile`, and bundle dry runs).
- **Theme files (4.1 S6).** The package entries under `theme/` are the theme's own: the `logo` (an SVG, PNG or JPEG picture), and the custom Typst and CSS (`custom`, theme API 1: GUIDE "Themes"). The custom Typst may read only these named files. They travel in the package and its bundles, are read with the same safe-path rule and the same 64 MB bound in all as unknown entries, and at most 256 of them (PRF-07), so Formwork 4.0 keeps them whole, and are written after the previews. A file the theme names that the package lacks gives a warning each time the package is read, and that setting has no effect (SMP-16). Their existence and size are checked when they are set (`profile theme set --look`, MCP `save_profile`, the app): a logo that is not a picture, a custom Typst file that is not UTF-8, or files that would take the package past its bounds are refused with an error. A package made elsewhere is checked at conversion instead: a bad logo is left out + warning, a custom Typst file that is not UTF-8 is an error of the theme PDF, never of the web page. Custom Typst and CSS can change or hide what a document shows: the import dry run and the import result say which profiles carry them (`custom_theme`).
- **Hash.** The theme counts in the profile hash, and so do the `theme/` files since 4.1 (after the templates: each path, then its size and bytes), so that a new logo or custom file makes the previews stale. A package without `theme/` files keeps the hash it had in 4.0, as every profile saved before 4.1 has none. Formwork 4.0 hashes a 4.1 package without its `theme/` files: the hash recorded in a DOCX is never compared, so a 4.1 DOCX reads in 4.0 as any other, and previews rendered by one version show as stale ("Update the preview") in the other.

**Forward compatibility (V4 F0, PRF-06).** Formwork keeps what a later Formwork adds to a profile, as 4.0 keeps the theme part of 4.1 (`theme:` on the family and on a variant, files under `theme/`).
- **Unknown keys.** A key of the family or of a variant that this version does not know is kept with its value through load, edit, save, import, export and template replace. It is written back in its record, after the known keys of a variant and before `variants:` for the family; the writer chooses quotes and flow or block style, and a number such as `1.10` comes back as `1.1`. Its value must be plain YAML: mappings with plain scalar keys (a number or boolean key comes back as a string), sequences and scalars, without tags. An edit that leaves such a key out (the app, a variant mapping) keeps it; a whole family mapping that gives one replaces that key. The kept keys count in the profile hash.
- **Strict and open records.** Only the family, the variants and, since 4.1, the `theme` records (SMP-04) keep unknown keys. Inside the other records this version reads (`body`, each field, `version_table`, `styles`, `options`, `typography`, `layout`, `page_numbers`), an unknown key is ignored and dropped on save, as before; a known key keeps its checks, and a field `default` mapping still allows only `date`. An unknown value of a known key (`pdf_engine: theme`, a new style role) makes the whole profile unreadable.
- **The rule for later versions.** So, in a format 2 file, a later Formwork adds new settings only under new top-level or variant keys, such as `theme:`; never as new keys or values inside the existing records, nor as new values of their enums. A theme-PDF default, for example, goes under the variant `theme:` record rather than in `options.pdf_engine`. Anything else needs a new format.
- **Unknown files.** A package entry outside `profile.yaml`, the templates the variants use and the `templates/`, `previews/` and, since 4.1, `theme/` folders is kept as it is and written back after the theme files. It does not count in the profile hash. An entry with an unsafe path (absolute, with a colon, `..`, `.`, an empty part or a backslash) is left out + warning (PRF-07), and so is one that would take the kept entries past 64 MB in all; its size is checked before it is read.
- **Size limits.** Every package entry that Formwork reads (`profile.yaml`, a template, a preview image) is at most 100 MB, checked before and while reading: a larger template is an error, a larger preview image leaves the previews out (PRF-05).
- **Format 3** (4.1) is reserved for one case: a `profile.yaml` with a language without a Word template, which Formwork 3.x and 4.0 cannot use. A profile stays format 2 while every language has a Word template, theme or not: 3.x and 4.0 read it and convert with its Word part, and 4.0 keeps its theme. Formwork writes the format of the file it saves, so removing the last language without a template brings it back to 2. Formwork 4.0 refuses format 3 with "needs Formwork 4.1 or later", 3.x with "reads up to 2". Another reason for a new format takes format 4. Loading a later format than 3 fails with "this profile needs a later Formwork"; `profile list` skips it + warning, and a bundle import skips that package + warning and imports the others.
- A profile without unknown keys or files is written byte for byte as before, with the same hash and previews.

**Variants (V3).** A variant can be added: a copy of another variant (the default one unless named), with its fields, body start, version table, styles, options, typography, layout, page numbers, theme override and template, under `templates/<lang>.docx`; it can get its own template at once, and the fields of a copied Word variant then follow it as when a template is replaced (§10): found, matched at the same position (TPL-22) or lost (TPL-20). A copy of a language without a Word template has none either; with a template file, it takes the body location `inspect` finds, and its fields are not matched. In a profile with a theme, a language can be added without a Word template (4.1): it copies the fields, options, typography and theme override, and none of the Word settings. A variant can be removed, but not the last one; when the default variant goes, the first remaining one becomes the default + warning (PRF-04). The default language can be changed to any variant.

**Option aliases** (`option_aliases`, 4.0.4): for the `choice:` fields of a variant, by field key, the option labels of other languages, each mapped to the option at the same position (`Limitée: Restricted`). A value that names an alias checks the box of its option, unless it is one of the variant's own options, which wins. Formwork writes them when a checkbox group is matched at the same position in a new template (TPL-22) or associated by hand: in that variant, the old options to the new ones. Converting, a variant with a Word template also takes as aliases the options and aliases of every other variant with a Word template that has the field with as many options, each naming the option at the same position, so one Markdown file converts in every language of the family (`access: Limitée` checks Restricted in the English variant, and a German label too). A language without a Word template has none and gives none: its theme outputs show the value as written. A variant without them is written as before. It is a variant key: Formwork 4.0.x keeps it as a key it does not know and converts without it (PRF-06); 3.x ignores it and drops it when it saves.

**Modification date (V3).** `modified` records when the family was last saved, in UTC. Every save sets it; an import keeps the one of the file, and rendering previews leaves it, since the profile itself does not change. It is not content: the profile hash leaves it out. Files saved before 3.0.0 have none and load fine.

**Field labels** (`label`, V3): the name shown in the conversion form. Without one, the app shows its usual name for a reserved key, else the key.

Target syntax:

| Target | Meaning |
|---|---|
| `cc:<tag>` | Word content control with this tag or title. A control tagged `formwork:<key>` marks the field `<key>` (4.1, §10) |
| `prop:<name>` | Core or custom document property (also shows in SharePoint columns) |
| `text:<placeholder>` | Literal text, searched in body, headers and footers. `#n` picks the n-th occurrence. Only the placeholder is replaced (`Version : x.yz` keeps its label) |
| `choice:<label>` | Group of checkboxes next to a label. The option matching the value is checked, the others unchecked. A group marked `formwork:<key>` is found by its mark first, then by the label (4.1, §10) |

Field keys: `source` reads another front matter key (default: the field key). `format` sets the date format, guessed from the placeholder (`JJ/MM/AAAA` → `dd/MM/yyyy`); a placeholder that does not look like a date, such as `[Nom du vérificateur]`, gets none. An empty `format` (`format: ""`, 4.0.4) makes the field free text: its value is shown as written, without date formatting (§6.2). A version is always shown exactly as written. Its `format` (`x.y`, `x.yz` or `x.y.z`, V3) only shapes the first version, when the document has none yet (`1.0`, `1.00`, `1.0.0`).

**Date formats** (LDML letters, V3 D9): `d` (day, `5`), `dd` (`05`), `M` (month, `3`, 4.1), `MM` (`03`), `MMM` (abbreviated month: `Nov` in English, `nov.` in French), `MMMM` (`novembre`), `yy` (`26`), `yyyy` (`2026`), `EEE` (abbreviated weekday, `jeu.`, 4.1) and `EEEE` (weekday, `jeudi`); other characters are copied. Word's weekday letters `ddd` and `dddd` read as `EEE` and `EEEE` (4.1, TPL-26). Month and day names exist in English, French, German, Spanish, Italian, Dutch and Portuguese. They follow the document `lang`, else the language of the profile variant; a language without names gives English, with a warning only when the document asked for it (FMT-07). The app shows custom formats with French letters (JJ, MM, AAAA…) and stores them in LDML.

**Field defaults** (`default`, V3 D8): a fixed text (`default: Limitée`), or for a date field `{date: conversion}` (the day of the conversion) or `{date: file}` (the day the input file was last modified, in local time). A default is used only when the document has no value (§6.2). A number written without quotes is read as its text; quote `"1.10"` to keep its zeros.

**Empty fields.** An optional field without a value shows nothing: a `cc:` control loses its placeholder text and look, and a `text:` placeholder is removed while its label stays. `prop:` and `choice:` targets keep their template value. No warning. A required field without a value stops the conversion; with `--allow-missing`, it keeps its template text, with a warning (TPL-01, TPL-06).

**First heading** (`first_h1`, HDG-05). Unset means `title`, which takes a leading `# Heading` out of the body only when keeping it would be redundant: without a front matter title, the heading becomes the title; with the same text as the title, it is a duplicate. A different heading stays in the body, without a warning. `heading` keeps the heading in the body and uses it as the title when there is none. `keep` changes nothing.

**Body location** (`body.start`):

| Value | Generated body goes… |
|---|---|
| `marker` | At a content control tagged `formwork:body` (or the paragraph holding it, as a LibreOffice save leaves it, 4.1), or a paragraph `{{body}}` |
| `after-toc` | After the template TOC. Sample content from there to the end is removed |
| `first-heading` (V2) | At the first `Heading 1` paragraph (built-in name or profile mapping). Sample content from there to the end is removed |
| `replace-all` | Replaces the whole template body. Only styles, headers and footers are kept |

**Previews** (V3, D11). A variant may carry PNG images, about 800 px wide, of the first 4 pages of a sample document made from it, and a record: the sample's page count, the engine that exported it (`word` or `libreoffice`), when (local time), and the hash of the profile it was rendered from (absent in older records). The sample is Markdown converted with the variant, every enabled field filled: today for a date, the default or first option for a choice, the first version of the field's format for the version (with one history entry, so the version table shows), else the field label, else a readable form of its key in the variant's language (English, French and German words; English otherwise); fields that read the same key share the value of the first of them. Its body is short, with two heading levels, so the table of contents shows. It is exported to PDF like a conversion (§11), and `formwork-pdf` draws the pages with `hayro`, a PDF renderer in pure Rust, the same on every OS. The images travel with the export and import of the profile; the profile hash ignores them. Nothing renders on its own: `profile new` and `profile import` never start an engine. A failed render keeps the template and the earlier images, and returns the engine error; a retry is a new render. Replacing a variant's template removes its images, which show the old one. Previews that cannot be read (a broken record, a missing image, a file that is not a PNG) are left out with a warning, and the profile stays usable (PRF-05); at most 4 images per variant are read. For the app, the images are copied to `cache/previews/<id>/<lang>/<key>/<n>.png` in the Formwork folder, where the key comes from the profile hash and the images: new images get new paths, and each copy removes the stale ones (other images of the variant, removed variants, profiles no longer installed). **The built-in `default` ships with its previews** (`profiles/default/previews/en/`, built into Formwork with its template), so it shows its pages as soon as Formwork is installed, with no render on the user's machine. The maintainers render them with `scripts/default-previews.sh` (Word when present, else LibreOffice) whenever `profiles/default/` changes; a test fails while the hash in their record differs from the built-in profile's. Rendering the built-in `default` never installs it, since an installed copy would stop later releases from updating it: while no installed profile replaces it, the new images and record live in `cache/previews/default/<lang>/<hash>/`, under the hash of the built-in profile, and show instead of the shipped ones (also when the cached ones cannot be read, with PRF-05). An installed `default` shows its own previews, or none: its first save keeps the shipped ones, since its template is the same. A new profile started from the blank template takes none: it renders its own.

**Profile store.** A package is found by its file name, `<id>.formwork-profile`. `list` skips a package whose file name differs from the `id` in its `profile.yaml`, like a corrupt file, with a PRF-01 warning naming the file. So `list` and `load` always agree. A save writes a temporary file in the same folder, then renames it over the package, so a reader never sees half a file (V3). Where the store lives: §12.

**Pending templates (4.1, TPL-23).** While a replaced template (§10) is not accepted, the store keeps what the variant was before, outside every package: `.pending/<id>/<lang>/` in the profile folder holds `previous.formwork-profile`, the package file as it was before the first replace not yet accepted, byte for byte (absent when the profile was the built-in one, not installed), and `replace.json`, the report of the last replace with the SHA-256 of the template it installed, whose presence makes the variant pending. A second replace keeps the first previous file. Accepting deletes the folder; going back installs the previous file as it was, or, when the profile changed otherwise since, puts back that variant only (its template, settings and previews); removing the profile or that language, importing a profile over it, or `profile new --force` deletes its pending templates. A variant whose template is no longer the one the replace installed (a bake, which so ends the pending state and keeps the baked template; an edit by an older Formwork; a profile folder copied over) is not pending: its pending state is deleted when it is next listed, checked, accepted or restored, so going back never puts an old variant over another one. Older Formwork versions read neither: a store lists only the `*.formwork-profile` files of its folder itself, and export, bundles and import handle packages alone, so a pending template never leaves the computer. When the app copies or moves the profiles to another folder (§12), it takes the packages only: a pending template stays in the old folder, and the new template stays installed. An id or a language is a plain file name on every system (no `/`, `\`, `:`, `<>"|?*` or control character, not `.` or `..`), so `.pending` paths never leave the folder.

Everything outside the body (cover page, info tables, signatures, version table, TOC) is kept.

**Other template content:** custom XML parts from other tools (SharePoint content types) are kept untouched, except for one case (V2): a `cc:` control bound to a node of such a part keeps its binding, and Formwork writes the value into that node too, so Word shows the same value in the control and in the document properties. Document properties that hold the template author's identity are reset from the front matter.

**Default profile.** Formwork ships a blank A4 template in `profiles/default/` (`template.docx` and `profile.yaml`), built into the binary as the profile `default`, in format 2 with one variant `en`; an installed profile with that id replaces it. A code generator (`crates/docx/tests/default_profile.rs`) writes both files. The cover holds content controls tagged `title`, `subtitle`, `author`, `date`, `version` and `status`; the title also shows in the header. A version table (`Version | Date | Author | Changes`) and a `Table of Contents` content control (`\o "1-3"`) follow, then the body marker `formwork:body`. Every style role is defined natively, with numbered headings. Users open the template in Word, apply their colors and fonts, and save it as a new profile.

### 6.2 Front matter

```yaml
---
title: Spécifications fonctionnelles
subtitle: Module facturation
author: Jean Dupont            # string or list
date: 2026-10-20
version: "1.2"                 # always a string
status: Validé
lang: fr-FR                    # Word proofing language
profile: acme-report
toc: true
history:
  - { version: "1.0", date: 2026-09-01, author: Jean Dupont, changes: Création }
  - { version: "1.2", date: 2026-10-20, author: Marie Martin, changes: Ajout sécurité }
client: ACME                   # any custom key can be mapped by a profile
formwork:                       # per-document tool options (override profile options)
  first_h1: keep
---
```

Reserved keys: `title subtitle author date version status lang profile toc history formwork`. All other keys are custom and can be mapped. Unknown keys survive the round trip.

Besides the options, `formwork:` holds two document choices (4.1): `theme`, a built-in theme to convert with instead of a profile (§12), and `pdf`, the part that makes the PDF (`theme` or `word`, §11). Formwork 4.0 drops both with FMT-05 and reads the rest. `pdf_engine: theme` (or `typst`) is ignored + warning (FMT-12). Formwork never rewrites the front matter for them.

**Value resolution order:** explicit value (app form, `--set`, MCP argument) → front matter → profile default → empty. The document's value always wins over a default, whatever its kind: fixed text, conversion day or file day (V3 D8).

**Missing required field:** the app asks for it. CLI and MCP return an error listing the missing keys, unless `--allow-missing` is set.

**Values entered in the app** are written back to the Markdown front matter (toggle, on by default). The form shows for a title field the title the conversion will use: the front matter `title`, else the leading `# Heading` by `first_h1` (HDG-05), one function for both. The form shows for a version field the version the cover shows (FMT-10), and for a choice written in another language the option it checks (TPL-22). The app sends only the values changed in the form: a title, version or choice left as shown is no explicit value, so the title stays in the heading and nothing is written back. A title typed in the form wins. An explicit value given another way (`--set`, MCP `values`) is applied and written back as given, even when it equals what the document shows.

**Dates (4.0.4, FMT-07).** A date field, `date` and the `date` of each `history` entry may be written ISO (`2026-12-03`), in the field's own display format (`03/12/2026` for `dd/MM/yyyy`, `3 décembre 2026` for `d MMMM yyyy`; `MM/yyyy` reads as the first of the month), or in a form usual in the document `lang`, else the variant language: in French `03/12/2026`, `3/12/2026`, `03.12.2026`, `3 décembre 2026` and `1er décembre 2026`; in English `3 December 2026`, `December 3, 2026`, `December 3 2026` and `3 Dec 2026`; in German `03.12.2026` and `3. Dezember 2026`; in Spanish `3 de diciembre de 2026`; in every language with month names `d MMMM yyyy`. Month names are read in any of those languages, ignoring case. A date format may hold literal text between single quotes (`d 'de' MMMM 'de' yyyy`). English reads a numeric date day first (`dd/MM/yyyy`) only when its day is above 12 (`15/01/2026`); when both day and month are 12 or less (`03/12/2026`) it could be either day, so it is kept as written + FMT-07 saying that its day and month could be swapped; one that does not exist (`31/02/2026`) or any other text is kept as written + FMT-07. Both messages list the accepted forms for that field, written with one day (`2026-12-31, 31/12/2026, 31.12.2026, 31 décembre 2026`). `check` does not read dates: FMT-07 comes at conversion. The front matter keeps the date as written; DOCX → MD keeps a date unchanged in Word as written, and reads a field date edited in Word in the same forms and writes it ISO (WRD-11); a date edited in the version table is read the same way and comes back ISO when the table format has a day, else as the table shows it (`12/2026` for `MM/yyyy`), which the next conversion shows the same (§8). The version table sorts `history` by the day each date means, then by version within a day; an entry whose date cannot be read goes before the first entry with a higher version, never where its text would sort. `dcterms:created` reads `date` the same way. A version table whose `date_format` is empty is free text: its dates are shown and read back as written. A **free-text** field (`format: ""`) is shown as written, without date formatting (typography still applies), never read as a date and never warned about, even for `date`, whose `date_format` option it ignores; it takes no date default. A field reading a custom key with no `format` already behaves so. Formwork 4.0.3 and earlier read `format: ""` on a field of `date` as an empty format and show that date empty: every machine that shares such a profile needs 4.0.4.

**Markdown starter (4.0.4).** `formwork new`, MCP `document_starter` and the app's "New Markdown document" give a Markdown file ready to fill for a profile variant (the asked language, else the default one; a language the family lacks gives the default variant + PRF-03). Its front matter has `lang` (the variant key; none for `und`) and `profile`, then every enabled field of the variant in form order (the fields its Word template has a place for; with a theme, every enabled field, as the theme outputs show them all; a language without a Word template always has `title`, `date` and `version`), fields reading one key on one line, each under a YAML comment in the variant language (French, else English): the field's label (else its usual name), required or optional, then the accepted date forms (listed as in FMT-07), the options of a choice, "free text", or for the version that it is the document's current version, shown on the cover, a higher version in `history` being used instead. Values: the field's default; else today, ISO, for a date; the first option of a choice; the version of the newest history entry for the version; else the label, else the usual name of the key (a free-text field included). A field with a date default (`{date: conversion}`, `{date: file}`) gets its line commented out (`# due: 2026-12-03`), with a comment saying which date applies without it. A variant with a version table gets `history` with two entries of today (the first version of the field's format, then the next one), with the keys of the table's columns (`version` and `date` always), under comments that say what the list is, that the highest version, there or in `version`, is the document's, that the document's table shows them newest first when it does, and what each key holds, the date with its accepted forms. Without a version table, the version is the first one (`1.00` for `x.yz`). The body is a `# Introduction` heading and one paragraph saying where to write. Converting the starter as it is gives no warning from it, `check` none, and DOCX → MD gives back the same values. The starter is written only where asked, to a `.md` path (another extension is refused with a message saying so): `formwork new` and the app refuse an existing file unless forced (the app's save dialog asks first); MCP returns the text and writes it only to an absolute `path`, replacing a file only with `force`.

**Write-back and `version bump` keep the user's layout.** They change only the lines of the keys they set: a changed value replaces its lines (a one-line value keeps its end-of-line comment), a new key goes at the end, and a new `history` entry follows the last one in the same style, flow `- { … }` or block. When the version table read back (§8) changes `history`, entries left unchanged keep their lines, comments included, and the blank and comment lines above an entry go with it. An edited entry (same version, else the same place between unchanged neighbours) has only its changed keys rewritten, each keeping its end-of-line comment; a removed entry leaves its comment lines; a new entry is written in the style of the last one. A new `history` is written in flow style. Key order, other values, comments, blank lines and line endings stay byte for byte. A layout that cannot be patched safely (e.g. `history: [ … ]`) is rewritten whole + warning (FMT-09).

### 6.3 Embedded metadata

Each generated DOCX carries a hidden custom XML part (namespace `urn:formwork:v1`). Word keeps it on save.

| Content | Used for |
|---|---|
| Schema and tool version | Compatibility |
| Profile id + hash, and the variant language (V3) | Pick the right profile and variant on return. The hash covers `profile.yaml` and the templates only, so other package entries (later, preview images) do not change it. Files written by 2.0.0 have no language and still read |
| Full front matter, as resolved: explicit values and a title taken from the first heading included, in the user's layout with these values patched in (FMT-09). Files before 4.0.4 hold it rendered canonical | Restore keys not visible in the document, as written |
| Title source (4.0.4): the title came from the leading `# Heading`, which left the body (`heading`) or stayed in it (`kept-heading`); absent for a title from the front matter or an explicit value | Give the title back as that heading (HDG-05) |
| Version table (4.0.4): its position among the tables of the main document outside the body, its header cells and columns, the date format and language of its dates, the row order, and the cells of each row with the `history` entry it shows | Read rows edited in Word back into `history` (§8, WRD-11), without the profile |
| Source Markdown + per-block hash | Source reuse, change detection |
| Field record (V2): key, target, text written, format, and the template text around each `text:` placeholder | Read back field values edited in Word (§8), without the template |
| Image manifest (hash → original path, alt) | Restore image files (§9) |
| Code block languages | Restore what Word cannot show |
| Mermaid diagrams (V4): each diagram drawn as a picture, in document order, with its source and the SHA-256 of its SVG part. Files from 3.x have none | Give back the fence of a picture left unchanged in Word (MER-01) |
| Equations (V4): each formula of the body in document order, refused ones included, with its LaTeX, the fingerprint of its Word equation and whether it was refused. Files from 3.x have none | Give back the LaTeX of an equation left unchanged in Word (MTH-02) |

If the part is missing (plain Word file, or a file saved by LibreOffice or Google Docs), DOCX → MD runs in **plain mode**: default profile mapping, images to `<name>_assets/`, no source reuse. The title comes back as a `# Heading` at the top of the body, unless the body already starts with it: what the profile's title field shows when its target is a content control or a property, else the `Title` document property. When the profile's body start (marker, TOC) cannot be found, the whole body is read, with a warning (WRD-09).

### 6.4 Review file (V2)

DOCX → MD writes `<name>.review.md` next to the Markdown when the DOCX contains comments or tracked changes, and no review file otherwise. Tracked changes are accepted in the Markdown, and the review file keeps a record of them. Agents can read this file and act on it.

- Comments come with their author, date, the text they are anchored to, and their replies. A resolved comment is marked `(resolved)`.
- The review file follows the output rules of §12: an existing one is replaced only with `--force`.
- The CLI prints its path, the MCP `convert_docx` result returns it as `review`, and the app shows it with the outputs.
- Comments are not written back into the Markdown, and the next MD → DOCX does not recreate them.

```markdown
---
source: rapport.docx
extracted: 2026-10-29T14:03:00
---
## Comments
### C1 · Marie Martin · 2026-10-20
> quoted anchor text

Please add the SLA figures here.
- Reply · Jean Dupont: Done in v1.3.

## Tracked changes (accepted)
| # | Type | Author | Date | Text |
|---|---|---|---|---|
| 1 | insert | Marie Martin | 2026-10-20 | "within 4 hours" |
```

## 7. MD → DOCX

**Steps:** parse Markdown → resolve metadata → open the template → fill fields and version table → write the body at the marker → embed metadata → set document properties → save.

| Markdown | Word | Default style |
|---|---|---|
| `#` … `######` | Headings 1–6 | `Heading 1`…`6` |
| Paragraph | Paragraph | `Normal` / `Body Text` |
| `**` `*` `~~` | Bold, italic, strike | direct run formatting |
| `` `code` `` | Inline code | `Code Char` |
| Fenced code | One paragraph per line, colored tokens | `Code Block` |
| Bullet / ordered / nested lists | Template numbering, one instance per list | `List Bullet`, `List Number` |
| Task list | Clickable checkbox content control at item start | list styles |
| Blockquote | Quote | `Quote` |
| Alert `> [!NOTE]` | Paragraphs with border and shading, first line is the type label | `Callout Note`… |
| Table | Table, repeated header row, alignment | template table style |
| HTML `<table>` with `rowspan` / `colspan` (V2) | Table with merged cells | template table style |
| Link / `#anchor` | Hyperlink / internal bookmark | `Hyperlink` |
| Image | Inline picture | — |
| Footnote | Word footnote | `Footnote Text` |
| `---` | Bordered empty paragraph; hidden (no space in Word) with `thematic_break: hidden` | `Horizontal Rule` |
| `<!-- pagebreak -->` | Page break | — |
| `<!-- toc -->` or `toc: true` | TOC field (template TOC used if present) | `TOC 1`… |
| Other HTML comment | Hidden text, restored on return | — |
| `<u>` `<sub>` `<sup>` `<br>` | Underline, subscript, superscript, line break | — |
| Math `$…$`, `$$…$$`, ```` ```math ```` (V4) | Native Word equation: inline, or in a paragraph of its own for display math | body style |
| ```` ```mermaid ```` (V4) | Picture of the diagram (SVG with a PNG fallback) in a paragraph of its own | body style |

Styles missing from the template are added from Formwork defaults. Callout styles are paragraph styles, so a template can restyle them like any other.

**Headings and numbering.** When the template numbers `Heading 1`…`k` from one list (the numbered heading chain; V2 also follows the heading styles a profile maps), deeper headings take the look of `Heading k`, the next levels of its list and an extrapolated indent (HDG-08), and manual numbers are stripped unless `strip_heading_numbers` is `false` (HDG-04).

**Page break after the TOC.** Unless `page_break_after_toc` is `false`, the body starts on a new page after the template TOC or a body TOC, without doubling a break already there; a continuous section break is no break (TPL-18).

**Layout rules (V4).** The variant's `layout:` rules (§6.1) apply to the output only; `enabled: false` skips them all and writes tables as in 3.0.
- Tables: `width: content` (the default) writes automatic table and cell widths, which Word fits to the text, and a column grid estimated from the text for LibreOffice, which draws the grid as written (LAY-04). `page` spans the text width with equal columns. `split_rows: false` adds `w:cantSplit` to every row of the body tables, `true` writes it off. The version table and the template's own tables are never touched.
- Headings: the heading styles of the output get `w:pageBreakBefore` for the levels listed in `page_break_before` and `w:val="0"` for the others; `keep_with_next` sets `w:keepNext`, with `w:keepLines` when on. Both go on styles, never on paragraphs (LAY-01), and handle `w:basedOn` (LAY-03).
- `widow_control` sets `w:widowControl` in the document defaults, and in the body style when it sets the other value, itself or through `w:basedOn`; when the template lacks the body style, in the style it is added on (`Normal`).
- A style or settings rule the template already follows writes nothing (LAY-05).

**Page numbers (4.1).** The variant's `page_numbers` settings (§6.1) change the footer of the output's body section (the section the generated body goes into), before the fields are filled; the template never changes. The pages it numbers show the section's `default` footer, and its `even` footer too when the settings part has `w:evenAndOddHeaders`; a section without its own reference shows the one of the nearest section before it.
- **No number in the template, `enabled: true`:** one paragraph is added at the end of each of those footers, in the template's `footer` style, aligned by `w:jc`, with the format and position chosen, else `page_of_total` on the `right`. Nothing is replaced. A section without a footer gets one. Without `enabled: true`, a template without a number keeps none.
- **A number alone in its paragraph:** another format replaces the paragraph's content and keeps its run properties and its tabs; another position sets `w:jc` and drops the tabs before the number; `enabled: false` removes the paragraph, or leaves it empty when its container would hold no block without it. A custom text replaced by a format warns with both texts (LAY-08). The rewrite is made in the footer part itself, so it reaches every section that shows that footer, a cover section whose footer the template already numbers included. The format and position asked are compared with the first number found (footer before header, default before even pages): mirrored odd and even numbers both take the position asked only when it differs from the odd pages' one.
- **A number that shares its line** is never changed: a setting that differs from it warns and is not applied (LAY-06). A number in a content control (`w:sdt` within the paragraph) shares its line; one in a text box has its own wording.
- **A template without section properties** gets no change, with a LAY-07 warning: Formwork cannot tell which footer the body pages show. `enabled: false` gives none: such a template has no footer, so no number.
- **The cover never gets a number (LAY-07).** A different first page of the body section (`w:titlePg`) is respected: only the other pages get it. A footer that another section shows too, through its own reference or by inheritance, is copied with its relationships first, and only the body section references the copy. The section after the body's, when it has no footer reference of its own and so would show the body's footer, gets a reference to the footer it showed before (an empty one when it showed none). When the body section is the first one and a cover comes before the body without `w:titlePg`, the section gets `w:titlePg` and a first-page header and footer that copy its default ones, without the number. When the next section has its own first page (`w:titlePg`) and no first-page header or footer of its own, it gets references to the ones it showed before (empty ones when it showed none), so it never shows those copies. A cover is content before the body followed by a page break: in the template (`w:br w:type="page"`, or a paragraph's own `w:pageBreakBefore`), or at the start of the generated body (the page break after the template's TOC, TPL-18, or a first block whose style starts a page, the layout rule `page_break_before` included); a title on the body's first page is no cover. Numbering still starts at 1, so the first numbered page after a one-page cover shows 2, unless the template restarts it.
- **Fields.** The number is real complex fields, `PAGE` and `NUMPAGES`, with a cached result, which Word and LibreOffice update as they lay out the pages.
- Settings the template already follows change nothing (LAY-05).
- `toc_levels` sets the `\o "1-N"` range of a body TOC and of the template TOC, and the entries pre-filled down to N, with the `TOC n` styles the template lacks added from the defaults; unset, the template TOC keeps its depth (TPL-10) and a body TOC lists 3 levels.

**Formulas (V4).** comrak reads `$…$`, `$$…$$` and `` $`…`$ `` with pandoc's rules (no space after the opening `$`, none before the closing one, no digit after the closing one; no-break spaces count as spaces). Formwork adds its own, so that amounts stay text (MTH-01): an inline `$…$` is text when its opening `$` comes right after a letter or a digit (`12 M$`, `US$`) or right before `.,;:!?)»/` (`7 $),`, `5 $/mois`), or when its closing `$` comes right before a letter or a digit. Such a `$` is escaped and the text read again, so the rest of its inline Markdown stays; `\$` forces a dollar sign. On the way back, a `$` that would read as a formula is written `\$`, and a letter or a digit against an equation as a character reference. A ```` ```math ```` fence is display math. `math: false` (variant option or `formwork:`) turns this off: `$` is text and the fence a code block, as in 3.0. A paragraph holding only `$$…$$`, and a fence, become an `m:oMathPara` in a paragraph of the context's body style; any other formula is an `m:oMath` among the runs. `\displaystyle` and `\textstyle` are dropped, and a display formula with a top-level `\\` is wrapped in `gathered`. The `m` namespace is declared on the root of each part that holds an equation. A formula the converter refuses stays a code span or a `latex` code block, with a warning that names it and its line (MTH-02, also from `formwork check`). Each formula is recorded in the metadata (§6.3). The cached entry of a heading in a TOC holds its equation; Word's TOC update flattens it. A formula reaching a field, in a title taken from the first heading or a front matter value, stays LaTeX text, `$` included, with a warning (MTH-04). Typography never touches formulas (TYP-01), and slugs keep their LaTeX text (LNK-01).

**Default code look.** `Code Char` is monospace in a muted color, without shading. `Code Block` lines form one shaded box, padded, with space around it.

**Mermaid diagrams (V4).** A ```` ```mermaid ```` fence becomes a picture of its diagram (MER-01); `mermaid: false` (variant option or `formwork:`) keeps it a code block, as in 3.x.
- *Rendering.* `formwork-mermaid` draws the diagrams with merman 0.11.0, which follows Mermaid 12.3.0: every family, Mermaid's `default` theme (a `%%{init}%%` may pick another), strict security, SVG text labels, a 2 s deadline and merman's size budgets per diagram, no network. It always runs in a helper process: the CLI and the MCP server run their own executable with the hidden `render-diagrams` command, so that a renderer crash, which aborts a release build, never takes the conversion with it. All the diagrams of a document go to the helper in one request; identical sources are drawn once.
- *Text.* The diagrams use the template's body font (MER-03): the body style's font along `basedOn`, then the document defaults, then the theme minor font. When its regular file is among the system fonts (on macOS also Word's own) and its licence allows embedding, the SVG holds real text in that family, so it can be searched and the readers' Word draws it with their copy of the font; the bold file is used for bold labels. Otherwise the text is drawn as outlines of the bundled Liberation Sans (Arial's metrics, OFL), with a warning that says whether the template names no font, the font is not installed, or it has no usable regular face. Either way the SVG has no CSS, no filter and no external reference: Word ignores CSS and drops filtered groups (WP-50).
- *Picture.* The SVG goes in through the image path (§9, IMG-04), with a PNG fallback drawn from it at ×2, at its native size at 96 DPI, capped to the text width (IMG-02) and to the text height of the page; text that falls below about 7 pt gets a warning (MER-02). Alt text: `accDescr`, else `accTitle`, else "Mermaid diagram (<type>)" in the variant's language; `accTitle` is also the picture title. Typography never touches a diagram (TYP-01).
- *Failures.* A syntax error, an unknown type, a size over budget, the deadline, a missing helper or one of another version keeps the fence as a code block with one warning naming the diagram and the reason (MER-02); `formwork check` and MCP `check_markdown` draw the diagrams too, with outlined text, and report the same refusals at the line of each fence. Each drawn diagram is recorded in the metadata (§6.3).

### 7.1 Typography (V3)

Each variant can make the text of the Word output follow its language's typography, rule by rule. The rules run at MD → DOCX only; the Markdown source is never changed (PITFALLS TXT-07, TYP-01…TYP-05).

```yaml
typography:              # in a variant; every key is optional
  space_before: thin     # before ; : ! ?   thin | nbsp | none | keep
  quotes: french         # straight "…"     french | english | german | keep
  apostrophe: true       # ' that marks no quote → ’ (l’été, ’90s)
  ellipsis: true         # ... → …
  em_dash: semicolon     # spaced —         keep | semicolon | comma | colon | en_dash | parentheses
  dates: "d MMMM yyyy"   # keep | a date format
  numbers: french        # keep | french | german | english | plain
  hyphenation: true      # Word's automatic hyphenation (off unless set)
```

| Rule | Choices |
|---|---|
| `space_before` | `thin`: U+202F before `; ! ?` and U+00A0 before `:` · `nbsp`: U+00A0 before all four · `none`: spaces there are removed · `keep` |
| `quotes` | Straight quotes that pair up. First level, then second level for nested double quotes and for single quotes: `french` `« … »` with U+202F inside (guillemets typed by hand get them too), then `“ … ”` · `english` `“ … ”`, then `‘ … ’` · `german` `„ … “`, then `‚ … ‘` · `keep` |
| `em_dash` | An em dash with a space on each side, between two words, becomes `;`, `,`, `:`, a spaced en dash `–`, or parentheses: two dashes of one sentence enclose the remark, a lone dash opens one that closes at the end of its sentence (else it stays); dashes never pair across sentences. A dash in a range or a compound (`1990—2000`) stays |
| `dates` | Rewrites ISO dates (`2026-11-12`) and dates with a month name of the variant language (`12 novembre 2026`, `November 12, 2026`) with the format (tokens: §6.1) |
| `numbers` | `french` `1 234,56` (U+202F) · `german` `1.234,56` · `english` `1,234.56` · `plain` `1234,56` |
| `hyphenation` | On adds `w:autoHyphenation` to `settings.xml`, off removes it |

**Defaults.** A variant without a record, or a rule the record leaves unset, takes the default of the variant language (its primary subtag). Existing profiles get them too. Hyphenation is off in every language and a profile turns it on explicitly: Word hyphenates the whole document, the template's cover included, and would break its labels in narrow cells.

| | `fr` | `en` | `de` | Other languages, `und` |
|---|---|---|---|---|
| `space_before` | `thin` | `none` | `none` | `keep` |
| `quotes` | `french` | `english` | `german` | `keep` |
| `apostrophe`, `ellipsis` | on | on | on | off |
| `em_dash` | `semicolon` | `keep` | `keep` | `keep` |
| `dates` | `d MMMM yyyy` | `keep` | `keep` | `keep` |
| `numbers` | `french` | `keep` | `keep` | `keep` |
| `hyphenation` | off | off | off | off |

**Where the rules apply:** the text of the body (paragraphs, headings, lists, tables, quotes, callouts, footnotes, link text) and the field values a profile fills. A rule sees the whole paragraph across its formatting runs (`**Note** :`). In a field value, the dates and numbers rules skip a value shaped by the field `format` and the version; `choice:` values are left. Heading slugs come from the Markdown text, so `#anchor` links keep their target.

**HTML.** Text that Formwork writes into Word as text is typeset like any text: the text of inline tags such as `<span>`, of HTML blocks rendered as text (HTM-01) and of merged-cell tables. The text inside code-like tags (`code`, `kbd`, `samp`, `var`, `pre`) is never typeset, nor, since Word only gets the text, the same text elsewhere in the body. Tags and attributes are never touched.

**Where they never apply** (TYP-01): code spans and blocks, code-like HTML tags, HTML tags and attributes, link targets and titles, autolinks, URLs and e-mail addresses written in the text, times and other digit:digit forms (`14:30`, `1:1000`), comments, math, front matter keys, Word field codes, and template text that Formwork does not write.

**When in doubt, leave as is** (TYP-03). The dates rule leaves numeric dates (`03/04/2026`, `12.11.2026`), dates glued to other text (`REF-2026-11-12`, `2026-11-12T10:00`), impossible dates, and ordinals (`1er novembre`). Straight quotes that do not pair up (an inch mark `12"`, a quote left open) leave every double quote of the paragraph as written. A single quote is an apostrophe when in doubt: always between two letters (`l'été`), never a quote mark next to a digit (`'90s` → `’90s`; a foot mark `5'` stays). Single quotes pair only when all the others of the paragraph form clean pairs within one sentence, an opener at a word start and a closer at a word end with at least two letters between (`'oui'`); otherwise none pairs, and each goes through the apostrophe rule (`rock 'n' roll` → `rock ’n’ roll`, `students'` → `students’`). The numbers rule rewrites a number only when its separators can be read one way: a lone decimal comma (`3,14`) with French numbers, or next to a currency or percent sign (`3,14 %`) with the other styles, since `(3,4)` may be a pair of numbers; a lone decimal point next to a currency or percent sign (`12.5 %`); both marks (`1.234,56`, `1,234.56`), or thousands repeated or grouped by no-break spaces (`1,234,567`, `1 234`). It leaves `1,234` and `1.234`, integers without separators (years, codes, postal codes), versions and section numbers (`1.2`, `v2.0.1`), IP addresses, phone numbers, numbers glued to letters or signs (`A4`, `12kg`, `#12`, `-12,5`), and numbers next to a plain space and another number.

**Way back.** Source reuse sees a block that differs from its source only by typography as unchanged (§8). A field value is recorded as the document shows it, typography included (WRD-11). An edited block comes back as Word wrote it.

**Bypass.** `convert --typography off` (MCP `typography: false`) skips every rule for one conversion, hyphenation included: `settings.xml` stays as in the template. A profile can set `enabled: false` in the record for the same effect.

**Date format errors.** A `dates` format that cannot be written in the variant language (e.g. month names Formwork lacks) turns the dates rule off, with an FMT-07 warning.

## 8. DOCX → MD

**Steps:** read the embedded metadata (if any) → accept tracked changes, extract comments → normalize runs → map styles to Markdown → extract images → emit Markdown → write the review file.

Rules:
- Styles are matched by built-in name or profile mapping, never by localized style ID (French Word: `Titre1`).
- Kept: everything in §7 plus underline, sub and superscript (as HTML tags). A task is read from its checkbox control, or from a ☐ / ☑ glyph at item start in older documents. A list inside a quote is a quote-style paragraph with numbering.
- Dropped with a warning: custom colors, fonts, sizes, highlight, section breaks, floating layout, text box styling.
- Word equations read as LaTeX math (V4): `$…$` inline, `$$…$$` for a display equation, inline in a heading or a table cell. The equations are aligned with the formulas stored in the metadata by a common subsequence of their fingerprints, weighted by equal letter styles, with relative position breaking ties; an aligned equation is unchanged and gives back its stored formula, so its block's source is reused byte for byte, also after a copy and paste or a swap in Word. A formula refused at MD → DOCX was kept as code inside a marking bookmark: that code reads back as the formula while it is unchanged, and other code with the same text stays code (MTH-02). An equation edited or made in Word, or read from a file without stored formulas, is converted, and its LaTeX converted back to check it: a different equation gives a warning naming it (MTH-05). An equation with tracked changes counts as edited and reads as accepted, a structure Word marks deleted left out whole. One that cannot be converted, or that sits in a code line, keeps its plain text, in a code span or a `math` code block, with one warning per document (MTH-03). Word's TOC copies of heading equations are skipped.
- Unchanged blocks reuse their original Markdown source (V2). Changed or new blocks use the canonical style below. A block that differs from its source only by the typography of §7.1 is unchanged (V3); an edited block comes back with the characters Word holds, typography included.
- A Word table with merged cells becomes an HTML `<table>` with `rowspan` / `colspan` (V2).
- Mermaid pictures (V4): a picture whose SVG part has the hash of a diagram in the metadata, each entry taken once and in order, reads as that diagram's fence where a block fits; source reuse then gives its text back byte for byte. A resized picture keeps its bytes, so it is unchanged (IMG-02); a cropped one too, with a warning that the crop is lost. A changed picture or an edited SVG has a new hash and is an image in `<name>_assets/`; so is any diagram in plain mode, and a picture beside text in its paragraph, in a heading or a table cell, with a warning that its source is dropped. "Convert to Shape" leaves no picture (IMG-09). A diagram of the metadata that no picture matched gets a warning naming it by its first line: its source is dropped (MER-01).

**Source reuse (V2).** With embedded metadata, each block read from Word is compared with the source blocks, aligned in order, so inserted, deleted and moved blocks do not shift the others. A block whose document model equals that of a source block is written as its original Markdown text, byte for byte. Equality is on the model, so a change of Markdown style alone (`*` → `-`) never counts as an edit. Plain mode has no source and gives canonical Markdown.

**Field values edited in Word (V2).** Each mapped field is read back from the document:
- `cc:`, `prop:` and `choice:` targets are read directly;
- a `text:` target is read from the paragraph or cell its placeholder sat in, found by the template text around it. When that text changed too, the field is not read back, and a warning says so.

A value that differs from the embedded one wins: it goes to the front matter, with a warning naming the field and both values. The embedded value is what the document showed, after typography (§7.1), so a value that only got typography is not a change. A date is read back as any date is read (§6.2, FMT-07): with the field's `format`, or in a form usual in the document `lang`, else the variant language (`4 décembre 2026` in a `dd/MM/yyyy` field), and written ISO; a format without a day (`MM/yy`) gives the first of the month.

**The title goes back where it came from (HDG-05).** A title from the front matter or an explicit value goes to `title:`. A title the leading `# Heading` gave goes back to that heading at the top of the body, with no `title:` key: unchanged, it is the source heading byte for byte; changed on the cover in Word, it is `# New title`, with the WRD-11 warning. With `first_h1: heading` the heading stayed in the body, so the title needs no key, unless it was changed on the cover, which keeps the new one in `title:`.

**The version table is read back (WRD-11).** The table is the one at the recorded position whose header row has the recorded cells, else the first table outside the body whose header row has those cells, or the recorded columns as `inspect` reads a header. Each row under the header is read by the recorded columns; a row with no text is skipped. When the rows equal the recorded ones, `history` stays as embedded. Otherwise the table wins. A row equal to a recorded one, in the same order, keeps its entry as written; a row with the version of a recorded row left, anywhere in the table, is that entry moved or edited; in a changed run with as many rows left on each side, rows pair by position (a version edited in Word). A paired entry keeps its values for unchanged cells and for the keys the table does not show. Other rows are new entries, and the recorded rows left are removed; a removed entry that had values the table does not show warns that they go with it. `history` keeps the user's order: the table order, reversed when the entries it keeps run the other way in the front matter (oldest first when that cannot be told, as `version bump` writes it), so a new entry goes where its table neighbours put it. It is patched in the user's layout (§6.2), with one warning for each kind of change that has versions: added, edited, removed. A date is read like any `history` date (§6.2, FMT-07), in the table's format or a form usual in its language (`3 décembre 2026`): it comes back ISO when the format has a day, else as the table shows it (`12/2026` for `MM/yyyy`), which the next conversion shows the same; a free-text table (empty `date_format`) gives it back as written. `version` then follows the version rule (§10, FMT-10). A table not found, a row with merged cells or another number of cells, or a date that does not fit the format keeps the embedded `history`, with a warning naming the row (its number under the header). A file written before 4.0.4 has no table record: the profile's version table is looked for by its header, as `inspect` does, and its rows are compared with those the embedded `history` gives.

**Canonical Markdown output:** ATX headings · `-` bullets · `1.` ordered · `*italic*` · `**bold**` · `~~strike~~` · fenced ` ``` ` code · pipe tables · one line per paragraph · `\` for hard breaks · one blank line between blocks · UTF-8 without BOM · LF line endings, or CRLF when the embedded source used them (ENC-02).

## 9. Images

**MD → DOCX**
- Relative paths resolve from the Markdown file's folder. Absolute paths and `data:` URIs are accepted.
- Remote URLs are not fetched (offline). The alt text is inserted with a warning.
- Missing file: placeholder with alt text + warning.
- SVG is embedded with a PNG fallback. WebP and TIFF are converted to PNG. AVIF is refused with a warning (no pure-Rust decoder).
- Each image's original path is recorded in the image manifest.

**DOCX → MD** (output folder = folder of the output `.md`)

| Case | Image written to |
|---|---|
| In the manifest, original path inside the Markdown folder | Same relative path as before |
| In the manifest, original path outside (absolute or `../`) | `<name>_assets/<original file name>` |
| Not in the manifest (new image, replaced image, plain mode) | `<name>_assets/image-001.png`… |

- An image unchanged since generation (its hash is in the manifest) whose original file is still on disk, inside the Markdown folder, keeps its path, and nothing is written, even when the embedded bytes were converted (WebP → PNG). `data:` URIs and paths outside the folder go to `<name>_assets/`.
- A file that already exists with the same content is reused. A different file with the same name is never overwritten: the new image gets a `-2` suffix.
- A written file gets the extension of its real format.
- Images are never written as base64.
- Images from the template (logo, cover page, headers) are never extracted.

## 10. Template fields and version table

**Detection** (`formwork inspect template.docx`), most reliable first:
1. Content controls (tag, title, placeholder text). A tag `formwork:<key>` gives the key `<key>` (4.1, TPL-27). Word's settings become the field's (4.1): the title (`w:alias`) its `label`, unless it only names a reserved key (`Title` or `Titre` on `title`, which the app names in the user's language), a date picker's format its `format`, mapped from Word to LDML (`M/d/yyyy` stays, `dddd d MMMM yyyy` gives `EEEE d MMMM yyyy`; TPL-26; time letters stay text + FMT-07 warning), the items of a drop-down list or combo box its `options` (TPL-25). A repeating section, or a control holding other controls, is no field + warning (TPL-24); a control around checkboxes marks their group (step 4)
2. Document properties, and the fields that display them
3. Placeholder text: `{{formwork:key}}` (key `key`; `{{key}}` is still read), `[Text in brackets]`, `XXX`, `TITRE`/`TITLE`, `x.yz`, `JJ/MM/AAAA`, `MM/AA`, `YYYY-MM-DD`, `YYYY-MM`, `XX juin AAAA`, `JJ mois AAAA`, `DD Month YYYY` (a date with the month in words, `dd MMMM yyyy`; any case for `mois` and `month`), `Prénom NOM`, `First Name LAST NAME`, `First name Last name`, in body, headers and footers. A name placeholder includes a following `et rôle`, `et fonction`, `et titre`, `and role`, `and title` or `and position` (the English word may start with a capital). The key comes from the label on the same line, else the cell on the left. A placeholder that fills its table cell takes the cell above it in the same grid column instead, when that cell has text, does not span the table, and its row has no placeholder (signature columns); but not in a label/value block, where the cell on its left is a label (text, no placeholder) and the cell above is in the paragraph style of the placeholder's cell, the value of the row above. Each date placeholder is its own field. A field keyed by its label keeps it as its `label`, as written (`Date d’applicabilité`), unless the key is reserved or drops words of it (`est la propriété d’` gives `propriete` and no label). A name without a label gets the key `name`
4. Checkbox groups: `[ ]` / `[X]` or checkbox content controls next to a label. A group marked `formwork:<key>`, by a control around its boxes or on each box, takes the key `<key>` and the mark's title as its label, as in step 1 (4.1, TPL-27)
5. Version table: a header row that looks like version / date / author / changes, in English or French, alone or inside a larger table. Sample rows below it give the row formatting and are removed
6. Body start: a body marker (also a paragraph holding the `formwork:body` control, 4.1), else the TOC, else the first `Heading 1` paragraph (V2). A template with none of them is proposed `replace-all`
7. Style learning: for each style, the direct formatting of its first sample paragraph with text (replaced body and TOC entries), which `styles_from_samples` moves into the style at conversion. A numbering is kept only if it exists, and never goes to the default paragraph style. TOC entries of numbered headings show their numbers when the counters are decimal (or `isLgl`), with a tab to a left tab stop past the number, as Word writes them, unless the TOC style has a hanging indent or a left tab stop of its own, which places the title; a body TOC does the same. Other formats wait for an F9 update in Word. `inspect` names those styles in one TPL-16 warning

**Marked fields and Word controls (4.1, TPL-24 to TPL-27).** Text inside a control with a tag or title is that control's sample: it is no placeholder of step 3 and no place of its own. The order of a control's settings never counts (Word and LibreOffice write them differently). Filling a date control writes the value as text and sets its `w:fullDate` to the date it reads as (removed when it reads as none); a date control whose language (`w:lid`) is not the variant's warns (TPL-26). A value outside a drop-down list is written + warning (TPL-25); a combo box takes any text. A repeating section and a control holding other controls or checkboxes are left as they are + warning (TPL-24): text there would make a document Word cannot open. A checkbox group is filled and read back by its `formwork:<key>` mark first, then by its label; a group marked for another field is never taken by label. Controls of other tools (SharePoint) keep their tag and their `cc:<tag>` target.

**At conversion** the output's styles go through, in order: a styles part for a template without one (TPL-15), style learning (step 7), the deep headings (HDG-08), the style and settings layout rules (§7), then the page break after the TOC, which sees them (TPL-18). The body, the fields, the TOC rebuild with its layout depth, the metadata and the hyphenation follow.

**Keys** come from the tag, property name or label: lower-case ASCII words joined with `-`, accents removed. French elided articles are dropped (`d'`, `l'`, `qu'`, `n'`, `s'`, `c'`, `j'`, `m'`, `t'`, straight or curly apostrophe), and a parenthesised plural joins its word (`Approbateur(s)` → `approbateurs`). Stop words are trimmed at the start and the end only (`le la les l de du des d un une et est sont the a an of and is are`): `Date d'applicabilité` → `date-applicabilite`, `est la propriété d'` → `propriete`, `Propriétaire du document` stays `proprietaire-du-document`. A label made only of stop words keeps them all. Known labels map to reserved keys (`Titre` → `title`). Two fields with the same key become `key`, `key-2`…, both reading `key`. Profile ids use the same rules.

Detected fields are proposed as a mapping. In the app, the user confirms or edits it on the mapping screen. Agents can write it directly via MCP. Any field can be marked `required`, optional or `disabled`.

**Template places (V3).** The places a field can target, in the parts detection scans (the cover before the body start, without the version table samples; headers; footers): content controls with a tag or title (but those of TPL-24 and those around checkboxes), properties shown by a field, checkbox groups, the placeholders of step 3 outside tagged controls (block-level or inline, 4.1), and every other non-empty paragraph text of at most 60 characters ("Diffusion restreinte"), except in the TOC and in paragraphs holding a field, a checkbox or a content control. Each place has its target, kind (`control`, `property`, `choice`, `placeholder`, `text`), part (`cover`, `header`, `footer`), occurrence among identical texts (counted as `text:…#n` counts them, so a repeated text gets `#n`), the label detection gives it (in the header row of the version table, its own cell text, since each header cell names its column), and whether detection proposes it. For an installed variant, each place also names the fields whose target reaches it (`used_by`): the same target, or a `text:` target without `#n`.

**Suggested fields (V3):** the fields detection proposes for a variant's template that reach no place a field already uses. A suggestion whose key a field of the variant already has takes the next free key by the key rule below (`date-2`, reading `date`).

**Replacing a template (V3).** A variant gets a new template with a report: each field is **found** when the new template has its target, or **lost**. A `text:…#n` whose occurrence moved is found again by its surroundings, the WRD-11 way: the paragraph text around it, else its label, in the same kind of part; among the occurrences with those surroundings, the one at the same rank when both templates have as many, else the only one. A `prop:` target is also found when the new template defines the property. Texts count as filling counts them: where `text:` targets overlap (`JJ/MM/AA` within `JJ/MM/AAAA`), the longer target of an enabled field takes the text, so a field whose text the new template has only inside such a longer text is lost. A `text:` or `choice:` target the new template lacks is then looked for at the same position, for a template that is the same document with other texts, such as a translation (TPL-22): in the same kind of part (the cover, the n-th header, the n-th footer), the paragraph at the same rank among those outside tables, or in the same table (its rank in the part), row and cell at the same rank among the paragraphs of the cell, with the same paragraph style. There, a text of the same kind (title, version, date, name, `[…]`, `{{…}}`, `XXX`, any other text, the last only in a table cell, since one paragraph more before it would shift it onto a neighbour), or a checkbox group with as many boxes whose first box is there, that no target found so far reaches. Only the paragraphs detection scans count. With exactly one such place for each place of the target, the field is **matched**: it takes that place (a text found at every occurrence of one new text takes it without `#n`) + warning naming both targets (TPL-22); a place whose target is the field's own is found, not matched. It keeps its key, label, state and default; a date takes the format detection gives its new text (`YYYY-MM-DD` → `yyyy-MM-dd`), unless it is shown as free text (an empty format); a checkbox group takes the new options in order, its fixed default the option at the same position, and its old options become `option_aliases` of the new ones (§6.1). Lost fields become `disabled` and keep their target + warning (TPL-20). The version table follows the new template when detection finds one there with another header (a translation): its header, columns and the date format of its sample rows (`YYYY-MM` → `yyyy-MM`); the row order stays. The **new** fields are the suggested fields of the new template. A dry run reports without saving, and without the TPL-20 and TPL-22 warnings, which its report holds. The new template gets the styles it lacks (TPL-15).

**Checking a replaced template (4.1, TPL-23).** A replace, its dry run included, then checks the new template without Word or LibreOffice, and each problem names its pitfall ID and the fix the app offers, if any: where the body starts (TPL-21; fix: change where the body starts); the place of each field and the fields the replace disabled (TPL-20; fix: place the field again); then a test conversion of the sample document a preview draws, which fills every field and the version table, and the result read back to Markdown and compared with it. A field or the version table not written or not read back (TPL-01, TPL-06, TPL-07, WRD-09, WRD-11), a failed conversion and the first line that comes back otherwise (TPL-23) are problems; a field has one problem at most. The check also says whether the preview can be rendered (the test conversion worked) and lists the fields matched at the same position (TPL-22). The previous state stays pending (§6.1) until the user **accepts** the new template, which deletes it, or **restores** it, which puts back the template, fields and settings exactly as they were. A dry run checks and keeps nothing.
 a field by hand (4.0.4).** In the app, a suggested field offers to move a disabled field of the variant, or another field of the same kind, to its place instead of adding a new one: the field takes the place as a match would, a checkbox group maps its options by position when both have as many, and otherwise takes the new options and says so.

**Layout report (V4).** For a variant, detection reports what its template already does for each layout rule (§6.1), on the template as a conversion sees it: after style learning (step 7), with every heading level past the numbered chain extended (HDG-08). `template_layout` in `formwork-ops` gives it for an installed variant, `template_file_layout` for a template file with a profile (`inspect`). Each rule has a state, `on`, `off`, `mixed` (some of its places on, others off) or `unset` (the template does not say, so Word's and LibreOffice's defaults apply), and the sources that set it:
- **Heading page breaks** (one per level) and **keep with next**: `w:pageBreakBefore` and `w:keepNext` of the heading style of each level (the profile's `styles:` mapping, else `heading N`), from the nearest style along its `basedOn` chain that sets it, else the document defaults. Keep with next combines the heading styles the template has: a style that sets nothing counts as `unset`, so it gives `mixed` next to one that keeps with next. As the rule writes `w:keepLines` with `w:keepNext`, a style keeps with next (`on`) only when both resolve to on; `w:keepNext` off is `off`, and `w:keepNext` without `w:keepLines` is `mixed`.
- **Widow control**: `w:widowControl` of the body style along its chain (when the template lacks the body style, the chain of the style named `Normal`, which the conversion bases the added style on), else of `w:pPrDefault`. Without one it is `unset`: Word and the OOXML spec disagree on a missing value.
- **Table width and split rows**: the template's sample tables in the replaced body, as a hint only (§6.1). `w:tblW` `auto`, or none, is `on` (content); `pct` or `dxa`, the type of a width without `w:type`, is `off` (page). A row with `w:cantSplit` is `off`, and a row without one is `unset`, so rows that differ give `mixed`. No sample table gives `unset`.
- **TOC levels**: the depth a conversion keeps for the template TOC, the upper bound of `\o`, else 3 (TPL-10); none without a TOC.
- **Page break after the TOC**: `on` when a page break, or a section break that starts a new page, comes between the template TOC and the body (TPL-18); else `unset`, also when only text or a continuous section break comes between them.
- **Sources**: a style is named as the template stores it (`w:name`, the form of the `styles:` map), and the app shows it localised; the others are the document defaults, a sample table and a page break (`toc_field` is reserved: the TOC depth has no source).
- **Outside the body**: the paragraphs the output keeps from the template (cover, TOC heading, version table) whose style is the heading style of a level (as the profile maps it), or is based on one, with the level, their own style and their text. A heading rule reaches them too (LAY-02).
- **Page numbers** (4.1): the `PAGE` field the body section's numbered pages show (§7), in their footers, else their headers; none gives `null`. It reports the `part` (`footer`, `header`), the `format` of the text around the field (`number`, `of_total`, `page_of_total` in English or French, whatever the case and spaces, with `NUMPAGES` or `SECTIONPAGES` as the total; else `custom`), the `position` (from the tab stop the number follows: a positional tab's own alignment, else the matching stop of the paragraph and its style; else the paragraph's `w:jc`), its `text` with 3 as the page and 12 as the total ("Pg. 3 – Acme"), and `alone`: whether its paragraph holds only the number and its label. A paragraph with another field, a picture, a content control, a break, text in another tab-separated piece, or in a text box, is not alone.

**Baking the layout rules (4.1, L5).** The layout rules of a variant that a template can carry are written into the template, so every Word user of it gets them, with the code a conversion uses on its output:
- **Style and settings rules**: the heading page breaks, keep with next and widow control, as the conversion writes them (§7), on the template's own heading styles, its document defaults and its body style. A heading style the template lacks is not added.
- **TOC levels**: the `\o` range of the template's TOC (the first one outside the replaced body), and the `TOC n` styles that depth needs, from the Formwork defaults. Without a template TOC the rule shapes Formwork's own TOC, and stays.
- **Page numbers**: the footers of the body section, as `page_numbers` writes them (§7), unless where they go depends on whether the document's body starts a new page after a cover, which only the document tells (LAY-07).
- **Table rules** never: no part of a template carries them, not even its table style (LAY-09).
A rule leaves the variant only when the baked template, prepared as a conversion prepares it (TPL-15, step 7, HDG-08) for a document with every heading level, already does all it asks; the layout report then sees it. Otherwise it stays with its reason: the table rules, no template TOC, a cover that depends on the document, a page number that cannot change (LAY-06), the rules turned off, or a template that still differs (learned samples, copied or missing heading styles). A conversion with the baked template and the remaining rules then gives the same document as before the bake. **Languages** (V4-D4, LAY-10): the styles whose own proofing language (`w:lang`) is not the variant's are listed, except the code styles of the profile, the styles based on them, and the styles that turn proofing off (`w:noProof`, along `basedOn`); each one asked for takes the variant's language with a region, as TPL-14 writes it, and its East Asian and complex script languages stay. Each listed style names the styles that inherit its language through `basedOn` (`inherited`), which follow it, and the code or no-proof styles among them (`kept`), which get their current language written on themselves when it is aligned, so that they keep it. A name not listed is a usage error. Installing goes through the replace-template path (fields matched, TPL-15 styles, previews dropped); a bake that changes neither the template nor the variant installs nothing; `output` writes the fixed template for its owner instead and installs nothing.

**Version history** lives in front matter `history`. The `version bump` command (app button, CLI, MCP):
- increments the last part of `version`, keeping the width the user wrote (`1.2` → `1.3`, `1.09` → `1.10`, `1.00` → `1.01`, `1.2.9` → `1.2.10`). `--major` increments the first part and resets the others: a two-part version keeps the width of its last part (`1.2` → `2.0`, `1.09` → `2.00`), a three-part one gets single zeros (`1.2.3` → `2.0.0`, `1.2.10` → `2.0.0`). A version has two or three parts. Without a version, it starts from the field's format (`x.yz` → `1.00`, `x.y.z` → `1.0.0`);
- appends an entry with date, author and the change note;
- updates `date`.

Only these lines change (§6.2).

**The document's version is the higher of `version` and the highest `history` version** (FMT-10), compared part by part as numbers (`1.10` > `1.9`), never by row position, so that an update forgotten in one place never shows an old version. MD → DOCX fills the version field with it; a missing `version` takes the highest history version, and when both are set and differ, a warning names both. DOCX → MD reads the cover back as a field (§8), then gives `version` the higher of the cover and the history, with a WRD-11 warning naming both when they differ; it adds no `version` line when the document had none and the history gives it. A version with no history entry only warns: no entry is made up.

The version table is filled from `history` in the order set by the profile, sorted by the day each date means (§6.2). A date written as the table shows it (`12/2026` for `MM/yyyy`, as read back from Word) shows the same. DOCX → MD reads the table back into `history` (§8).

## 11. PDF (V2)

Engine chain with `pdf_engine: auto`. The first available engine is used:

| Engine | Platforms | Result |
|---|---|---|
| Microsoft Word | Windows (COM), macOS (JXA) | Identical to "Save as PDF" in Word |
| LibreOffice (if installed, not bundled) | All | Very close |
| Theme, through Typst, built in (4.1) | All | The look of a theme, not of the Word template |

`auto` tries Word, then LibreOffice: it never picks the theme (V4-D10), except for a language without a Word template, which only the theme serves. The Word engine opens the DOCX, updates all fields (TOC, page numbers), exports, then closes without saving. The output always states which engine was used (`word`, `libreoffice` or `theme`).

- **Inputs.** A Markdown file goes through DOCX first, for a Word or LibreOffice PDF. The DOCX is kept only when it is also asked for (`--to docx,pdf`); otherwise it is a temporary file. A DOCX input converts directly. A theme PDF is made from the Markdown, with no DOCX; a DOCX never gives one: asking for it, or a DOCX whose front matter asks for it (`formwork: pdf: theme`), is a PDF failure that says to convert the Markdown, never an export with another engine.
- **Partial result (V3 D18).** The document (DOCX, or Markdown from a DOCX) is written first, then the PDF is exported. When the export fails, the document stays and the result carries `pdf_error`: the catalog `key` and `args`, the English `message` and the technical `detail` (the engine's output when it gave one). When only a PDF was asked for, the failure is an error and nothing stays: the temporary DOCX goes with its folder. `export_pdf` in `formwork-ops` exports the PDF of an existing DOCX again (the app's "Retry the PDF"), with the same engine choice and existing-file rule.
- **Engine choice.** `--pdf-engine` (in the app: the Settings value; in MCP: `pdf_engine`, or `pdf: theme`), else the document's choice (`formwork: pdf: theme`, else its `formwork: pdf_engine`), else the variant's theme default (`theme: { pdf: default }`, §6.1; `formwork: pdf: word` sets it aside), else the profile option, else `auto`. One PDF per conversion: from the Word template, or from the theme with `theme` or for a language without a Word template (with a Word engine asked for it, PRF-08). The theme needs a profile with a theme, or a built-in theme (`--theme`). `--pdf-engine theme` is a CLI flag only: a front matter never says `pdf_engine: theme`, which Formwork 4.0 cannot read in a DOCX that embeds it; there it is ignored + warning (FMT-12). A named engine that is not available is an error. With `auto` and no engine, the error names the engines Formwork looks for and how to install LibreOffice.
- **Theme outputs (4.1).** The theme PDF follows the rules above, its failure next to a written document included (D18). The web page (`.html`, §12) is one self-contained file, rendered in memory before anything is written, so its failure writes nothing.
- **Theme PDF engine (4.1 S2).** The Markdown is read as for a DOCX (fields, `first_h1`, typography, formulas, diagrams), then written as Typst markup in which every text the user wrote is escaped (SMP-06), and compiled by Typst 0.15.1. Only the `formwork` CLI links Typst: the CLI and the MCP server compile through their own executable's hidden `render-theme` helper, the app through the CLI installed with it, one process per PDF, with a versioned JSON protocol and a 60 s limit (SMP-07). The compiler sees the job's files only: no file of the disk, no package (`@preview/…` is refused, nothing downloads), no current date. The Markdown is read by the same code as for a DOCX (`read_document`), and when a conversion makes both, each Mermaid diagram is drawn once, in the DOCX's font. Fonts: those of `assets/fonts/` (SIL OFL), built into the CLI, never Typst's embedded ones; installed fonts are read only for a family the theme names that Formwork does not ship (SMP-03), or for characters the shipped fonts do not cover (SMP-08); Typst's own warnings are passed on (SMP-09). An SVG picture is redrawn self-contained, its linked pictures embedded when they lie in its own folder (IMG-04). The PDF is tagged, its creation date is the document's `date` (none without one), so the same document gives the same PDF. PNG pages for previews come from the same engine. The job holds the profile's logo (redrawn self-contained when it is an SVG, SMP-16), its custom Typst as `custom.typ`, imported after the theme so that its definitions win, and the files the theme names under their own paths (as bytes); the custom Typst has the same sandbox as the rest: a package import or a file outside the job fails the PDF (SMP-17). Only the look, the theme and the custom Typst are Typst sources; the other named files are bytes. A notice the custom Typst raises with a key Formwork does not know gives one fixed warning, and every Typst warning or error is passed on capped, on one line, in NFKC form without invisible formatting characters or what looks like a warning ID; with custom Typst, each says first that it comes with the profile's custom Typst (SMP-18). A comment is left out (SMP-01), a remote picture is not fetched (SMP-02). Formulas become Typst equations through the same converter as Word equations, and the refused ones stay code (MTH-02). Very deep nesting fails the PDF (SMP-10).
- **Finding the engines.** Word: the Word app on macOS (scripted with JXA through `osascript`), Word through COM on Windows. LibreOffice: `soffice` on `PATH`, the default install folder of each OS, or `$SOFFICE`.
- **macOS.** Word is sandboxed, and other apps cannot write in its container. Formwork copies the DOCX into `word-export` in the Formwork folder, the same folder every time and empty between exports; Word opens it there and saves the PDF next to it, and Formwork moves the PDF to its output. The first export shows two prompts: macOS asks whether the calling app (Terminal, Formwork…) may control Word, and Word asks for access to `word-export` ("Grant File Access"), once. A refusal is an error that says where to allow it; a timeout says Word may be waiting for that access.
- **Limits.** One conversion at a time per engine. Each run has a timeout (120 s), after which the engine is stopped and the conversion fails. Word engine runs never leave a document open or a Word dialog waiting. A Word that Formwork started is quit after the export, whether it worked or failed, unless it has other documents open; Formwork never closes a document it did not open.
- **Messages.** Every engine failure is a catalog message in English and French (§14). What a library, the OS or an engine reported (YAML, zip, I/O, the engine's output) stays as it is: it is the technical detail, which the app shows apart, under "Détail technique", never inside a French sentence. A file failure, in any command and in the CLI and MCP too, is first said by its kind: not found, access denied, disk full, file in use.
- **Profile previews (V3).** The sample document of a variant (§6.1) is exported with the same engines, locks, time limit and Word folder, the engine chosen by the caller, else the variant's `pdf_engine` option, else `auto`. Its first 4 pages become PNG images through `hayro`, with no program or library to install. The work files go to a temporary folder, removed afterwards.
- PDF is out of the 2 s speed target (§15).

## 12. CLI

```
formwork convert <file> [-o <out>] [--to docx|md|pdf|html[,…]] [--pdf-engine auto|word|libreoffice|theme]
                       [--profile <id> | --theme <id>]
                       [--lang <lang>] [--set key=value]... [--allow-missing] [--write-back]
                       [--typography on|off] [--layout on|off]
                       [--force | --on-existing fail|replace|keep-both] [--json]
formwork info <file> [--json]                 # summary and language of a .md or .docx file
formwork check <file.md>                      # lint against PITFALLS, no output file
formwork inspect <template.docx>              # detected fields, as proposed profile.yaml,
                                              # and the layout report as comments
formwork version bump <file.md> -m "<changes>" [--major] [--author <name>]
formwork new <file.md> --profile <id> [--lang <lang>] [--force]   # Markdown starter (§6.2)
formwork profile list [--organization <org>] [--kind <kind>] [--lang <lang>] [--part word|theme]
formwork profile show <id> [--suggestions] [--layout-report] | places <id> [--lang <lang>]
formwork profile new --from <template> | --theme <id> [--id <id>] [--name <name>]
                     [--organization <org>] [--kind <kind>] [--lang <lang>[,…]] [--force]
formwork profile theme set <id> [<base>] [--look <theme.yaml>] | remove <id>
formwork profile theme export <id> [-o <folder>] [--force]
formwork profile save <id> --mapping <profile.yaml> [--lang <lang>]
formwork profile variant add <id> --lang <lang> [--copy <lang>] [--template <file> | --no-template]
formwork profile variant remove <id> --lang <lang> | default <id> --lang <lang>
formwork profile template replace <id> <file> [--lang <lang>] [--dry-run]
formwork profile template check|accept|restore <id> [--lang <lang>]
formwork profile template bake <id> [--lang <lang>] [--dry-run] [-o <fixed.docx> [--force]]
                              [--align-language <style>]...
formwork profile export <id>... | --all [-o <file>] [--force]
formwork profile import <file> [--force | --keep-both | --skip-existing]
formwork profile remove <id> | --all --yes
formwork profile preview <id> [--lang <lang>] [--pdf-engine <engine>] [--part word|theme]
                         [-o <folder>] [--force]
formwork profile dir [--set <path> | --reset]
formwork theme list                           # the built-in themes: id, name, purpose
formwork mcp                                  # start MCP server on stdio
```

- `--to` defaults from the input type: `.md` → docx (pdf for a language without a Word template, 4.1), `.docx` → md. A `--to` equal to the input type fails. V2: `pdf` is accepted from both input types, and `--to docx,pdf` writes both from a Markdown file (§11). `-o` names the document (the DOCX from Markdown, the Markdown from Word) when one is asked for, and the PDF otherwise, else the web page (4.1); the PDF next to a document takes its name with `.pdf`, the web page with `.html`. With a PDF or a web page, the extension of `-o` must match the file it names (`.docx`, `.md`, `.pdf` or `.html`), else the command fails before writing anything.
- **Outputs (4.1, V4-D12).** What a Markdown conversion may write depends on the parts of the variant used (§6.1), checked before anything is written:
  - the default `--to` is `docx` when the variant has a Word template, else `pdf`;
  - `docx` needs a Word template in that variant, else an error naming the profile and the language (PRF-08);
  - `pdf`: one PDF per conversion, from the Word template, or from the theme (§11, "Engine choice");
  - `html`, a web page, needs a theme: the profile's, or a built-in one with `--theme`; a Word-only profile is an error that suggests both;
  - `--theme <id>` converts with a built-in theme (`theme list`) instead of a profile: no Word template, the fields come from the front matter only. `--theme` and `--profile` cannot be given together. Without either, the front matter `formwork: theme` acts as `--theme`; a front matter `profile` that a theme overrides gives a warning (SMP-05). The front matter asks for the theme PDF with `formwork: pdf: theme` (`word`: from the Word template), never with `pdf_engine` (FMT-12);
  - a DOCX input refuses `html` and `--theme`: convert it to Markdown first.
- **Web page (4.1, V4-D11).** `--to html` writes one self-contained `.html` file from Formwork's own writer (`formwork-html`), never from raw HTML:
  - **Content.** Semantic HTML for every element of the model. Headings carry their GitHub slug as `id`, so `#slug` links work (LNK-01…03). Tables are rebuilt from the parsed table, merged cells included (TBL-09). Code is highlighted with CSS classes (`syntect`). Footnotes become endnotes with links back, task lists disabled checkboxes, GitHub alerts `div.alert` with `role="note"`, `<!-- toc -->` (or `toc: true`, or the theme's `toc: { show: always }`) a `nav` down to the theme's TOC depth (3 by default). The document is read as for the theme PDF (fields, `first_h1`, typography, formulas, diagrams): a title block shows the title, the subtitle and the other fields' values, as the theme PDF does; a leading `# Heading` becomes the title (HDG-05). Comments stay HTML comments (SMP-01). Typography applies as for a DOCX (§7.1).
  - **Formulas** become MathML Core, with the preparation and refusals of the other outputs; a refused formula stays code + warning (MTH-02). The MathML's inline styles (`\boxed`, the columns of `aligned` and `cases`) are allowed by the page's policy.
  - **Pictures and diagrams.** Local pictures are `data:` URIs, read as for the theme PDF: an SVG is redrawn self-contained, and never reads a file outside its own folder (IMG-04); a remote one is not fetched: its alt text links to it (SMP-02). Mermaid diagrams are the renderer's SVG, inline, their text as outlines and their ids prefixed per diagram; the DOCX, the theme PDF and the page of one conversion share each drawing; a refused diagram stays code (MER-02).
  - **Safety.** Every text and attribute is escaped; raw HTML keeps only its text (HTM-01); a link that could run code keeps only its text (SMP-11). The page holds no script. Its Content-Security-Policy allows nothing from outside the page: only its own `<style>`, by its hash (`style-src-elem 'sha256-…'`), the `style` attributes of its tables and MathML (`style-src-attr 'unsafe-inline'`), `data:` pictures and fonts, and no `<base>` or form target.
  - **Look.** The CSS of the theme (below, "Built-in themes") over a base CSS, with `fw-*` tokens on `:root` that carry the theme's accent, fonts and size, light and dark (`html: { color_scheme }`: `auto` follows the reader's system; a theme with light colours only stays light, SMP-12). The words the look shows (alert titles, the contents title, the history and memo labels) are the theme outputs' shared ones, so the page and the theme PDF agree. `numbering: true` numbers the headings. The code colours come only with highlighted code. The page works offline. The profile's custom CSS (`custom.css`, theme API 1) comes after the theme's, each `<` written as the CSS escape `\3c ` so that it never leaves the `<style>` element; the page policy makes the reader's browser refuse anything it loads from outside the page (SMP-17).
  - **Fonts.** Only the faces the page shows: the regular text face, and the italic, bold, semibold, code and math faces only when it uses them, each reduced to the characters it shows in that face (`skera`); the text and headings families carry each other's characters and weights, since a theme sets some text in either (a kicker, a table, a caption), as `@font-face` `data:` URIs. Only the `formwork` CLI holds the shipped fonts (`formwork-fonts`): every caller writes the page without its fonts (`formwork-html-writer`) and sends it to the CLI's hidden `render-page` helper, which embeds them and writes the page; the app links no font. A family Formwork does not ship is named first, then the base theme's shipped family stands in (SMP-03). Without a CLI, or when the helper fails, the page names its fonts without carrying them (SMP-07). `html: { fonts: system }` embeds none, needs no helper and gives the smallest file.
  - **Outputs.** The page follows the output-name, existing-file and keep-both rules of §12; it is rendered in memory before anything is written (§11), and written before the PDF: a PDF that fails beside it is a partial result whose `output` is the page (D18).
- **Built-in themes (4.1 S4, V4-D11).** Seven looks, each the same in the PDF and the web page as far as each output allows. A theme is a manifest (`formwork_docx::theme::look`: its design tokens — accent, text, headings, code and math fonts, size, cover, numbering, TOC show and depth, dark colours — and the front matter keys it reads; `organization` falls back on the profile family's), a Typst file over the `fw-*` base (theme API 1, draft) and a CSS file over the base CSS. The tokens reach Typst through the `fw-document` dictionary the writer passes, and the CSS through `:root` variables; no theme holds its own copy of the shared defaults. The `to`, `from` and `abstract` keys may hold lists (names joined with ", ", abstract items as paragraphs); a mapping is left out + warning (SMP-14). Every word a theme shows is in English or French, after the document's `lang`; ISO dates show with month names (`20 November 2026`, `20 novembre 2026`) when Formwork has them for the language.
  - `paper` (default): GitHub's Markdown look. Inter, IBM Plex Mono. Title, subtitle and the values on one line; contents in a box; dark colours.
  - `article`: a LaTeX article. Computer Modern (CMU Serif and CMU Typewriter Text, with Libertinus Math), justified text with indented paragraphs, centred title block with the `abstract`, numbered sections, contents with dot leaders, booktabs tables. Light only.
  - `report`: a cover with an accent band (`organization`, title, subtitle), the `abstract` and the values; then the `history` table and the contents on their own page; serif text, sans headings in the accent colour, numbered; header with the title and version, footer with the organization, status and "Page x of y" counted after the cover. The web page shows the cover as a band. Light only.
  - `memo`: a MEMO header with the `organization`, To (`to`), From (`from`, else the authors), Date (with the version) and Subject (title — subtitle); IBM Plex; no contents unless the theme shows it (`toc: { show: always }`).
  - `spec`: `organization` · Specification above the title, a document control table, the `history`, the contents (the body starts on the next page), headings numbered to 1.1.1 with the number in the margin, gridded tables, line-numbered code, a DRAFT watermark while `status` starts with the word "draft" or "brouillon" (any case), header with the title, version and status.
  - `docs`: online documentation. The web page has a top bar (organization, title, version) and its contents in a sticky sidebar on wide screens; the PDF a coloured top bar on each page and a contents card. Dark code blocks.
  - `handout`: in the spirit of Tufte. A narrow text column and a wide margin that holds the footnotes as numbered sidenotes, the contents and the picture captions, in both outputs. In the PDF, each page's margin is laid out in one pass: items go below one another from where they are called, and what no longer fits continues at the top of the next page; what fits on no page before the end of the body is printed after it + warning (SMP-13), so a note never overlaps another nor vanishes. In the web page, the notes fall inline on a narrow screen, and a footnote with more than paragraphs, or in a table, stays an endnote. Italic headings, full-width diagrams.
  - A picture alone in its paragraph is a figure whose alt text is its caption, numbered in `article`, `report` and `spec`.
  - **Settings each theme honours:** `accent`, `fonts` (a text font set alone also sets the headings of a theme that uses one family), `cover` (the title page; a band in the web page), `toc` (`show`, `depth`), `numbering`, `header` and `footer` (with field tokens: `{date}` shows as in the title block, `{organization}` falls back on the profile's, and a token that is no field nor front matter key gives SMP-15; they replace the theme's own text, page numbers stay), `page`, `html` (`color_scheme`, `fonts`), `logo` and `custom` (4.1 S6). The logo shows at the top of the title block or cover in every theme, and in the running header of the PDF themes that have one (`report`, `spec`, `docs`, `handout`) and the top bar of the `docs` web page; its alt text is the organization, else "Logo". A header or footer set by a language's `theme` override replaces the family's in that language. A setting a theme cannot use is kept and ignored + warning (SMP-12): dark colours for `report` and `article`.
- **Themes (4.1).** `theme list` prints one line per built-in theme: id, name and purpose. `profile new --theme <id>` makes a profile without a Word template, whose theme starts from that built-in theme, with one language per `--lang` (comma separated, default `en`) and the fields title, subtitle, author, date, version and status; it is format 3 (§6.1). `profile theme set` adds the theme part or changes it: `<base>` sets the built-in theme it starts from, `--look` replaces the whole record with a file that holds it, as `profile show` prints the value of `theme:`. `profile theme remove` removes the theme part and the language overrides; it is refused while a language has no Word template. The files the `--look` record names (`logo: theme/logo.svg`) are read from beside it (`<folder>/theme/logo.svg`); one not there keeps the installed file, else SMP-16; a link that stays inside that folder is followed, one that leads out of it is an error. An installed file that only the replaced record named, such as an old logo, is dropped. `profile theme export [-o <folder>]` writes `theme.yaml` (the record, with `custom` set), the profile's `theme/` files and, when the profile has none of its own, commented starters `theme/custom.typ` and `theme/custom.css` (theme API 1); `profile theme set <id> --look <folder>/theme.yaml` reads it back. `profile variant add --no-template` adds a language that the theme alone serves; `profile template replace` on such a language gives it its first Word template: the body location, version table and styles `profile new` inspects, each field the template places under its key, and the others disabled + warning (TPL-20). `profile save` takes the variant `theme` override (header, footer, pdf) among the settings of one variant; `theme: null` removes it, and so does an override that sets nothing (`theme: {}`). A whole family that leaves out the family `theme`, or a variant's override, keeps the installed ones; a family `theme` or an override it gives keeps the installed keys this Formwork does not know (SMP-04), so a front end that drops them, such as the app, never loses them. `profile preview --part theme [--lang] [-o <folder>]` renders the theme's first pages of a sample (every enabled field filled) to PNG through the theme helper, in a few tens of milliseconds, and keeps them in `cache/previews/<id>/theme/<lang>/<key>/` of the Formwork folder, the key from the profile hash, the language and the Formwork version, never in the package; the same call finds them there, with the warnings of their render. `-o` copies them as `<id>-<lang>-theme-<n>.png`.
- **Profile names.** `profile new` takes the name from `--name`, else from the template file name. Replacing the built-in `default` without `--name` keeps the name `Default` (V2).
- **Profile families (V3).** `profile list` prints one line per profile: id, name, organization, kind (`-` when unset), the languages of its variants and, since 4.1, its parts (`word`, `theme` or `word+theme`), tab separated. `--organization`, `--kind` (both ignoring case), `--lang` (a variant in that language) and `--part` (holds Word templates, or a theme) narrow the list; `--json` gives each family with its variants and `parts`. `profile show` prints the family and its variants as YAML. `profile new` makes a family of one variant: `--organization` and `--kind` set the family fields, `--lang` the variant language, else the template's (§6.1).
- **Templates without styles** (no `styles.xml` part) get a styles part made of the Formwork defaults, with a warning (V2): at `profile new`, when a profile is saved with a mapping (MCP `save_profile`, a new profile or "Replace template" in the app) and at conversion. In V1 the conversion failed.
- **Profile previews (V3).** `profile preview` renders the preview images of a variant (`--lang`, else the default one) and stores them in the profile (§6.1). It prints the image files, one per line: the app's cached copies, or with `-o` copies in that folder named `<id>-<lang>-<n>.png`. With `-o`, every name up to the fourth image is checked before the render: an existing file needs `--force`, else nothing is rendered or stored. `--json` gives `lang`, `pages`, `engine`, `date`, `hash` (of the profile rendered) and `files`.
- `profile remove <id>` deletes an installed profile. Removing `default` brings back the built-in one; the built-in itself cannot be removed (V2). `--all --yes` deletes every installed profile; the built-in `default` stays (V3).
- **Editing a profile (V3).** `profile variant add|remove|default` manage the variants (§6.1) and print the profile as `profile list` does. `profile places` prints one line per template place (§10): target, kind, part, label and the fields using it, tab separated, `-` when none. `profile show --suggestions` adds `suggestions`, the suggested fields of each variant. `profile template replace` gives a variant a new template and prints the report as YAML (`found`, `lost`, `new`), then its check (§10): one line per problem with its fix, and, unless `--dry-run`, how to keep the new template or go back; `--dry-run` saves nothing. `profile template check` checks a variant's template again, with the fields a pending replace matched; `accept` keeps the new template and deletes the previous one; `restore` goes back to the previous one (with `--json`, it prints the profile) (4.1, TPL-23); both fail when no replace of that variant is pending. `profile template bake` (4.1) bakes the variant's layout rules into its template (§10) and prints the template changes, the rules that leave and that stay in the profile with why, and the styles in another language; `--dry-run` changes nothing, `-o` writes the fixed template to a file and installs nothing, and each `--align-language` names a style to align. `profile save` saves an edited `profile.yaml` over an installed profile and keeps its templates: a whole family, as `profile show` prints it (each of its variants must be installed; a variant it leaves out stays as it is, and only `profile variant remove` removes one), or the settings of one variant (`body`, `fields`, `version_table`, `styles`, `options`, `typography`, `layout`, `page_numbers`), saved to `--lang`, else the default variant. The settings need only the parts that change: a part they leave out keeps its installed value, so `typography:` with its rules alone changes only the typography, and `layout:` alone only the layout. A part is saved whole: `layout:` with one rule leaves the variant with that rule only. `version_table: null` removes the version table; any other part set to null or left empty (`fields:`) keeps its installed value, while an empty map (`fields: {}`) clears it. A file that sets no part is an error. They need no `id`, `name` or `template`, and change only that variant: family keys in them (`id`, `name`, `output_name`…) and `template` are ignored, so a format 1 file can be saved as it is. MCP `save_profile` reads its mapping by the same rule. The id stays the one given.
- **Bundles (V3).** A `.formwork-profiles` file is a zip of `.formwork-profile` packages, stored as they are. `profile export` writes one profile to a package and several (or `--all`, every installed profile; it fails when none is installed) to a bundle, also when `-o` ends in `.formwork-profiles`; the default file is `<id>.formwork-profile`, else `profiles.formwork-profiles`. `profile import` takes a package or a bundle and keeps each profile's `modified`. When a profile with the same id is installed, nothing is imported and the error names those ids and the flags, unless a flag decides for all of them; the new profiles of the file are always imported. `--force` replaces, `--keep-both` imports it as `<id>-2` (`-3`…) named `<name> (2)`, `--skip-existing` skips it. It prints the ids installed. The app and MCP choose per profile, and see both modification dates first.
- **Profile.** `--profile`, else the Markdown front matter `profile`, else the profile id embedded in the DOCX, else `default`. A DOCX whose profile is not installed is read with `default` + warning (WRD-09).
- **Variant (V3).** `--lang`, else the document's language, else the profile's `default_lang` (§6.1). The JSON result names the variant used in `lang`.
- **Output.** Next to the input by default. A DOCX is named by the profile `output_name` (`{key}` filled from the front matter and `--set`), else after the input. A pattern key without a value falls back to the input name + warning (PRF-02). Markdown is named after the input.
- **Clean names (V3 D16).** A name built from `output_name` is cleaned: accents are removed (as in keys, §10), runs of spaces become one `_`, and characters other than letters, digits, `-`, `_` and `.` are dropped, as are dots at the ends (`Évaluation : coût-V1.2` → `Evaluation_cout-V1.2`). The option `clean_file_names: false` (profile, or document `formwork:`) keeps the earlier rule: characters invalid in file names become `_`. A cleaned name that comes out empty (`« ? » !`), or without any letter or digit, falls back to the input name + warning (PRF-02); so does a name with a value that has no letter or digit once cleaned, so `{title}-V{version}` never gives `-V`. A name taken from the input file is never changed. `output_name_preview` in `formwork-ops` gives the app the name for given values.
- **Existing outputs (V3 D17).** `--on-existing` decides for every output of the conversion, checked before anything is written: `fail` (default; the error names the file and both options), `replace`, or `keep-both`, which adds the first suffix `_2`, `_3`… under which the document, the PDF and the review file are all free, so they keep one base name (`report_2.md`, `report_2.pdf`, `report_2.review.md`). `--force` is the older spelling of `replace`. The input file is never an output: with `replace` it is an error, with `keep-both` the name moves on. An existing image with different content is never replaced (§9).
- **`info` (V3).** Prints what a `.md` or `.docx` file says about itself, without converting it: title, author, date, version, profile, language and every front matter key with a text (`--json`: `fields`). It reads the front matter of a Markdown file, the metadata embedded in a Formwork DOCX, or the title and author properties of a plain Word file. The language comes, in order, from the front matter `lang`, the variant a DOCX records, its embedded front matter `lang`, the default proofing language of a plain Word file, else a guess from the text (offline, `whatlang`) among English, French, German, Spanish, Italian, Dutch and Portuguese, only for a text of 20 words or more and a reliable guess. The result names the source (`front_matter`, `variant`, `proofing`, `guess`), so a guess shows as one.
- **Layout (V4).** `--layout off` skips the layout rules of the variant (§6.1) for one conversion, the table width included, as `enabled: false` does; the default `on` applies them, so tables fit their content from 4.0. The detection report (§10) is printed by `inspect`, for the template with the proposed profile, and by `profile show --layout-report`, for each variant. As text it follows the YAML as comments, so the output stays a `profile.yaml` that `profile save` and `profile new` take: one line per rule, named by its `layout` key (and `options.page_break_after_toc`, and `page_numbers`), with its state (`on`, `off`, `mixed`, `unset`; `content` or `page` for the table width; the table rules marked as hints), its sources, the TOC depth, then each paragraph outside the body that a heading rule reaches (LAY-02). With `--json` it is `layout_report`: the report of §10 for `inspect`, a map by language in the variant order for `profile show`. A variant whose template cannot be prepared has no report: its line reads `# Layout of the <lang> variant: <error>`, in JSON its report is `null` and `layout_errors` gives its error by language, and the command still succeeds.
- **`new` (4.0.4).** Writes the Markdown starter of the variant `--lang` (else the default one) of the profile `--profile` to a `.md` file (§6.2) and prints its path; an existing file needs `--force`.
- `--write-back` writes the `--set` values into the Markdown front matter (§6.2). The body is kept byte for byte.
- DOCX → MD also writes `<name>.review.md` when the DOCX has comments or tracked changes (§6.4).
- **PDF result (V2).** The plain output lists each path, and the PDF line ends with its engine, e.g. `report.pdf (libreoffice)`. In JSON, the `convert` value keeps `output` (the DOCX or Markdown file; the PDF when only a PDF is asked for, else the web page) and gains `pdf` (its path) and `pdf_engine` (`word`, `libreoffice` or, 4.1, `theme`) only when a PDF is written (4.1: beside `pdf_error`, `pdf_engine` names the engine the failed PDF was asked of, `word`, `libreoffice`, `auto` or `theme`, so a retry keeps its source), `html` (4.1) only when a web page is written, and `theme` (4.1) with an empty `profile` when a built-in theme is used, so results without them are unchanged. The existing-file check applies to every output and runs before anything is written. A failed PDF export next to a written document is a partial result (§11): the command prints the written path, then the PDF error on stderr, and exits with `1`; with `--json`, the value has both `output` and `pdf_error`.
- `--json` prints the result and warnings as JSON (`{"value": …, "warnings": […]}`, or `{"error": …}`). Otherwise warnings go to stderr as `ID: message`.
- Exit codes: `0` ok · `1` error · `2` ok with warnings.
- **Formwork folder.** `$FORMWORK_HOME` when set, else the OS config folder for Formwork (macOS `~/Library/Application Support/Formwork`, Linux `~/.config/formwork`, Windows `%APPDATA%\Formwork\config`). It holds `config.json`, the settings shared by the CLI, the MCP server and the app (V3), and `cache/`, files Formwork can make again, such as the preview images the app shows (§6.1).
- **Profile store.** Installed profiles live in the folder named by `profiles_dir` in `config.json` (V3), else in `profiles/` of the Formwork folder. `FORMWORK_HOME` moves the whole Formwork folder, `config.json` included. A folder set in `config.json` that cannot be reached is an error naming it; Formwork never falls back to the default folder. `profile dir` prints the folder in use; `--set <path>` uses another folder as it is (created when missing; a folder that cannot be created or written is an error naming it, and nothing changes), `--reset` goes back to the default. The app can also copy or move the profiles to the new folder: a moved file is deleted only after every copy was read back, and when both folders hold a profile id, nothing changes until the user decides. `profile new` and `profile import` refuse to replace an installed profile with the same id unless `--force` is set. The built-in `default` can always be overridden.

The CLI, the MCP server and the app share one library of file operations (`formwork-ops`), so they pick profiles, name outputs and refuse overwrites the same way.

## 13. MCP server

`formwork mcp` runs an MCP server on stdio (`rmcp`), named `formwork` with the crate version. Each tool calls `formwork-ops`, like the CLI. Results are JSON (text and structured content) with a `warnings` list of `{id, message, location?, key, args}`: `message` is in English, and `key` and `args` name the catalog message (V2, §14). Errors are tool errors carrying the ops message; an existing output or profile adds a hint to set `force`.

| Tool | Arguments | Does |
|---|---|---|
| `convert_markdown` | `path`, `profile?`, `theme?`, `lang?`, `values?`, `output?`, `allow_missing?`, `force?`, `on_existing?`, `formats?`, `pdf_engine?`, `pdf?`, `typography?`, `layout?` | MD → DOCX of a `.md` file; returns `output`, `profile`, `lang` (the variant used, V3) + warnings (V2: also `pdf` and `pdf_engine`; V3: `pdf_error`). `values` are embedded in the DOCX, not written to the Markdown |
| `convert_docx` | `path`, `profile?`, `lang?`, `output?`, `force?`, `on_existing?`, `formats?`, `pdf_engine?` | DOCX → MD of a `.docx` file; returns `output`, `images`, `profile`, `lang` + warnings |
| `document_info` (V3) | `path` | Same as CLI `info`: the summary and language of a `.md` or `.docx` file, without converting it |
| `check_markdown` | `path` or `markdown` | Lint a file or string, returns warnings. Formulas are read as the conversion reads them: off when the front matter `formwork: math` or, when it does not say, the variant of the document's profile sets `math: false` (V4, MTH-01), as CLI `check` does. Mermaid diagrams are drawn, following `mermaid` the same way, and each one that would stay code is reported (V4, MER-02) |
| `list_profiles` | `organization?`, `kind?`, `lang?`, `part?` | The profile families with their variants and fields (label, target, required, disabled, format…), narrowed like `profile list`, and `dir`, the profile folder in use (V3) |
| `get_profile` | `id` | One profile family: id, name, organization, kind, output name, default language, `modified`, and its variants; and `suggestions`, the suggested fields of each variant (V3), and `layout_report`, the layout report of each variant (V4, §10) |
| `inspect_template` | `path` | Detected fields of a template: the proposed `profile`, and `layout_report`, the layout report of the template with that profile (V4, §10) |
| `save_profile` | `template?`, `id`, `name?`, `mapping?`, `organization?`, `kind?`, `lang?`, `force?`, `theme?` | With `template`: install a profile from a template + mapping (a format 1 profile in JSON, without `id`, `name` or `template`) as a family of one variant, in `lang`, else the template's language; without `mapping`, the inspect proposal; `name` defaults to the id. An installed profile with the same id is replaced only with `force`. Without `template` (V3): save `mapping` over the installed profile `id`, by the rule of CLI `profile save`: the settings of one variant (to `lang`, else the default one; they change only that variant, and `name` is then an error) or a whole family with `variants` (named `name`, else its own name). Returns the family |
| `bump_version` | `path`, `changes`, `major?`, `author?` | Same as CLI `version bump`; returns the new `version` + warnings |
| `document_starter` (4.0.4) | `profile`, `lang?`, `path?`, `force?` | The Markdown starter of a profile variant (§6.2) as `markdown` + warnings; with an absolute `path`, also writes it there (an existing file only with `force`) and returns `path` |
| `remove_profile` (V2) | `id` | Same as CLI `profile remove` |
| `add_variant` (V3) | `id`, `lang`, `copy_from?`, `template?`, `no_template?` | Same as CLI `profile variant add`; returns the `profile` + warnings |
| `remove_variant` (V3) | `id`, `lang` | Same as CLI `profile variant remove`; returns the `profile` + warnings (PRF-04) |
| `template_places` (V3) | `id?`, `lang?`, `path?` | The `places` of an installed variant's template, each with `used_by`, or of the template file `path` (§10) |
| `replace_template` (V3) | `id`, `template`, `lang?`, `dry_run?` | Same as CLI `profile template replace`; returns `found`, `lost`, `new` and, for a language that had no Word template, `disabled` (the fields its first template has no place for, also in a dry run), and `check`, the check of the new template (4.1, as `check_template`) + warnings |
| `check_template` (4.1) | `id`, `lang?` | Same as CLI `profile template check` (§10, TPL-23): returns `problems` (each a warning with its `fix`, `{kind: field, key}` or `{kind: body_start}`, when the app has one), `matched` (the fields a pending replace matched at the same position), `preview` and `pending` |
| `accept_template` (4.1), `restore_template` (4.1) | `id`, `lang?` | Same as CLI `profile template accept` and `restore`: keep the new template of a pending replace, or go back to the previous one (`restore_template` returns the `profile`). Without a pending replace, a tool error |
| `bake_template` (4.1) | `id`, `lang?`, `dry_run?`, `output?`, `force?`, `align_language?` | Same as CLI `profile template bake` (§10): returns `changes`, `removed`, `kept` (each `rule` with its `reason`), `languages` (each with `inherited` and `kept` styles), the variant's `layout` and `page_numbers` after the bake, `fields` (the replace report once installed, else `null`) and `output` + warnings |
| `export_profiles` (V3) | `ids?`, `output`, `force?` | Same as CLI `profile export`; without `ids`, every installed profile. Returns the `ids` written |
| `import_profiles` (V3) | `path`, `choices?`, `dry_run?` | Installs a package or bundle; `choices` gives `replace`, `keep_both` or `skip` per installed id, and a conflict without one is not imported. Returns `profiles`, each with `id`, `installed_as` and `outcome` (`added`, `replaced`, `kept_both`, `skipped`, `conflict`). With `dry_run`, lists the profiles of the file instead: id, name, organization, kind, languages, `modified`, `status` (`new` or `installed`) and `installed_modified`. A package that needs a newer Formwork is left out of that list; the real import warns about it (PRF-06) |
| `render_profile_preview` (V3) | `id`, `lang?`, `pdf_engine?`, `part?` | Same as CLI `profile preview` without `-o`; returns `lang`, `pages`, `engine`, `date`, `hash`, `files` (the image paths) + warnings |

V2 changes to the V1 tools:
- `convert_markdown` takes `formats?` (`["docx"]` by default, or `["pdf"]`, or `["docx", "pdf"]`) and `pdf_engine?` (`auto`, `word`, `libreoffice`), and returns every output written: `output` (the DOCX, or the PDF when only a PDF is asked for) and, with a PDF, `pdf` and `pdf_engine`.
- `convert_docx` takes `formats?` (`["md"]` by default, or `["pdf"]`, or `["md", "pdf"]`) and `pdf_engine?`, and returns the same fields, with the `images` and the `review` file when one is written.

V3 changes: profiles are families of language variants (§6.1). `list_profiles` and `get_profile` return the families; `save_profile` with a template still takes a format 1 mapping, saved as the family's only variant; the convert tools take `lang?` and return `lang`. They also take `on_existing?` (`fail`, `replace`, `keep_both`, §12; `force` stays as `replace`, and giving both is a tool error, as `--force` with `--on-existing` is in the CLI). A failed PDF export next to a written document is no tool error: the result has the document in `output` and the failure in `pdf_error` (`key`, `args`, `message`, `detail`, §11), so the agent knows the document exists. An existing output adds a hint to set `force` or `on_existing`. The editor operations (variants, template places, replacing a template, bundles, saving an edited mapping) have the tools above. `convert_markdown` also takes `typography?` (`false` skips the typography of §7.1).

V4 changes: `convert_markdown` takes `layout?` (`false` skips the layout rules of §6.1 for one conversion, the table width included, as CLI `--layout off`). `get_profile` and `inspect_template` return `layout_report` (§10, as JSON: per rule a `state` and its `sources`, `toc_levels`, `page_break_after_toc`, `outside_body`; `table_width` and `split_rows` are hints from the sample tables). A variant whose template cannot be prepared has a `null` report and its error in `layout_errors`, so `get_profile` still returns the profile. The `mapping` of `save_profile` takes a `layout` part, saved whole, by the rule of `profile save`. No tool is added. The guide has a "Layout" section; its test checks it against the keys of the `layout` record. 4.1: the report has `page_numbers` (§10), and the `mapping` of `save_profile` takes a `page_numbers` part.

4.1 changes (V4-D12, model B): new arguments only, and `bake_template` (L5), the 18th tool; then `check_template`, `accept_template` and `restore_template` (TPL-23), the 20th to 22nd, and `check` in the result of `replace_template`. `convert_markdown` makes the theme PDF and the web page; `render_profile_preview` with `part: theme` renders the theme previews.
- `convert_markdown`: `formats` accepts `html` (a web page), and without `formats` the default is `["docx"]`, or `["pdf"]` for a language without a Word template; `pdf?` (`word` or `theme`) picks the part that makes the PDF, as the front matter `formwork: pdf` does (not `theme` with `pdf_engine`; `pdf_engine` never takes `theme`); `theme?` names a built-in theme to convert with instead of a profile (not with `profile`). The rules of CLI `convert` apply (§12, "Outputs"). The result has `html` when a web page is written, `pdf_engine` may be `theme`, and `theme` (with an empty `profile`) names a built-in theme used.
- `convert_docx`: `formats` with `html` is a tool error, and a DOCX whose front matter asks for the theme PDF a PDF failure, that say to convert to Markdown first.
- `list_profiles`: `part?` (`word` or `theme`) keeps the profiles that hold that part; each profile has `parts` (`word`, `theme` or `word+theme`) and its `theme`. `get_profile` returns the same, with each variant's `theme` override.
- `save_profile`: `theme?` is a built-in theme id, from which the theme part starts, a whole theme record (§6.1), or the absolute path of a `.yaml` or `.yml` theme file whose named files are read from beside it, as `profile theme set --look` reads them (a relative path, another extension, or a file that is no theme record is a tool error that gives the line, never the file's text), which adds or changes the theme of `id`; `null` removes it, refused while a language has no Word template. Without `template` and `mapping`, and with no profile `id` installed, it creates a profile with that theme and no Word template, in `lang` (default `en`), named `name`, with `organization` and `kind`. The settings of one variant in `mapping` may hold its `theme` override, whose unknown keys stay (SMP-04). With both `mapping` and `theme`, everything is checked first and the profile is saved once: a failure leaves it unchanged.
- `add_variant`: `no_template?` adds a language that the theme alone serves (not with `template`).
- `render_profile_preview`: `part?`, `word` by default; `theme` renders the theme previews (§12, `profile preview --part theme`), not with `pdf_engine`.
- `import_profiles` with `dry_run`: each profile has `parts`, and `custom_theme: true` when its theme carries custom Typst or CSS; so does each profile of the import result. A package of a later format than 3 is left out, as format 3 was by 4.0.

Server instructions point to the resource `formwork://guide`: a short Markdown guide for agents covering supported syntax, markers (`<!-- pagebreak -->`, `<!-- toc -->`), front matter keys, and what to avoid. It lives in `crates/cli/src/mcp/guide.md`; a test checks it against the reserved keys and `formwork:` options of `formwork-core`.

All paths are local and must be absolute: a relative path is a tool error asking for an absolute one. Tools read and write only the paths they are given, and the files those reference (images next to the Markdown).

## 14. Desktop app

| Screen | Content |
|---|---|
| **Convert** | Home page (drop zone, recent conversions, pinned folders) · drop or choose a `.md` or `.docx` → profile picker → work screen: file, profile and language, fields (prefilled, missing required fields highlighted), outputs (Word, PDF, Page web, MD) with their exact names → convert → result with warnings |
| **Profiles** | List grouped by organization or kind, filtered by outputs · preview · editor (General, Fields, Typography, Layout, Appearance) · new from a company template, the blank one or a theme · languages with their Word templates · import / export |
| **Settings** | Appearance (theme, interface size, UI language) · Home (start view, folder column, recent files, history, pinned folders) · Conversion (default profile, formats, output folder, existing file, after the conversion) · Advanced (PDF engine, profile folder, all profiles, version, settings file) · Command line and AI (the CLI and the MCP server, ready-to-copy agent setups) |

The look is described under "V3 look" below. The UI is in English and French and follows the OS language, else English.

**V1** ships the Convert screen and profile import:
- **File.** Drop a `.md` or `.docx` on the window, or pick it with a dialog. Other files are refused with a message.
- **Profile.** The installed profiles and `default`, preselected like the CLI (§12). A Word input can keep the profile embedded in the file. "Import a profile…" installs a `.formwork-profile` file, and asks before replacing an installed profile.
- **Fields** (Markdown input). The profile fields, prefilled from the front matter. Convert stays disabled while a required field is empty, unless the user allows missing fields. The values are written back to the front matter (toggle, on by default).
- **Output.** DOCX for Markdown, Markdown for DOCX, next to the input by default (§12), or a path picked with a save dialog. The window shows the exact file name the conversion will write, and the save dialog starts from it. An existing file is replaced only after the user confirms.
- **Errors.** An existing output or profile, and a request that cannot run, are explained in the UI language. Engine messages and warnings stay in English with their ID.
- **Result.** The output path with "Open" and "Show in folder" (limited to the input and the outputs of the last conversion; V3 adds the history and pinned folders), and the warnings as `ID: message`.

**V2** adds the Profiles and Settings screens, PDF, and French engine messages, in the look of the Convert screen. The visual design comes later (§4).
- **Convert.** The outputs are check boxes: DOCX and PDF for a Markdown file, Markdown and PDF for a Word file. The result lists every output, and the review file when there is one.
- **Profiles.** The installed profiles and the built-in `default`, each with its name, id and field count.
  - New from the blank template, or from a company template: inspect, then the mapping screen.
  - The mapping screen lists the detected fields: key, target, required / optional / disabled, format, default. The user edits them and saves the profile. The same screen edits an installed profile.
  - Open the template in Word, export to a `.formwork-profile` file, import, and remove (after a confirmation).
- **Settings**, stored in `settings.json` in the Formwork config folder (§12). They apply to the app only, and the CLI and MCP never read them:
  - default profile, used when the document names none;
  - PDF engine (`auto`, Word, LibreOffice), with the engines found on this computer;
  - default output folder: next to the input, or a chosen folder where the outputs keep the names (and warnings) of §12; a path picked with the save dialog still wins;
  - UI language: system, English or French.
- **French engine messages.** Each warning and engine error has a message per language, chosen by its ID, with the same values filled in. The app shows them in the UI language, with the ID. The CLI and MCP stay in English.

**V3 look** (the "Mosaïque" design, `docs/work/V3.md` D24, D25):
- **Themes.** Automatic, Light, Dark and OLED. Automatic follows the OS and uses the dark theme chosen in "Dark theme in automatic mode" (Dark or OLED). The native window, its title bar and the logo follow the app theme. Pictures of documents stay white paper in every theme, slightly dimmed in the dark ones.
- **Fonts.** Avenir Next on macOS when present, else Nunito Sans; IBM Plex Mono for paths, keys and extensions. Nunito Sans and IBM Plex Mono ship with the app (WOFF2, SIL OFL 1.1, licence in `OFL.txt`). Nothing is loaded from the Internet.
- **Window.** About 1200 × 680 at first, at least 900 × 600. On macOS the window buttons sit in the app's top bar, which moves the window; Windows and Linux keep the native title bar. The window shows once its theme and interface size are applied.
- **Interface size.** Small 90 %, Normal 100 %, Large 110 % and Very large 120 %, through the webview zoom. `⌘+`, `⌘−` and `⌘0` (Ctrl on Windows and Linux) change it, and on macOS the View menu too. It is saved with the other settings.
- **Layout.** Cards on a stage background. The layout adapts to the width of the window at 1100, 1440, 1800 and 2400 CSS pixels (media queries, so the tiers follow the interface size); the text never grows with the window.
- **Dialogs and messages.** Confirmations and windows are drawn by the app, not the OS; messages (toasts) show one at a time at the bottom right. Lists are custom drop-downs, usable with the keyboard and screen readers. A file chosen in the system save dialog (the exports) is replaced after that dialog's own question; the app does not ask again.
- **French texts.** "de" before a name that starts with a vowel or a mute h elides to "d’" ("les profils d’Acme"). Texts never put "le" or "de" before a date, a number or a phrase that would elide.
- **Settings file.** `theme` (`auto`, `light`, `dark`, `oled`), `dark_variant` (`dark`, `oled`) and `ui_scale` (90, 100, 110, 120) join `settings.json`; a file written by 2.0 gets their defaults (`auto`, `dark`, 100).
- **Local images.** The window may show images from the Formwork folder only (asset protocol); the content security policy allows nothing wider. The only frame it may show is a theme web page of the Formwork folder (`frame-src` asset protocol, 4.1). The asset scope is `cache/previews/` and `cache/theme-files/`.

**V3 Profiles** (`docs/work/V3.md` D4–D11, D13–D15):
- **List.** Profile cards with the cover (the first preview image of the default language), name, organization · kind and languages, grouped by organization or by kind; profiles without one come last ("Sans organisation"). A search on name, organization and kind, and a language filter with the number of profiles per language. The search, the grouping, the language filter, the folded groups and the scroll position stay for the session, across a visit to the editor and the other tabs. On hover or keyboard focus: Preview (the pages in large, per language), Edit, Export…. A profile file dropped on the tab is imported.
- **Import.** The same window wherever a profile file is imported (Profiles, Convert, Settings): a `.formwork-profile` or `.formwork-profiles` file lists its profiles, new or already present with both modification dates; a present one is replaced, kept both (the default, under `<id>-2`) or skipped.
- **Editor.** A header (back, path, Cancel, Save), the General, Fields, Typography and Layout (V4) sections, and the template preview of the language shown (pages, thumbnails, Open in Word, which opens a copy of the template from `cache/templates/` in the Formwork folder). Name, organization, kind (suggested from the values in use), output file name pattern with its live example (clean names applied), default language, fields, typography, the formulas and Mermaid diagrams switches, layout and a bake into the template (4.1) are a draft until Save; leaving with changes lists them and asks. Adding or removing a language and replacing a template change the installed profile at once: a new language copies the language shown, a replaced template shows the fields found, lost (disabled) and new (suggested) before it is applied. After a replace, a panel above the section shows its check (§10, 4.1): each problem with its ID and a button to its fix ("Replacer le champ" opens the field in Fields, "Changer le début du corps" the body start in General), the fields matched at the same position with Undo, then "Garder le nouveau modèle" and "Revenir au modèle précédent". The user may leave first: the next visit of the editor shows the pending check again, with both choices, and the matches without Undo. Saving a fix checks the template again. The General section lists, for each language with a Word template, where the body starts (at the body marker, after the table of contents, at the first Heading 1, in place of the whole template), a draft until Save.
- **Fields.** Label and Markdown key (made from the label for a new field), the place picked among the template's places of a kind (Word input box, document property, template text, check boxes) with the fields already using each, the state, a date format (presets, or a custom one typed with French letters JJ, J, MM, MMM, MMMM, AA, AAAA, JJJJ and stored in LDML) or the first version's format, the default used when the document has no value (for a date: the conversion day, the file's day, a fixed value or none), and the allowed values of check boxes. Suggested fields join the list as optional.
- **Free-text dates (4.0.4).** The date format list of a field ends with "Free text" ("Texte libre") and its hint "no date formatting" ("pas de mise en forme"), which stores `format: ""` (§6.2) and keeps the field a date field in the editor. Such a field offers no date default, and for a field of `date` a note says that Formwork 4.0.3 and earlier show it empty.
- **New Markdown document (4.0.4).** "New Markdown document" ("Nouveau document Markdown") writes the Markdown starter (§6.2) of an installed profile: on the Convert home page, next to "Choose a file", which opens the profile picker ("starter" mode: a card picks its default language, a language under it that one); in the editor's General section, under the languages, for a chosen language (the saved profile, not the draft); and in the Profile card of the Convert work screen, for the profile and language in use. A save dialog asks where (`<id>-<lang>.md`, in the pinned folder shown or the open file's folder when there is one), a message names the file and offers "Show in folder".
- **Typography.** The rules of the language shown, each at its language default until set; a sample sentence shows the engine's result. A last row, "Formulas" (V4), switches the variant's `math` option ("Write `$…$` as Word equations"): off writes `math: false`, on removes the option, the default. A row after it, "Mermaid diagrams" (V4), switches the `mermaid` option ("Draw mermaid code blocks as pictures") the same way. They sit here because, like the rules, they change how the body text of that language is written; the summary of unsaved changes names each.
- **Layout (V4).** The layout rules of the language shown (§6.1), each "As the template" until set: table width ("Fit to content", the default, or "Full width", with a note that LibreOffice follows an estimate), rows split across pages, page break before headings ("Yes" checks the levels 1–6, starting from those the template already breaks before), keep with next and widow control (As the template · Yes · No), the TOC levels (as the template, or 1 to 9), and the page break after the TOC (`options.page_break_after_toc`). Each row shows what the template already does, from the layout report (§10), with the style named as Word shows it in the UI language (`heading 1` is "Titre 1" in French). A choice equal to the template's setting is marked "no effect" and stays usable; the table rules never are, since the sample tables never reach the tables Formwork writes. A heading page break rule that reaches a paragraph outside the body, such as a cover title, warns under its row (LAY-02): a level "Yes" checks, or a template break that "Yes" or "No" removes. A switch at the top, "Apply these rules", maps `enabled`: off, the rows keep their values but are disabled under a note, and none is marked "no effect"; the page break after the TOC, an option, stays usable. A "Page numbers" group (4.1, "Numéros de page") sets `page_numbers`: whether the pages show a number (As the template · Yes · No), and, unless No, its format (the three formats as they read in the variant's language) and its position, each "As the template" until set. Each shows the template's value as "Template: …" ("Modèle : …"), a choice equal to it is marked "no effect", a custom text and a number that shares its line are explained in one line, and "Yes" on a template without a number says what it adds. The group is under "Apply these rules". "Bake into the template…" (4.1, "Intégrer au modèle…", L5) opens a window from the dry run of the bake (§10) of the rules as edited: each rule it writes into the template or removes from the profile, with its template changes, has a box, ticked; the rules that stay in the profile are listed with why; the dry run's warnings show under their row (LAY-06 to LAY-08 under the page numbers), and the page break row repeats the cover note (LAY-02); the styles in another language each have a box, left empty, with the styles that follow them and those that keep their language (V4-D4). Reopened before Save, the window starts from the pending bake: its rules and its ticked styles, and confirming again replaces it with the merged one. Replacing the template or removing the language drops a pending bake, with a message; with a replaced template, the variant gets back the rules the bake had taken out. With the rules turned off (`enabled: false`), the window bakes no rule and offers only the languages, without its introduction, and the rules stay off; turning the rules off drops a pending bake, with a message, and the variant gets back the rules it had taken out. "Save a copy of the current template" (on by default) asks where to save it before the bake is taken; the bake is then a draft, made at Save before the profile is saved, and the variant's rules show what it leaves in the profile (an unticked rule stays as edited). "Export the fixed template…" writes the baked template to a file at once and changes nothing else. The rail shows a short label ("Pages" in French) until the wide tier. There is no per-conversion switch in the app (V4-D3).
- **New profile.** It starts from a dropped or chosen Word template, whose language is detected and can be changed, or from the blank template; Save stays off until then.
- **Previews.** When a language is added, a template replaced, a profile created or imported without images, the preview is made in the background through the PDF engine of the settings, one at a time; the language shows a dot and a banner says it is being made. A failed preview keeps the template and offers Retry. Pages rendered before a change of what they draw (template, styles, typography, layout…: the profile hash without the theme part, so a theme edit leaves them current), or whose record names no hash, show "Preview out of date" with "Update the preview" in the preview column and the preview window; the preview window also shows an update running over the old pages, and a failed one with its message and Retry; nothing renders on its own after a save.
- **Warnings.** Package warnings (PRF-05) and the warnings of each action show in the window with their ID.

**V3 Convert** (the "Mosaïque" design, `docs/work/V3.md` D17–D19, D22, D23):
- **Opening a file.** A drop, "Choose a file…" or the home page opens the file through the profile picker, then the work screen. A file Formwork does not convert gives a message instead.
- **Profile picker.** Full screen in the Convert tab: the file's name and folder with "Change…" and ✕, a search, "Group by" organization or kind, and the file's language with its source (a guess from the text says so). The profile shown first and preselected is the one the file names, else the pinned folder's, else the Settings default; Enter or a click confirms it. Then "Most used" (from the history, hidden without it) and the groups, which fold. A click on a cover picks the variant of the file's language, else the profile's default one; a language pill picks another. The arrows move between the covers, Escape closes. Settings › Conversion uses the same picker for the default profile.
- **Organization filter.** The pill of the top bar lists every organization with its profile count, the profiles without one, and no filter; the choice is saved (`organization` in `settings.json`: `null` for all, `""` for the profiles without one). It narrows the picker, the Profiles list and the default profile choice, under a line that names it with "Show all organizations". The built-in `default` and a profile the file names stay listed.
- **Work screen.** 01 File with "Change…"; 02 Profile with its small cover (a click shows the template pages large), "Change", which opens the picker, and the language switch, which reloads the fields and keeps what was typed, as does a save of the profile in the Profiles tab meanwhile; 03 Document fields under their labels, with "Taken from … · n of m filled" and the write-back box; 04 Output: the formats (Markdown and PDF for a Word input), the folder with "Modify…", and the exact names `output_paths` gives (read again after each conversion), then Convert. With a required field empty, Convert stays off and "Convert anyway" converts with `allow_missing`. A Word input uses the same cards, and its result lists the review file.
- **Result.** A card under Convert lists the files written, each with Open and Show in folder (Finder, Explorer or the folder per OS), what else happened and the warnings by ID. A partial result (D18) keeps the document, says that the PDF was not made and why, shows the technical detail in a window where it can be copied (shown over whichever tab is on screen when the PDF fails), and offers "Retry the PDF" (`export_pdf`, the DOCX of the last conversion, or of a conversion whose PDF failed in the history); it never shows as a success. Then the Settings action runs: show the result, open the file, show it in its folder, or nothing; a message with Open and Show in folder says the conversion is done when the result is not on screen.
- **Existing file** (D17). With the "Ask" rule, a window offers keep both (with the name the new file gets) or replace, "Do the same for the PDF" when the PDF exists too (else it asks again for the PDF), and "Don't ask again", which saves the choice as the rule.

**V3 Settings** (the "Mosaïque" design, `docs/work/V3.md` D1, D3, D12, D13, D17). A rail with five sections, one card per group; each change is saved at once and applies at once, the UI language too.
- **Appearance.** Theme cards, the dark theme of the automatic theme, the interface size and the UI language (system, English or French).
- **Home.** `start_view` (`advanced`, `simple`), `folder_column` (`left`, `right`) and `recent_count` (3, 5, 10 or 20), which the home page of the Convert tab reads.
- **Conversion.**
  - The default profile (`default_profile`): one line with its cover, name, organization · kind and languages, "Back to the built-in profile" when another one is chosen, and "Change…", which opens the picker.
  - `default_formats`, the formats checked at first on the work screen: `docx` (the document: Markdown for a Word input) and `pdf`, at least one.
  - "Save next to the original file": off, the outputs go to `output_folder`; turning it on keeps that folder in `chosen_folder`, so turning it off again brings it back.
  - `on_existing`, the `formwork-ops` rule of §12: `fail` (the app asks, the default), `keep_both` (add a number) or `replace`.
  - `after_conversion`: `show_result` (default), `open_file`, `open_folder` or `nothing`.
- **Advanced.**
  - **PDF engine:** Automatic, Word or LibreOffice, each with the state found on this computer and its version when the engine's files tell it without starting it (on macOS the app bundle, on Linux the folder of the libreoffice.org packages). "Redetect" looks again and shows the time. With no engine found, the card shows the engines' install help (`pdf.no-engine`: the LibreOffice download page and this OS's install command); a look-up that fails says so instead.
  - **Profile folder** (§12): shown with "Open" and "Change…", which uses the new folder as it is, or copies or moves the current profiles there. For each profile id both folders hold, the user chooses: mine replaces theirs, or the folder keeps its own; nothing changes until each has a choice. With `FORMWORK_HOME` set, the folder is only shown.
  - **All profiles:** export them as one bundle, import a package or bundle, or delete them all after a word typed in the UI language ("delete", "supprimer"), with an export offered first; the built-in `default` stays.
  - **Formwork:** the version; automatic updates and "Check" are disabled until a later version (D1: no network code). The settings can be exported to a JSON file and imported: a file that holds none of the settings (an empty object, another tool's file) is refused and nothing changes; an imported folder that does not exist on this computer is kept and marked (`missing_folders`), and a default profile that is not installed falls back to `default` as at load. "Reset…" puts every setting back to its default; the profiles, the profile folder (`config.json`), the history and the user's files stay.
- **Command line and AI** (4.0.4). What the `formwork` CLI and the MCP server are for, the CLI installed with the app (`command_line`: its path, on macOS the `/usr/local/bin/formwork` link when it leads there, and whether `--version` answers within 5 s), the basic commands, and the Claude Code (`--scope user`), Claude Desktop and Codex setups with that path filled in, plus an English text an agent can follow to set itself up. The section only shows and copies text: no network call, no agent configuration is edited.
- **Older files.** A `settings.json` without the newer keys loads with their defaults.

**V3 Convert, home** (the "Mosaïque" design, `docs/work/V3.md` D11, D19, D20). The Convert tab opens on a home page until a file is open; "Home" on the work screen goes back to it.
- **Layout.** A narrow folder column on the side `folder_column` sets: Home, the pinned folders (a section that folds, each with its top-level `.md`/`.docx` count and a badge of the files modified since their conversion) and "Pin a folder…". The column button of the top bar hides it (simplified view); `start_view` chooses the default. The main card holds the drop zone (compact above a folder) and the recent files or a pinned folder.
- **Opening a file.** A dropped or chosen `.md` or `.docx` opens through `openFile(path, { folderProfile, folderOutput })` (`convert.ts`), then the picker and the work screen, with the profile and the output of the pinned folder holding it: the work screen writes next to the original, to `output_folder` or to the folder's own folder unless another is chosen there. Another file type gets a message, and a dropped folder opens the pin window.
- **History.** `history.json` next to `settings.json`, written atomically (temp file + rename), at most 500 conversions; a missing or unreadable file is an empty history. Each conversion made in the app records the input, time, profile and variant language, the formats asked for and the files it wrote (the document, PDF and review file; a PDF that failed is recorded with its error key until a PDF of that DOCX is made, and a PDF exported apart by `export_pdf`, or its failure, joins the newest conversion of its DOCX), and the input's size and modification time read after the write-back, so the write-back alone never makes a file "modified". Conversions made by the CLI or MCP are not in it.
- **Status.** Up to date (same size and time), modified since the conversion, or not found; a file that a conversion wrote shows "written from …", and any other file "never converted". A PDF that failed is never shown as up to date ("Word up to date · PDF not created"): the recent files and the file detail offer "Retry the PDF", after a restart too, through the same `export_pdf` and, with the "Ask" rule, the same existing-file window for a PDF already there; a retry that fails opens the window of the work screen, over whichever tab is on screen, with the technical detail, "Copy the detail" and "Retry the PDF"; `export_pdf` also accepts the DOCX of a conversion whose PDF failed in the history.
- **Recent files.** The last conversion of each file, newest first, `recent_count` of them ("Last N" menu, which changes the setting), with profile, language, state, one button per output that still exists and "Convert again". A missing file asks "Remove from list" or "Locate…" (its conversions follow the file, which must be an existing Markdown or Word file).
- **Convert again.** Opens the work screen with the same file, profile, variant, formats and output folder (shown as chosen only when it is not where the outputs go by default, the pinned folder's output included), and converts at once through the same steps as its Convert button: the settings' PDF engine and `on_existing` (the existing-file window when it asks), and the after-conversion action. A required field left empty stops it on the work screen.
- **Pinned folders.** `pinned.json` next to `settings.json`: each folder's path, an optional profile with its language (`null`: the document's), and its output (`beside`, `general` for `output_folder`, or `folder` with a path). A folder whose profile is no longer installed uses the default profile and keeps the id. The delete-profile window names the pinned folders using the profile. Reset leaves `pinned.json` and `history.json` as they are.
- **Folder view.** Header with the folder's path, profile and output; a tree in the Finder way, subfolders first, where each level is listed only when opened and only inside a pinned folder (a path with `..` is refused). It lists `.md`, `.markdown`, `.docx` and `.docm`, not hidden files nor Word lock files, with Name, Modified and Last conversion, a convert button per file, and the detail of the chosen file: its profile's cover (a static preview, D11), its title, author and date (`document_summary`), the profile and language, the last conversion, Open buttons for the Markdown, Word and PDF that exist, and "Convert again". Pinned folders are read at the same time; a folder that does not answer within 4 s or does not exist shows as unavailable, and is not read again while its previous reading still hangs; a refused one (macOS privacy) says how to allow it, never as empty. Lists and badges are read again when the window gets the focus and when the Convert tab shows the home page again, one reading of each at a time. On macOS, the app declares why it reads Documents, Desktop, Downloads and network volumes, so the system asks once.
- **Settings › Home.** "History" with "Clear history…" (asks first; the files stay), and the pinned folders table (Folder, Profile, Output) with "Edit…" (the same window as pinning) and ✕, which removes it with Undo in a message.
- **Opening files.** `open_path` and `reveal_path` also accept the files of the conversions in the history and the files listed in pinned folders, and nothing else.
- **Most used.** `most_used_profiles` counts the conversions per profile, most used first: the picker's "Most used" group (`pickerHooks.mostUsed`), hidden before the first conversion.

**V4 diagrams** (V4-D9). The app does not link the Mermaid renderer: every conversion it runs (the work screen, "Convert again", a pinned folder's files) sends its diagrams to the hidden `render-diagrams` helper of the `formwork` CLI installed with it, so the output is the CLI's. The app looks for that CLI next to its own executable, never on `PATH`: `Contents/MacOS/formwork` in the macOS bundle (`/usr/local/bin/formwork` links to it), `/usr/bin/formwork` beside `/usr/bin/formwork-app` in the `.deb`, `bin\formwork.exe` in the Windows install folder, `target/<profile>/formwork` in development. A CLI that is missing, fails or is another Formwork version (an old copy) leaves the diagrams as code, each with its MER-02 warning; the MER-01, MER-02 and MER-03 warnings show in the result in the UI language, like the others. Previews draw no diagram.

**4.1 themes** (V4-D12, `docs/work/WP-56-proposal.md` §2–§3; built in S7a and S7b):
- **Names.** A profile holds "Modèles Word" (one per language) and a "Thème" (EN: "Word templates", "Theme"); chips `Word`, `Thème`, `Word + Thème`. The outputs are "Word" (`.docx`), "PDF" and "Page web" (`.html`, EN "Web page"); lists (recent files, history, results) say "PDF (Word)" or "PDF (thème)". The theme settings are the editor section "Apparence" (EN "Appearance"), the Word layout stays "Mise en page" ("Pages" in the rail); with both parts, the rail groups them under "WORD" and "THÈME". Built-in themes: Papier, Article, Rapport, Note, Spécification, Documentation, Polycopié (EN Paper, Article, Report, Memo, Spec, Docs, Handout; ids stay English).
- **Filter.** "Sorties" (`Toutes · Word · Thème`; EN "Outputs": `All · Word · Theme`) next to "Grouper par" in the Profiles list, the picker and the pin window, kept for the session like the search; the built-in `default` and a profile the file names stay listed. Built-in themes show under "Thèmes intégrés", folded, at the end of the picker.
- **Work screen.** The formats checked at first are Settings `default_formats` (which gains `html`, "Page web") among what the variant allows, else PDF. A profile with both parts lists Word `.docx`, PDF `.pdf` and Page web `.html` as rows, each enabled by what the language allows ("pas de modèle Word en espagnol"), with the theme's name on the Page web row; the PDF row switches between "d'après Word" (the default; "Thème" when the document's `formwork: pdf` asks for it, else when the language's `theme: { pdf: default }` says so) and "Thème"; one PDF per conversion. Other profiles keep the boxes in the heading, with only their formats (a theme-only profile: PDF and Page web). Changing the language reads the allowed formats again (a language without a Word template has no Word output, and its PDF comes from the theme); the boxes the user wanted come back with a language that allows them. The file list tags the PDF "Word" or "thème" when the profile has a theme. What the screen shows is what runs, with the CLI's precedence: a theme PDF asks `pdf_engine: theme`; a PDF from Word asks the Settings engine when one is chosen, else nothing, so that the document's and the profile's `pdf_engine` apply as in 4.0, unless a theme key would then win (`formwork: pdf: theme`, or the language's `theme: { pdf: default }` without `formwork: pdf: word`): against it, the document's Word engine, else the variant's, else `auto`, never the theme. "Convert again" reads the document's choices again, and "Retry the PDF" from Word uses the Settings engine, else the one the conversion used or was asked of. Settings › Advanced PDF engine stays Automatic, Word or LibreOffice: the theme PDF is a choice per conversion.
- **Built-in themes in the Convert flow.** The picker lists them under "Thèmes intégrés" (count, "PDF et page web sans profil"), folded at first and open in the "Thème" view, never in the "Word" view nor when it chooses the Settings default profile; each card shows a sketch of the theme, its name and purpose. A Markdown file whose front matter names one (`formwork: theme`, read with `document_choice`) has it preselected as its own; a pinned folder's applies to Markdown files only, and a Word file in that folder takes the default profile. Picking one converts with `theme` instead of a profile: 02 Profile shows the theme, 03 says that the fields come from the front matter, 04 offers PDF and Page web. The names come from `built_in_themes` in the UI language.
- **Results, recent files and history.** The result lists the web page (`HTML`, opened in the default browser by "Open") and tags the PDF "Word" or "thème"; the message says "PDF créé d'après le thème". `history.json` keeps each conversion's `html`, what made its PDF (`pdf_engine`, also the engine a PDF that failed was asked of, as `formwork-ops` reports it beside `pdf_error`), its built-in `theme`, and, only while its theme PDF failed, the field `values` and `allow_missing` it was given (they stay in the Formwork folder, even when not written back to the Markdown); the lists say "Page web" and "PDF (thème)", or "PDF (Word)" beside a web page. "Convert again" keeps the formats, the PDF source and the built-in theme. "Retry the PDF" of a theme PDF makes it again from the Markdown input beside the document, with the same values (`export_theme_pdf`), never through Word or LibreOffice; when the Markdown changed since, the button and the message say that the PDF follows the new text.
- **Pinned folders.** The profile menu of the pin window has the "Sorties" filter, a chip per profile, and the built-in themes after the profiles; a folder may use one (`pinned.json` profile `{ "id": "report", "theme": true }`, without a language).
- **Editor.** General shows what the profile produces: a Word card ("Mise en page…") and a theme card ("Modifier l'apparence…", "Retirer le thème…"), or "Pas de thème · Ajouter un thème…", which picks the base in the gallery and saves the theme at once (a theme-only profile shows "Pas de modèle Word · Ajouter un modèle Word…" instead). The Langues table shows each language's Word template and theme; a language without a Word template says "Pas de modèle Word" with "Ajouter un modèle Word…", which gives it its first template through the replace window, listing the fields it has no place for (they become disabled). "Ajouter une langue" on a profile with a theme offers "Copier le modèle de la variante FR", "Choisir un modèle Word…" or "Pas de modèle Word" (saved at once). "Retirer le thème" is allowed only while every language has a Word template, and asks first. The Mise en page tab and the Word preview list only the languages with a Word template; fields of a language without one need no place. Theme previews are rendered on demand and cached under `cache/previews/<id>/theme/<hash>/`, never stored in the profile.
- **Appearance.** The theme's look, the same for every language, a draft until Save: the starting theme (gallery of the 7 with their first page, rendered once per UI language), the accent (the base's colour and five swatches, and a `#RRGGBB` field), the text, headings and code fonts (shipped families first, then this computer's, read with `fontdb` on demand), the logo (SVG, PNG or JPEG, chosen or dropped, shown as a thumbnail from `cache/theme-files/<id>/logo/`; saved at once with `set_theme_file`), the cover, the TOC ("Comme le document" · Oui · Non, and 1 to 6 levels), heading numbers, the header and footer with field tokens and a FR/EN/ES switch (the default language edits the family's text, another language its own override, dropped once equal), page size, the web page's colours and fonts, and "Avancé": custom Typst and CSS (choose, replace, remove, saved at once), "Exporter un point de départ…" (`profile theme export` into a chosen folder) and the trust note. A setting set back to the base theme's value is left unset. Logo and custom files need a saved profile.
- **Theme preview.** The preview column shows "PDF" or "Page web" for the language shown, a moment (350 ms) after each edit, from the profile as edited: the app installs the draft in a temporary store and the `formwork` CLI renders the pages (`render-theme`) and the page (`render-page`) of the same sample (ops `render_theme_preview`, `render_theme_page`), so the app links no Typst nor the shipped fonts. The page is written under `cache/theme-files/<id>/page/<lang>.html`, named after the language it resolves to, with a content security policy that refuses scripts and every request, and shown in a sandboxed frame (no script, no network). The pages of an installed profile are cached with its theme previews; those of a profile not installed (a new one, the gallery's) go under `cache/theme-files/`, beside the preview cache, which a read of the Word previews never clears. A profile with both parts has a Word / Thème switch in the column, which follows the Mise en page and Apparence tabs. A cover or a preview window of a language without a Word template shows its first theme page.
- **New profile from a theme.** "Point de départ: Un modèle Word / Un thème". A theme starts the draft from the backend's theme profile (fields title, subtitle, author, date, version, status), with the gallery and its purposes and the language chips (add, remove, default); the rail has no "Pages". Save installs it (`save_theme_profile`), asking before replacing an installed id. For every new profile, Save waits until the id made from the name is known.
- **Import.** Each profile of the file shows its parts; one whose theme carries custom Typst or CSS has a "Typst ou CSS personnalisé" badge, and the window says to import it only from someone trusted.

## 15. Quality

- **Fixture corpus:** one Markdown file per feature, plus one per pitfall ID in PITFALLS.md.
- **Round-trip test:** MD → DOCX → MD, compare normalized ASTs. Must pass for every fixture.
- **DOCX validity:** every fixture, converted with the default profile, and the synthetic test templates open in LibreOffice headless in CI (`scripts/libreoffice-check.sh`). Manual check in Word before each release. V2: CI also validates the XML parts of those files against the ECMA-376 Transitional schemas. Markup that Word marks as ignorable (`mc:Ignorable`, such as `w14`) is removed before validation.
- **Platforms (V2):** the tests run on macOS, Linux and Windows in CI. The PDF engines are tested where they exist: Word on the Mac and Windows runners when it is installed, LibreOffice on all three.
- **Real-world DOCX:** anonymized files in `samples/` (local only) for DOCX → MD, run by `scripts/samples-check.sh`.
- **Reference:** Pandoc output compared on the same fixtures (dev only).
- **Targets:**
  - A 100-page document converts in under 2 s in each direction (PDF excluded). Checked in CI by `crates/ops/examples/perf.rs` (release build).
  - App idle memory under 100 MB, measured as physical footprint (what Activity Monitor shows). `scripts/app-memory.sh` (macOS, local) launches the release bundle in the background and sums the app and its WebKit helper processes after 10 s idle; it also prints RSS, which counts the system libraries every process shares and is not the target. `--browse` measures again after a visit of every screen (not a target). WebKit's GPU process frees about 8 MB some 9 s after the launch, so a measure at 10 s can vary by that much; measure on a quiet machine, as a heavy load adds a few MB. Measured in V1: 79 MB footprint (201 MB RSS) (`docs/work/WP-14-results.md`). Measured in 3.0.1, with 6 profiles with previews, 30 history entries and 2 pinned folders: 95.0 to 95.8 MB footprint in three runs (212 MB RSS), against 97.8 to 107.6 MB for 3.0.0 (the screens now mount when first shown); 142 MB after a visit of every screen.

- **Installer size (V4):** only the CLI links the Mermaid renderer, and each installer ships it once per architecture (the macOS `/usr/local/bin/formwork` is a link to the CLI in the app). The package scripts fail when the app binary holds the renderer. Measured with Mermaid, against 3.0.4: macOS universal `.pkg` 52.2 MB (33.5), Linux `.deb` about 30 MB (19.2) and `.tar.gz` about 19 MB (8.6); the Windows setup was 12.8 MB in 3.0.4.

## 16. Non-goals

- Cloud features, accounts, telemetry
- SharePoint upload (later; document properties already map to SharePoint columns)
- A Markdown or Word editor inside the app
- Other formats (ODT, HTML export…)
- Byte-identical round trip
- Preserving formatting that the template does not define

## 17. Future: presentations (after V3, not committed)

An agent builds a PowerPoint deck from a user's `.pptx` template, through MCP tools:
- list the template's layouts and their placeholders (title, text, image, table…);
- build slides from a structured deck description (layout + content per placeholder), not from Markdown;
- render slide previews as images, so the agent can check text overflow;
- export PPTX and PDF.

Shared with the Word side: profiles, template inspection, PDF engine chain, MCP server, app. This is why `crates/core` stays format-neutral. A `crates/pptx` would sit next to `crates/docx`.
