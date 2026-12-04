# WP-56: how themes fit with profiles (design proposal, V4-D11)

Date: 2026-11-28. Repo at `17f9658`, not modified. `samples/`, the user's Formwork folder and the installed
app were not touched. All content is synthetic (Acme, Orbis, Globex).
Mock-ups: `wp56-mockups/` (start with `screens/index.html`, which shows every 1280 × 800 picture with links to
the 900 × 600 and dark versions). They are static HTML built from the app's own tokens
(`app/src/lib/styles/tokens.css`, `layout.css`) and components, with French strings taken from `fr.json`
where they exist.

## Summary

- **Recommended: model B.** A profile stays one thing (organization, kind, languages, fields). It holds
  **Word templates**, a **theme**, or both. What it holds decides what it can produce.
- The profile card shows what it holds (`Word`, `Thème`, `Word + Thème`). A **Sorties** filter
  (`Toutes · Word · Thème`) sits wherever a profile is chosen. The CLI and MCP filter the same way.
- A Word-only profile looks as it does today, plus one card in General: "Pas de thème · Ajouter un thème…".
  Its outputs (Word, PDF) and its PDF engine do not change.
- A conversion writes **at most one PDF**. With both parts, the PDF row has a switch, "d'après Word / Thème",
  set to Word by default. Typst never replaces Word or LibreOffice unless the user chooses it (V4-D10).
- Compatibility: existing profiles are written byte for byte as today. A profile with a theme stays format 2
  while every language has a Word template: 3.x uses its Word part. A language without a Word template makes
  it format 3, which 3.x refuses with its existing message. A small 4.0 package (F0) keeps theme parts intact.
- Work: about **30.5 agent-days** (WP-55 planned 25), plus F0 (1 day) before the 4.0 release.

## 1. Model

### A. Two profile types

`type: template | theme` on the family. A theme profile has `theme`, `look`, and variants without a template.

```yaml
format_version: 3            # 3.x would fail on a variant without `template` otherwise
id: acme-rapport-theme
name: Rapport Acme (thème)
organization: Acme
kind: Rapport
type: theme
theme: report
look: { accent: "#5E3A8C", logo: theme/logo.svg, cover: true, footer: "{organization}" }
default_lang: fr
variants:
  fr: { fields: { title: { label: Titre, required: true } }, typography: {} }
```

- Simple rules: the type decides the outputs and the PDF engine. Editors differ by type.
- Cost: an organization that wants its report in both outputs keeps two profiles. Name, organization, kind,
  languages, fields and output name are duplicated and drift apart. The document's `profile:` names only one
  of them, and the picker shows both (`alt-a-profiles-list-*.png`).

### B. One profile, Word part and theme part (recommended)

```yaml
format_version: 2            # 3 as soon as one variant has no `template`
id: acme-rapport
name: Rapport Acme
organization: Acme
kind: Rapport
output_name: "{title}-V{version}"
default_lang: fr
theme:                       # NEW, optional: the theme part, for every language
  base: report               # built-in look it starts from
  accent: "#5E3A8C"
  fonts: { text: Source Serif 4, headings: Inter, code: IBM Plex Mono }
  logo: theme/logo.svg       # file inside the package
  cover: true
  toc: { show: auto, depth: 2 }     # auto = the document's `toc`
  numbering: true
  header: "{title}"
  footer: "{organization} · Diffusion interne"
  page: a4                   # a4 | letter
  html: { color_scheme: auto, fonts: embed }
  custom: { typst: theme/custom.typ, css: theme/custom.css }   # advanced, theme API 1
variants:
  fr:
    template: templates/fr.dotx      # the Word part of this language; optional when `theme` is set
    body: { start: after-toc }
    fields: { title: { label: Titre, target: "text:TITRE", required: true } }
    typography: { em_dash: parentheses }
    layout: { tables: { width: content } }
  en:
    template: templates/en.dotx
    fields: { title: { label: Title, target: "text:TITLE", required: true } }
    theme: { footer: "{organization} · Internal" }   # NEW, optional: this language's header/footer text
  es:                                # no Word template: theme outputs only
    fields: { title: { label: Título, required: true } }
```

Package: `templates/` and `previews/` as today, plus `theme/` (logo, optional `custom.typ` and `custom.css`).
Theme previews are not stored. Formwork renders them in about 50 ms (WP-55) and caches them under
`cache/previews/<id>/theme/<hash>/`.

**What each setting means:**

| Setting | Word document, PDF (Word) | PDF (thème), page web |
|---|---|---|
| `fields` | form in the app, values written to `target` | same form; `target` is ignored. The cover's info grid lists the enabled fields that have a value, in order, under their labels. Header and footer tokens read the same keys |
| `typography` | applied to the body text | same rules, from the same code in core |
| `layout` | applied | ignored: the theme's look decides |
| `body`, `styles`, `version_table`, `options.styles_from_samples`, `page_break_after_toc`, `strip_heading_numbers`, `thematic_break` | applied | ignored. The `history` table comes from the front matter in the themes that show one (`report`, `spec`) |
| `options.first_h1`, `date_format`, `math`, `mermaid`, `clean_file_names` | applied | applied |
| `options.code_theme` | applied | ignored: each theme has its own code colours |
| `options.pdf_engine` | `auto`, `word`, `libreoffice`, NEW `theme` | `theme` makes the theme PDF the default for this language |
| `output_name` | `.docx`, `.pdf` | `.pdf`, `.html` |

**Import, export, built-ins.** `.formwork-profile` and bundles keep their shape; the `theme/` files travel
inside. `default` stays Word-only. The 7 built-in themes are **not profiles**: they appear in the gallery
used to add a theme, under "Thèmes intégrés" at the end of the picker, folded at first, and behind CLI
`--theme <id>` / MCP `theme` / front matter `formwork: { theme: paper }`. A profile cannot use another
profile's theme. To share a look, export the profile.

**How a document picks its output** (`--to docx,pdf,html`):

- Default `--to` for Markdown: `docx` when the chosen variant has a Word template, else `pdf`.
- `docx` needs a Word template in that variant, else an error naming the profile and the language.
- `pdf`: from the Word part when the variant has one (engine chain unchanged, `auto` never picks Typst).
  It comes from the theme with `--pdf-engine theme`, `formwork: pdf_engine: theme`, the variant option
  `pdf_engine: theme`, or when the variant has no Word template. One PDF per conversion.
  The result names the engine (`pdf_engine: "theme"`), so this choice is never hidden.
- `html` needs a theme part, or `--theme`. With a Word-only profile, the error suggests both.
- `--theme paper` uses a built-in look **without a profile** (fields from the front matter only).
  `--profile` and `--theme` cannot be given together. A front matter `profile:` loses to `--theme`, with a warning.
- Theme outputs are made from Markdown only in the first version: a `.docx` input gives `md` and `pdf (Word)`
  as today, and `--to html` on it is an error that says to convert to Markdown first.

**Why B.** It matches how the user described the need ("Acme, Rapport: Word templates for fr, en, es and a
theme for the same languages"). Fields, typography, languages and the file name are kept once. Filtering
by part gives the "kind" view the user also asked for. Compatibility is the same as A, since both need a
variant without a template. The extra cost over A is small (about 2.5 days): an optional `template`, the
PDF switch on the work screen, and part-aware editor sections.

## 2. Names

| Candidate | Verdict |
|---|---|
| "Modèle Word" / "Thème" | **Kept** for the two parts: "Modèles Word" (one per language) and "Thème". Chips say `Word`, `Thème`, `Word + Thème`. "Modèle Word" is already the app's word |
| "Bureautique" / "Web et PDF" | Rejected: Word also gives a PDF, so the two overlap, and "Bureautique" is vague |
| "PDF (Word)" / "PDF (thème)" | **Kept** in lists: recent files, history, results, file list ("…V1.2.pdf  Word"). The work screen shows one "PDF" row with "d'après Word / Thème" |
| "HTML" / "Page web" | **"Page web"** with the `.html` tag beside it, as the app already shows `.docx` and `.pdf` |

- Filter: FR "Sorties" (`Toutes · Word · Thème`); EN "Outputs" (`All · Word · Theme`).
- Editor sections: FR "Mise en page" (Word part, short "Pages"), "Apparence" (theme part); EN "Layout",
  "Appearance". On a profile with both parts, the rail shows small "WORD" and "THÈME" group labels.
- Built-in themes (FR / EN; ids stay English): Papier / Paper, Article / Article, Rapport / Report,
  Note / Memo, Spécification / Spec, Documentation / Docs, Polycopié / Handout.
- Note: the app already says "Thème" and "Apparence" in Settings for its own colours. The two never show
  on the same screen. If that still confuses, the Settings label can become "Couleurs".

## 3. App (mock-ups)

Every screen exists at 900 × 600 and 1280 × 800, and in dark at 1280 × 800 (`<screen>-<size>[-dark].png`).

| Screen | File | What it shows |
|---|---|---|
| Profiles list | `profiles-list`, `profiles-list-theme` | chip on each cover; "Sorties" filter next to "Grouper par"; a filtered list says so in a banner with "Afficher tous les profils" (like the organization filter) |
| Editor, Word only | `editor-general-word` | today's editor; in General, "Ce que produit ce profil" shows the Word card and a dashed "Pas de thème · Ajouter un thème…" card |
| Editor, both parts | `editor-general` | the two part cards; a Langues table with Word template and Thème per language; ES has "Pas de modèle Word · Ajouter un modèle Word…"; preview column with a Word / Thème switch |
| Word part | `editor-word` | "Mise en page" as today, with its variant switch listing only languages that have a template |
| Theme part | `editor-theme`, `editor-theme-2` | "Apparence": gallery of the 7 themes, accent swatches and hex, three font menus, logo, cover, TOC (+ depth), numbering, header and footer with field tokens and a FR/EN/ES text switch, page size, web colours and fonts, Advanced (custom Typst/CSS); live preview with PDF / Page web |
| Language variants | `variants` | adding a language offers "Copier le modèle FR", "Choisir un modèle Word…" or "Pas de modèle Word" (theme only) |
| New theme profile | `new-theme` | "Point de départ": Un modèle Word / Un thème; gallery with purposes; languages; rail without Pages |
| Picker | `picker`, `picker-bottom`, `picker-theme` | "Sorties" filter; chips; "Thèmes intégrés" folded at the end, open in the filtered view; the detected language moves beside the title to make room |
| Work screen | `work` | 04 Sortie as a list for a profile with both parts: Word, PDF with "d'après Word / Thème", Page web |
| Output cases | `outputs` | Word-only (unchanged), theme-only (PDF, Page web), both in FR, both in ES (no Word template: Word disabled, PDF from the theme) |
| Pinned folder | `pin` | the profile menu gets the same filter and chips |
| Option A | `alt-a-profiles-list` | for comparison: two cards per report |

Rules behind the screens:
- Formats checked at first: Settings `default_formats` (gains `html`) ∩ what the variant allows; if nothing is
  left, PDF. "Convert again" keeps the formats of the history, as today.
- The filter is per session and shared by the Profiles list, the picker and the pin window, like the search.
  The built-in `default` and a profile the file names stay listed whatever the filter.
- Changing language on the work screen re-reads the allowed formats (ES drops Word).
- Settings › Advanced PDF engine stays Word / LibreOffice: the theme PDF is a per-conversion choice.
- "Retirer le thème" is allowed only when every language has a Word template. To drop the Word template of one
  language, remove the language and add it back without one (rare; no extra screen).

## 4. CLI and MCP

```
formwork convert <file> [--to docx|md|pdf|html[,…]] [--pdf-engine auto|word|libreoffice|theme]
                        [--profile <id> | --theme <id>] …          # rest unchanged
formwork profile list [--organization] [--kind] [--lang] [--part word|theme]   # new column: word, theme, word+theme
formwork profile new --theme <id> [--id] [--name] [--organization] [--kind] [--lang fr,en] [--force]
formwork profile theme set <id> [<base>] [--look <theme.yaml>]   # add the theme part or change it
formwork profile theme remove <id>                               # refused while a language has no Word template
formwork profile theme export <id> [-o <folder>]                 # starter custom.typ / custom.css (WP-55)
formwork profile variant add <id> --lang <lang> [--copy <lang>] [--template <file> | --no-template]
formwork profile template replace <id> <file> --lang <lang>      # also adds a Word template to a theme-only language
formwork theme list                                              # the built-in themes, id and purpose
formwork profile preview <id> [--lang] [--part word|theme] …
```

- `profile new --theme` without `--lang` makes one `en` variant. `profile save --mapping` accepts the variant
  `theme:` override (header/footer); the family `theme` record goes through `profile theme set --look` or a whole
  family mapping, as `profile show` prints it.
- JSON results: `html` (path) next to `pdf`; `pdf_engine` may be `theme`; `profile list --json` adds `parts`.

**MCP: still 17 tools**, new arguments only:

| Tool | Change |
|---|---|
| `convert_markdown` | `formats` accepts `html`; `pdf_engine` accepts `theme`; new `theme?` (built-in look without a profile). Returns `html` |
| `convert_docx` | unchanged; `formats` with `html` is a tool error saying to convert to Markdown first |
| `list_profiles` | new `part?` filter; each family gets `parts` |
| `get_profile` | returns the `theme` record and each variant's `theme` override |
| `save_profile` | new `theme?`: a theme record (or a built-in id) to add or change the theme part, `null` to remove it. Without `template` and with no installed `id`, it creates a theme-only profile (`lang`, `name`, `organization`, `kind` as today) |
| `add_variant` | new `no_template?` |
| `replace_template` | accepted on a variant without a template (adds one) |
| `render_profile_preview` | new `part?` (`word` default, `theme`) |
| `import_profiles` (dry run) | entries get `parts` |

`formwork://guide` gains a "Themes" section (`--to html`, `formwork: { theme, pdf_engine }`), checked by its
test against the theme ids.

## 5. Migration and compatibility

- **Existing profiles** are Word-only. No `theme` key is written, so a load and save gives the same bytes,
  the same hash and the same previews.
- **Profile with a theme where every language has a Word template: format 2.** Formwork 3.x and 4.0 ignore the
  unknown `theme` keys and the `theme/` files (no `deny_unknown_fields` on the family or the variant, as with
  `layout`, V4-D5). They convert with the Word part. 3.x drops the theme part when it saves or imports the
  profile. 4.0 keeps it once F0 is in.
- **A language without a Word template: format 3.** 3.0.4 already refuses it with "profile.yaml has
  format_version 3; this Formwork reads up to 2" (checked in `FamilyPackage::from_yaml` and
  `Mapping::from_yaml` at `v3.0.4`). `profile list` skips it with PRF-01, like a corrupt file. A bundle that
  contains one is refused whole, because `read_bundle` stops on the first bad package.
- **F0, in 4.0 before its release** (it is not out yet): keep unknown family and variant keys and unknown package
  entries through load, save and import. Give format 3 its own message ("needs Formwork 4.1 or later: it holds
  a theme for a language without a Word template"). Make bundle import skip such a package with a warning and
  import the rest. Then a colleague on 4.0 never loses a theme part.
- Themes ship in 4.1, after the Mermaid release (V4-D11 order). The profile format stays 2 for everything a
  4.0 user can use.

## 6. Work split (replaces the WP-55 table)

| WP | Content | Agent-days |
|---|---|---|
| F0 (4.0) | forward compatibility above, with tests that read a 4.1 profile in 4.0 and save it unchanged | 1 |
| S0 contract | `Variant.template` optional; family `theme` record and variant `theme` override; format 3 rule; `ProfilePackage.template: Option`; `parts()`; `PdfEngine::Theme`; output kind `html`; `--to html`, `--theme`, `--part`, `formwork.theme`; MCP argument shapes; pitfall IDs (SMP-xx: dropped comment, remote image, font fallback, unknown theme key; PRF-xx: no Word template for this language); EN/FR catalog; SPEC §6.1, §11–§14 | 2 |
| S1 math | `latex_to_typst`, `latex_to_mathml` (unchanged) | 3 |
| S2 Typst engine | writer, in-memory World, PDF and PNG (unchanged) | 3.5 |
| S3 HTML writer | semantic HTML, MathML, inline assets, subset fonts (unchanged) | 3 |
| S4 themes | 7 themes, tokens, EN/FR strings, golden PNGs (unchanged) | 6 |
| S5 Mermaid | M1 SVG in both writers (unchanged) | 0.5 |
| S6 theme part | `theme` settings, `theme/` files in the package, per-language header/footer, resolution order and output rules (one PDF, defaults), theme API 1 doc; ops and CLI/MCP: `profile new --theme`, `profile theme set/remove/export`, `theme list`, `variant add --no-template`, template replace on a theme-only language, `list --part`, preview `--part` | 3 |
| S7a app, Profiles | chips and filter; rail groups; General part cards and Langues table; Apparence tab; live preview (PNG and sandboxed HTML); new profile from a theme; language without a template | 4.5 |
| S7b app, Convert | picker filter and "Thèmes intégrés"; output list with PDF switch; pin window filter; Settings `default_formats` with `html`; history, recent files and result for `html` and "PDF (thème)" | 2.5 |
| S8 packaging | fonts and licences in the 3 installers, notices, size checks, CI on 3 OS, GUIDE (unchanged) | 1.5 |

Total **30.5 agent-days** with F0, plus reviews (A would be about 28). Order: F0 now, inside 4.0. Then S0;
S1, S2, S3 in parallel; S4 after S2 and S3; S5 and S6 alongside S4; S7a and S7b in parallel after S6; S8 last.
S0 changes contracts (`Variant`, `ProfilePackage`, `PdfEngine`), so it needs the coordinator's approval.

## Decisions for the user

1. **Model:** B, one profile with Word templates and/or a theme, rather than A, two profile types?
   **Recommended: B.**
2. **Names:** parts "Modèles Word" and "Thème" (chips `Word`, `Thème`, `Word + Thème`), filter "Sorties",
   outputs "Word", "PDF", "Page web", and "PDF (Word)" / "PDF (thème)" in lists?
   **Recommended: yes.**
3. **One PDF per conversion:** with both parts, the PDF row switches between "d'après Word" (default) and
   "Thème"; CLI `--pdf-engine theme`. The alternative is two PDF boxes and a suffix on one of the names.
   **Recommended: one PDF.**
4. **Built-in themes:** not shown as profiles in the Profiles list; shown in the gallery when adding a theme,
   under "Thèmes intégrés" (folded) at the end of the picker, and behind `--theme` / `formwork: theme`.
   `default` stays Word-only. **Recommended: yes.**
5. **Compatibility:** format 2 while every language has a Word template (3.x uses the Word part and drops the
   theme when it saves), format 3 otherwise (3.x refuses), and F0 in 4.0 so that 4.0 keeps theme parts.
   **Recommended: yes, with F0 before the 4.0 release.**
6. **Look scope:** one look per profile for all languages; only the header and footer text can differ per
   language. **Recommended: yes.** Per-language logos or colours can come later as more override keys.

## Cleanup

- **Removed:** the Chrome profiles of each render (`mktemp -d -t formwork-wp56…`, deleted by the script's
  `trap` on exit). No other temp folder was made. No worktree, build, VM, Docker or download.
- **Kept, in the scratchpad:** this proposal; `wp56-mockups/` with `build.py` (generator), `render.sh`
  (headless Chrome, hosts blocked, own temp profile), `css/` (copies of the app tokens and layout + mock-up
  components), `assets/` (Plex Mono WOFF2 from the app's npm package, OFL; theme thumbnails downscaled from
  `wp55-shots/`; the built-in default preview), `screens/*.html` (+ `index.html`), and 48 PNGs (16 screens ×
  900 × 600, 1280 × 800, 1280 × 800 dark). Whole folder: 5.5 MB. `sh render.sh` rebuilds it in about 40 s.
- **Not touched:** the repo (read only), `samples/`, the user's Formwork folder and profiles, the installed app,
  `../md2docx-wp54c`, `~/.cargo`, npm caches.
