# Formwork — Specification

Status: 4.14.0 (4.0.0 released 2026-11-29, 4.0.4 on 2026-12-04, 4.1.0 and 4.1.1 on 2026-12-06, 4.3.0 on 2026-12-07, 4.4.1 and 4.5.0 on 2026-12-08, 4.6.0 and 4.7.0 on 2026-12-09, 4.8.0 on 2026-12-09) · 2026-12-17 · License: MIT OR Apache-2.0
Related: [docs/pitfalls/](../pitfalls/README.md) (Markdown ⇄ Word traps and the rule for each)

## Files

This file holds §1–5 and §15–17. The other sections:

| Sections | File |
|---|---|
| §6.1 Profile | [profile.md](profile.md) |
| §6.2 Front matter, §6.3 Embedded metadata, §6.4 Review file | [front-matter.md](front-matter.md) |
| §7 MD → DOCX (§7.1 Typography), §9 Images | [md-to-docx.md](md-to-docx.md) |
| §8 DOCX → MD | [docx-to-md.md](docx-to-md.md) |
| §10 Template fields and version table | [template-fields.md](template-fields.md) |
| §11 PDF | [pdf.md](pdf.md) |
| §12 CLI | [cli.md](cli.md) |
| §13 MCP server | [mcp.md](mcp.md) |
| §14 Desktop app | [app.md](app.md) |

IDs such as WP-121, FIX-39 or STUDY-74 name past tasks. Their pages are in [docs/work at v4.14.0](https://github.com/Lulu300/formwork/tree/v4.14.0/docs/work).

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

1. **Local and offline.** No network calls for the work itself, no telemetry. The one exception is the app's update check (§14, 4.6): one request to GitHub Releases a few seconds after start and on "Check", which the user can turn off; with it off, Formwork makes no request at all. The CLI and the MCP server never make one.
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
| **V3** | New app design (home page with recent files and pinned folders, profile picker, profile editor, settings, three themes) · profile format 2: language variants, organization and document kind, field labels and default values, template previews · typography rules per language · file name cleaning, existing-file policy, partial results · several profiles per import or export file · configurable profile folder · the CLI and MCP for each (MCP: 17 tools) · previews shipped with the built-in profile. Details: [V3 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/V3.md) |
| **V4** | **4.0:** layout rules per variant (table width, split rows, heading page breaks, keep with next, widow control, TOC levels, page break after the TOC) with a detection report, CLI `--layout off`, MCP `layout`, and the app's Layout tab · math (LaTeX ⇄ native Word equations, `math: false`) · Mermaid diagrams as pictures in the template's font, drawn by the CLI for the CLI, MCP and app, back by picture hash (`mermaid: false`) · profiles keep what later versions add (PRF-06, PRF-07) · third-party notices in the installers · the macOS CLI inside the app. **4.1:** themes (PDF through Typst, HTML pages), "bake into the template", page numbers, the replace check and the way back, marked fields. **4.2:** theme texts, words and typography per language, the profile editor of V4-D13. Details: [V4 plan](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/V4.md), which also explains the decisions `V4-Dn`. App updates from the GitHub mirror come after V4 |

The app's visual design comes in V3. It covers the empty window shown for a few seconds at launch.

**Installers.** Each one installs the app and the CLI. None is signed, so each OS warns at first opening; the README says how to proceed.

| OS | Installer | Since |
|---|---|---|
| macOS 11+ (Apple Silicon, Intel) | `Formwork-<version>-macos-universal.pkg`: `/Applications/Formwork.app`, with the CLI inside it since V4, and `/usr/local/bin/formwork`, a link to that CLI since V4 | V1 |
| Windows 10+ (x64) | `Formwork-<version>-windows-x64-setup.exe`, per-user install; puts `formwork` on the user `PATH` | V2 |
| Linux (x64) | `formwork_<version>_amd64.deb`: the app and `/usr/bin/formwork`. Also `formwork-<version>-linux-x64.tar.gz`, the CLI alone | V2 |
| Linux (x64), AppImage | `Formwork-<version>-linux-x86_64.AppImage`: the app in one file, which also runs as the CLI when given arguments or started through a link named `formwork`; it updates itself in place | 4.8 |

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
docs/spec/           this specification
docs/pitfalls/       conversion traps and rules
samples/             private real-world files (git-ignored)
```

## 15. Quality

- **Fixture corpus:** one Markdown file per feature. Each new pitfall ID in `docs/pitfalls/` needs declared test evidence in `docs/pitfalls/evidence.json`; older IDs matched only by file name are advisory.
- **Round-trip test:** MD → DOCX → MD, compare normalized ASTs. Must pass for every fixture.
- **DOCX validity:** every fixture, converted with the default profile, and the synthetic test templates open in LibreOffice headless in CI (`scripts/libreoffice-check.sh`). Manual check in Word before each release. V2: CI also validates the XML parts of those files against the ECMA-376 Transitional schemas. Markup that Word marks as ignorable (`mc:Ignorable`, such as `w14`) is removed before validation.
- **Platforms (V2):** the tests run on macOS, Linux and Windows in CI. The PDF engines are tested where they exist: Word on the Mac and Windows runners when it is installed, LibreOffice on all three.
- **Real-world DOCX:** anonymized files in `samples/` (local only) for DOCX → MD, run by `scripts/samples-check.sh`.
- **Reference:** Pandoc output compared on the same fixtures (dev only).
- **Targets:**
  - A 100-page document converts in under 2 s in each direction (PDF excluded). Checked in CI by `crates/ops/examples/perf.rs` (release build).
  - App idle memory under 100 MB, measured as physical footprint (what Activity Monitor shows). `scripts/app-memory.sh` (macOS, local) launches the release bundle in the background and sums the app and its WebKit helper processes after 10 s idle; it also prints RSS, which counts the system libraries every process shares and is not the target. `--browse` measures again after a visit of every screen (not a target). WebKit's GPU process frees about 8 MB some 9 s after the launch, so a measure at 10 s can vary by that much; measure on a quiet machine, as a heavy load adds a few MB. Measured in V1: 79 MB footprint (201 MB RSS) ([results](https://github.com/Lulu300/formwork/blob/v4.14.0/docs/work/archive/WP-14-results.md)). Measured in 3.0.1, with 6 profiles with previews, 30 history entries and 2 pinned folders: 95.0 to 95.8 MB footprint in three runs (212 MB RSS), against 97.8 to 107.6 MB for 3.0.0 (the screens now mount when first shown); 142 MB after a visit of every screen. `--tour convert,profiles,settings` visits the screens without a person: the app walks its own navigation when `FORMWORK_TOUR` is set (a measuring mode only, never active otherwise) and keeps drawing while hidden, so a covered window measures like a visible one. Measured in 4.3.0 (WP-100), with 7 Word profiles, 1 themed profile, 30 history entries and 2 pinned folders: 91.9 to 95.1 MB idle and 122 to 129 MB after the full tour (WebContent 57 to 61 MB), against 103 to 114 MB and 203 to 241 MB before. Preview images drop their source when they leave the page or their tab hides, and on macOS WebKit uses its document-viewer cache model (a private call looked up at runtime, skipped when missing). Linux sets the same cache model through WebKitGTK's public API; on Windows, WebView2 lowers its memory use while the window is minimized (`ICoreWebView2_19` memory usage target, skipped on an older runtime), as its documentation advises for an inactive app whose scripts keep running. Measured for 4.4 (FIX-39), same home, load 3 to 6 on 18 cores: 94.4 to 99.2 MB idle and 137 to 138 MB after the full tour (WebContent 71 to 72 MB). The ~15 MB WebContent keeps after a tour is WebKit's own heap (`footprint`: WebKit Malloc), not memory held by the app's screens: unmounting the hidden screens and Settings sections and dropping the font list changed nothing measurable. Since 4.14 (WP-177) the app runs its conversions and Word preview renders in the CLI's `app-job` helper, so the app process never loads the conversion engines. Measured on an Apple M5 Pro, release builds, 3 runs each, 4.13.0 against 4.14.0: total footprint idle 99.9 to 96.0 MB, the app after a conversion and a preview 47.9 to 46.2 MB (RSS 5.3 MB lower), the app binary 29.5 to 25.4 MB and the bundle 114.5 to 110.6 MB, with the same conversion and preview times; the helper itself peaks at 8.4 MB for a conversion and 14.6 MB for a Word preview. The 4.14.0 release check (empty folder, load 6 to 22) read 91.0 to 98.7 MB idle and 114.5 to 115.6 MB after the full tour.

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
