# Formwork desktop app

Tauri 2 + SvelteKit (static) + TypeScript. See SPEC.md §14 for the screens.

```sh
npm install
npm run tauri dev               # run the app
npm run check                   # type-check the front end
npm test                        # front-end unit tests (Vitest)
npm run tauri build -- --debug  # build a debug bundle
```

The Rust side (`src-tauri/`) is a member of the root Cargo workspace but not a default
member: run `cargo test -p formwork-app` after `npm run build`, which writes the
front end the app embeds.

- `src-tauri/src/commands.rs`: thin commands over `formwork-ops`. The app adds no file
  or conversion logic.
- `src/lib/i18n/`: UI strings, one JSON file per language (`en`, `fr`). Components read
  them through `t`; no string is written in a component.
- `src/lib/convert.ts`: Convert screen logic without UI (input and output types,
  required fields).

The app makes no network calls: system fonts, a strict CSP, no update check.
