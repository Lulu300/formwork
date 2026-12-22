# Overview: purpose, principles, architecture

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

1. **Local and offline.** No network calls for the work itself, no telemetry. The one exception is the app's [update check](app-updates.md): one request to GitHub Releases a few seconds after start and on "Check", which the user can turn off. With it off, Formwork makes no request at all. The CLI and the MCP server never make one.
2. **Markdown is the source of truth.** The DOCX is an output that can come back.
3. **The template wins.** DOCX → MD keeps what Markdown can express and drops the rest.
4. **The round trip preserves meaning, not bytes.** MD → DOCX → MD gives an equivalent document. Unchanged blocks keep their original source.
5. **No silent loss.** A drop, a fallback or a guess gives a warning with its pitfall ID. It stays silent only when the content survives and the template sets the look, as [§8](docx-to-md.md) lists, or when the rule of the [pitfall](../pitfalls/README.md) says why.
6. **Cross-platform.** macOS, Windows, Linux from one codebase. OS-specific code only where needed (PDF via Word).
7. **Light.** Fast startup, low memory, low battery use: see the [targets](quality.md#targets).

## 4. Installers

Each one installs the app and the CLI. None is signed, so each OS warns at first opening; the README says how to proceed.

| OS | Installer |
|---|---|
| macOS 11+ (Apple Silicon, Intel) | `Formwork-<version>-macos-universal.pkg`: `/Applications/Formwork.app` with the CLI inside it, and `/usr/local/bin/formwork`, a link to that CLI |
| Windows 10+ (x64) | `Formwork-<version>-windows-x64-setup.exe`, per-user install; puts `formwork` on the user `PATH` |
| Linux (x64) | `formwork_<version>_amd64.deb`: the app and `/usr/bin/formwork`. Also `formwork-<version>-linux-x64.tar.gz`, the CLI alone |
| Linux (x64), AppImage | `Formwork-<version>-linux-x86_64.AppImage`: the app in one file, which also runs as the CLI when given arguments or started through a link named `formwork`; it updates itself in place |

CI builds and checks each installer on its OS. Only the CLI links the Mermaid renderer, and each installer ships it once per architecture. The package scripts fail when the app binary holds the renderer.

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
| LaTeX ⇄ OMML | `formwork-math`, vendored from `easydoc-math` 0.1.2 (Apache-2.0) and fixed | Word equations from Markdown math; refuses what it cannot convert without loss |
| Mermaid → SVG | `formwork-mermaid`, on `merman` 0.11.0 (pinned) | All Mermaid 12.3.0 families offline, with no browser; safe SVG that Word and LibreOffice draw alike |
| SVG → PNG | `resvg` | Fallback images for SVG |
| MCP | `rmcp` (official Rust SDK), stdio transport | |
| Desktop app | Tauri 2 + Svelte | Small install, low RAM, modern UI |
| Theme PDF | Typst | Embeddable, offline, fast |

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

## 16. Non-goals

- Cloud features, accounts, telemetry
- SharePoint upload (later; document properties already map to SharePoint columns)
- A Markdown or Word editor inside the app
- Other document formats (ODT…)
- Byte-identical round trip
- Preserving formatting that the template does not define

## 17. Future: presentations (not committed)

An agent builds a PowerPoint deck from a user's `.pptx` template, through MCP tools:
- list the template's layouts and their placeholders (title, text, image, table…);
- build slides from a structured deck description (layout + content per placeholder), not from Markdown;
- render slide previews as images, so the agent can check text overflow;
- export PPTX and PDF.

Shared with the Word side: profiles, template inspection, PDF engine chain, MCP server, app. This is why `crates/core` stays format-neutral. A `crates/pptx` would sit next to `crates/docx`.
