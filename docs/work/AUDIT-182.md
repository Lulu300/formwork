# AUDIT-182: parity audit across surfaces (Opus)

Goal: list every user capability of Formwork, where each one can be done, and how easily, so the coordinator can scope the next phase's packages. Report only: no code, no commit, no app launch.

## User decisions

- 2026-12-16 (STATUS "Next phase", translated): every surface (CLI, MCP, app, the generated Markdown starter, and a DOCX edited in Word then converted back) must offer the same possibilities, easily, so that someone who never fills the Markdown starter loses nothing. The audit lists each capability, where it can be done, and how easily.
- 2026-12-16 (translated): "Peux-tu lancer la prochaine phase […] notamment sur le petit point d'audit de parité qu'il faut qu'on lance avant de démarrer la phase pour savoir quelle tâche il va y avoir à faire dans celle-ci."

## Surfaces

1. **CLI**: `crates/cli` commands and flags; `docs/spec/cli.md`.
2. **MCP**: `crates/cli` `mcp` subcommand tools and parameters, `formwork://guide`; `docs/spec/mcp.md`.
3. **App**: `app/src` screens and `app/src-tauri` commands; `docs/spec/app.md`.
4. **Markdown starter**: what `formwork new` (and its app and MCP equivalents) writes, and every front matter key a user can type; `docs/spec/front-matter.md`, `docs/spec/template-fields.md`.
5. **DOCX round trip**: what a user can set or change in Word in a Formwork DOCX that DOCX → MD reads back; `docs/spec/docx-to-md.md`, `docs/spec/template-fields.md`.

Shared logic lives in `crates/ops`; profile format in `docs/spec/profile.md`.

## Capability families

- **A. Document**: conversion options (both directions, formats, PDF engine, layout, math, Mermaid, typography, existing-file policy, partial results, source reuse, review file), front matter values (fields, choices, dates, versions, history, properties, `source`/linked properties, language variant), checks.
- **B. Profiles and templates**: create, inspect, mark, edit fields (key, label, default, kind, options, `source`, join, multiple…), layout rules, themes and theme texts, variants and languages, organization and kind, import, export, bake, replace, restore, copy, remove, previews.
- **C. App-only or surface-specific** (history, pinned folders, settings, updates): list them, state whether parity applies.

## Deliver

`docs/work/AUDIT-182-report.md` (written by the coordinator from the surface findings):

1. A matrix: capability × surface, each cell one of **direct** (one obvious action), **indirect** (possible but hidden, several steps, or a trick such as renaming a key), **YAML** (only by editing `profile.yaml` or front matter by hand), **none**, or **n/a** (parity does not apply, with reason). Cite file:line or spec section for every non-direct cell.
2. Gaps ranked: user impact (a GUI-only user loses the capability / it is hard / cosmetic), then estimated size (S, M, L).
3. The two gaps already named in STATUS checked and sized.
4. A proposed package split for the next phase.

## Acceptance

- Every capability row cites evidence. No guess is written as a fact: mark unverified cells "unverified".
- Synthetic examples only; never read or quote `samples/`.
- No app launch, no Word, no VM, no CI. Read-only on `main` at the audit base.
