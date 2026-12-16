# AUDIT-182 report: parity across surfaces

Base `48d0cecf` (2026-12-16). Three read-only Opus surface audits (CLI and MCP; app; Markdown starter and DOCX round trip), merged by the coordinator. Spot-checked in the code: no version bump or check in the app, no `write_back` in MCP, no math or Mermaid flag in the CLI, the silent first-wins read-back (`crates/docx/src/template/read_back.rs:233-241`), `splitProperties` (`app/src/lib/convert.ts:312-337`). Nothing was built or run; cells marked "unverified" were not checked at runtime.

Ratings: **D** direct · **I** indirect (hidden, several steps, a trick) · **Y** YAML or front matter by hand · **–** none · n/a (parity does not apply).

## A. Document

| Capability | CLI | MCP | App | Starter | DOCX in Word |
|---|---|---|---|---|---|
| Convert both ways, formats, theme, lang, output folder | D | D | D | n/a | n/a |
| PDF engine for one conversion | D | D | I (Settings only, `EngineCard.svelte:89`) | Y | n/a |
| Layout off / typography off for one conversion | D | D | – (`api.ts:687-708`) | – (no key) | n/a |
| Math / Mermaid for one document | Y | Y | Y (profile only) | Y (not mentioned) | n/a |
| Other `formwork:` options (first_h1, code_theme, toc_update_on_open…) | Y | Y | Y | Y (not mentioned) | n/a (kept in metadata) |
| Explicit output file name | D | D | – (`convert.ts:224`) | n/a | n/a |
| Write values back to the Markdown | D | – (`mcp/mod.rs:644`) | D | n/a | n/a |
| Several values of a `multiple` field | D | I (newline in one string) | D | – (scalar written, `starter.rs:146-152`, effect unverified) | D |
| Check (lint) a Markdown file | D | D | – | n/a | n/a |
| Version bump with history entry | D | D | – | D (sample rows) | D (table rows) |
| History rows | Y | Y | – (no widget) | D | D |
| `author` list, `toc`, `lang`, `profile` keys | Y | Y | – (form lists profile fields only) | I (no comment on lists, `toc` never written) | n/a; `toc` deleted in Word probably returns (unverified) |
| Document properties | D (`--set`) | D | D | D | D |
| Property field that copies another field (`source`) | Y | Y | I (hidden, `convert.ts:320-328`) | I (shared line, no hint) | I (first wins, silent) |
| Non-property field with `source` (issued ← date) | Y | Y | I (two boxes, last wins; unverified) | I | I |
| Conflicting Word edits of one key (cover vs property, cover vs footer) | n/a | n/a | n/a | n/a | **silent loss** (`read_back.rs:233-241`) |
| Document info | D | D | I (pinned folder panel only) | n/a | n/a |
| Cancel a running conversion | n/a | D | D | n/a | n/a |

## B. Profiles and templates

| Capability | CLI | MCP | App |
|---|---|---|---|
| New from template, blank, theme-only; variants add/remove; mark, replace, copy, bake, export template; texts; import/export; remove; previews | D | D | D |
| Template check / accept / restore on demand | D | D | I (only after a replace, `ReplaceCheck.svelte`) |
| Inspect a template without creating a profile | D | D | I |
| Import dry run | – | D | D (import dialog) |
| Theme export | D | – | D |
| Theme catalogue, built-in theme words | D | I | D |
| Default language | D | Y | D |
| Profile folder setting | D | I (read only) | D |
| Name, organization, kind, output_name after creation | Y | Y (create only) | D |
| Field key, label, target, required, default, options, multiple/join | Y | Y | D |
| Field `source` | Y | Y | **I** (set only by a property "Add" fix; read-only hint, `FieldEditor.svelte:145`) |
| Date/version format of a field added by hand | Y | Y | I (`FieldEditor.svelte:159`) |
| Target not in the detected list (new custom property, text, `#n`) | Y | Y | Y (`PlacePicker.svelte:88`) |
| Field order (drives form and starter) | Y | Y | – |
| option_aliases | Y | Y | I (written automatically only) |
| Linked properties (TPL-40), body start, layout, page numbers, align_proofing, typography rules and link, math/mermaid, theme record, theme texts and words | Y | Y | D |
| `typography.enabled: false` | Y | Y | Y |
| Variant options first_h1, strip_heading_numbers, date_format, code_theme, thematic_break, styles_from_samples, author_separator, pdf_engine | Y | Y | Y (`api.ts:74-86`) |
| version_table columns, date_format, order; styles mapping | Y | Y | Y (`api.ts:357-358`) |
| Theme `pdf: default` per language | Y | Y | Y (read only) |

CLI and MCP edit every field attribute only through a whole YAML/JSON mapping; neither has structured parameters. Other CLI/MCP gaps: MCP has no write-back, theme export or `variant default`; the CLI has no import dry run; remove-all and multi-language theme creation take several MCP calls.

## C. App-only

History, pinned folders, settings, updates, help and tour: app state, parity does not apply. The starter is one function on every surface (`new_document`).

## Gaps ranked

| # | Gap | Impact | Size |
|---|---|---|---|
| 1 | Field `source` not editable in the app (user-named) | GUI user loses it | M |
| 2 | Conversion form hides copied property fields (user-named) | hidden behavior | S–M |
| 3 | Conflicting Word edits of one key dropped silently | silent loss (§3.5) | S |
| 4 | App: no version bump, no history rows, no check | GUI user loses it | M |
| 5 | App: per-conversion PDF engine, layout off, typography off, output name; math/Mermaid per document on no surface but YAML | GUI user loses it | M |
| 6 | App profile settings with no UI: variant options, `pdf: default`, version_table, styles, `typography.enabled`, field order, custom targets, format on hand-added fields, option_aliases | GUI user loses it | M–L |
| 7 | Starter: `multiple` written as a scalar (unverified), switches and list forms not mentioned, no "also fills property X" | hard to find | S–M |
| 8 | App form: `author` list, `toc`, `lang` outside profile fields | GUI user loses it | M |
| 9 | MCP write-back, theme export, default language; CLI import dry run; structured profile edits in CLI/MCP | hard (YAML) | M |
| 10 | `toc` deleted in Word may come back (unverified) | surprise | S |
| 11 | Plain mode (WRD-09) reads only the title though marked templates carry tags | outside Word | M, low |

## Proposed split (needs the user's approval)

| Package | Gaps | Model | Wave | Owns (main paths) |
|---|---|---|---|---|
| WP-183 Field editor: `source` picker, format for any field, typed targets, field order, option_aliases, `typography.enabled` | 1, 6 (fields) | Opus | 1 | `app/src/lib/screens/profiles/` fields, `profiles.ts` |
| WP-184 Conversion form: copied properties shown read-only, live mirror, non-property twins merged | 2 | Sonnet | 1 | `convert.ts`, `FieldsSection.svelte` |
| FIX-78 Warn on conflicting Word edits; check `toc` deleted in Word | 3, 10 | Sonnet | 1 | `crates/docx/src/template/read_back.rs` |
| WP-185 Starter: lists for `multiple`, commented switches, "also fills property X" | 7 | Sonnet | 1 | `crates/ops` starter |
| WP-186 Per-conversion options on every surface: math/Mermaid flags, app PDF engine, layout, typography, output name; MCP write-back | 5, 9 (part) | Opus | 2 | CLI, MCP, app work screen |
| WP-187 App document tools: version bump with note, check, `author`/`toc`/`lang` in the form | 4, 8 | Opus | 3 | app work screen, Tauri commands |
| WP-188 App advanced profile settings: variant options, `pdf: default`, version_table, styles | 6 (rest) | Sonnet | 2 | profile editor tabs |
| WP-189 CLI/MCP gaps: MCP theme export and default language, CLI import dry run, `profile set` for name/organization/kind/output_name; with WP-163a as the parity guard | 9 | Sonnet | 2 | `crates/cli` |

Left out: plain mode (11), WP-177 (its gate was not met), WP-163b, WP-164a/b, WP-165.
