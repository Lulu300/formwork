# WP-54c — Mermaid in the app, the MCP guide and the installers (phase 17)

Goal:
- The desktop app draws Mermaid diagrams exactly like the CLI, by running the CLI installed with it.
- Each installer holds one copy of the renderer per architecture.
- Agents learn how to write diagrams.
- The user can turn diagrams off per profile in the app.

This closes the Mermaid work (V4-D9).

Read:
- AGENTS.md (with Disk hygiene and Private files);
- `docs/work/V4.md` (V4-D9);
- `docs/work/archive/WP-50-report.md` §7 (M4);
- the merged WP-54a/54b code: `formwork_ops::diagram` (`CliRenderer`, `renderer`, `NoRenderer`), `ConvertRequest.diagram_cli` and `check_markdown(.., diagram_cli)`, and the hidden `render-diagrams` helper with its version check;
- `app/src-tauri/src/**` (how the app builds a `ConvertRequest` and calls `check`);
- `app/src/lib/screens/profiles/TypographyTab.svelte` and the `math` switch from WP-49d, for the pattern;
- `scripts/package-macos.sh`, `scripts/package-windows.ps1`, `scripts/package-linux.sh`, `app/src-tauri/tauri.conf.json`, and the `package` jobs in `.forgejo/workflows/*.yml`;
- `crates/cli/src/mcp/guide.md` and its tests;
- `docs/RELEASE.md`, the README.

Owns:
- `app/**`;
- the three `scripts/package-*` scripts and the `package` jobs of the three workflows;
- `crates/cli/src/mcp/guide.md`, its tests, and the MCP tool descriptions that mention diagrams;
- `crates/ops/src/diagram.rs` (only to add a shared function that finds the installed CLI, if it fits better there than in the app);
- the README (one feature line, installer sizes if they are stated);
- SPEC §13 (MCP), §14 (app), §15 (size);
- `docs/RELEASE.md` (if the package layout changes);
- one line under `[Unreleased]` in `CHANGELOG.md`.

## Deliver

1. **The app finds its CLI** relative to its own executable, never through `PATH`:
   - **Linux `.deb`:** `/usr/bin/formwork` beside `/usr/bin/formwork-app`.
   - **Windows:** `bin\formwork.exe` under the install folder.
   - **macOS:** today the CLI lives in `/usr/local/bin`, far from `/Applications/Formwork.app`.
     - Put the CLI inside the bundle (for example `Contents/MacOS/formwork`), and make `/usr/local/bin/formwork` a symlink to it. That keeps one copy and keeps the bundle self-contained.
     - Re-sign the bundle ad hoc after adding it.
     - Check that `formwork --version` still works through the symlink after install, and that uninstall instructions still hold. Update the README uninstall lines if they change.
   - **Development** (`npm run tauri dev`, `cargo run`): `target/<profile>/formwork` beside the app binary. If it is missing, diagrams stay code with the MER-02 helper warning.
   - **Version check:** the helper's version check must refuse a CLI of another version, for example an old `/usr/local/bin` copy.
   - **Every call path:** pass the path in `ConvertRequest.diagram_cli` and to `check_markdown` from every app path that converts or checks Markdown: convert, convert again, folder conversions, the work screen's check.
   - **Previews** keep `NoRenderer`.
2. **App switch.** A "Diagrammes Mermaid" switch beside the formulas switch in the profile editor, for the `mermaid` option, with the same save and unsaved-change behaviour. EN and FR strings. Tests like the math switch's.
3. **Warnings in the app.** The MER-01/02/03 warnings appear in the result list in French, like the others. Check that the app shows them, and that a long reason does not break the layout at 900 × 600.
4. **MCP guide.** A "Mermaid diagrams" section covering:
   - fenced ```` ```mermaid ````, and that all 37 Mermaid 12.3 families are drawn;
   - text in the template's font;
   - `accTitle` / `accDescr` give the alt text;
   - what stays code and why (MER-02);
   - `mermaid: false`;
   - the way back.
   Keep it short, as the formulas section is. The guide test stays green.
5. **Installers.**
   - Check the layout: the CLI ships once per architecture, and the app binary does not contain `merman`, e.g. with `nm` or a size comparison.
   - Report each installer's size before (3.0.4 release assets) and after.
   - The package jobs' install checks still pass: macOS checks the pkg, Windows installs and uninstalls, Linux checks the `.deb`.
   - Add a check that the installed app can find and run its CLI's `render-diagrams` helper: version header only, no rendering needed.
6. **End-to-end in the app.** On this Mac, with a temp `FORMWORK_HOME` and a dev build (never the user's installed app or real Formwork folder): convert a Markdown with three diagrams from the app. Check that the DOCX has pictures in the template's font, that the result matches the CLI's output for the same file (same SVG hashes), and that the way back gives the fences. Screenshots in your scratchpad.

## Acceptance

- The "Done means" checks pass, with `cargo test --workspace` and `cd app && npm run check` and the app's tests (vitest and Rust).
- The CI pushed for your branch is green on Linux, including the Linux app and package job. Ask the coordinator to run the macOS and Windows package jobs: the Mac runner is started only on demand.
- The app never runs a `formwork` found on `PATH`.
- Word only through `~/Library/Application Support/Formwork/word-export`, by JXA in the background. Quit it only if it was not running before. Never close a document you did not open. Leave `word-export` empty. Tests never drive Word.
- Never touch the user's installed app, `/usr/local/bin/formwork` or the real Formwork folder. Never run an installer on this Mac.
- Synthetic content only. Never read `samples/`. Never write the user's real organization name anywhere.
- Branch `wp/54c-mermaid-app` in its own worktree. Clean up per Disk hygiene. No VMs, no `docker` commands, no `rustup`.

## Out of scope

- Word for Windows checks (V4 gate).
- The simple PDF and HTML output (V4-D10).
