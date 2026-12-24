# Formwork desktop app

Tauri 2 + SvelteKit (static) + TypeScript. See SPEC §14 (`docs/spec/app.md`) for the screens.

```sh
npm install
cargo build -p formwork         # the CLI the app runs to draw diagrams
npm run tauri dev               # run the app
npm run check                   # types, ESLint and unused code (knip)
npm test                        # front-end unit tests (Vitest)
npm run tauri build -- --debug  # build a debug bundle
```

The Rust side (`src-tauri/`) is a member of the root Cargo workspace but not a default
member: run `cargo test -p formwork-app` after `npm run build`, which writes the
front end the app embeds.

- `src-tauri/src/commands/`: thin commands over `formwork-ops`, by subject. The app adds no file
  or conversion logic. Mermaid diagrams are drawn by the `formwork` CLI installed with
  the app (beside its executable, or in its `bin` folder on Windows; `target/<profile>/`
  in development), never one on `PATH`. Without it, diagrams stay code with a warning.
- `src-tauri/src/settings.rs`: the app settings, `settings.json` in the Formwork folder.
  The CLI and the MCP server never read them.
- `src/routes/+page.svelte`: the shell, with the Convert, Profiles and Settings tabs
  (`src/lib/screens/`). The screens stay mounted, so a tab keeps its state.
- `src/lib/profiles.svelte.ts` and `src/lib/settings.svelte.ts`: the profile list and the
  settings, shared by the screens.
- `src/lib/i18n/`: UI strings, one JSON file per language (`en`, `fr`). Components read
  them through `t`; no string is written in a component.
- `src/lib/api/`: the typed calls to the app commands, one file per domain.
- `src/lib/convert.ts`, `form-values.ts` and `conversion-result.ts`: Convert screen logic
  without UI (input and output types, form values, existing outputs, result).

The app makes no network calls except the update check, which the user can turn off: system
fonts and a strict CSP.
