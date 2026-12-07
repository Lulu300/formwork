# WP-97b: desktop app back end: preview cancellation, gallery and focus I/O (Sonnet)

Goal: kill superseded theme preview helpers, render the theme gallery cheaply, and read history and pinned folders once per window focus.

Needs: WP-91, WP-96b and WP-97a merged to `main`.

Read:
- AGENTS.md;
- SPEC §14 (`docs/spec/app.md`), §15 (`docs/spec/README.md`);
- the WP-96b preview helpers in `formwork_ops`: `render_theme_pages(store, home, id, lang, cli, max_pages)`, `render_theme_page_cached(store, home, id, lang, cli)`, `prune_stale_previews(store, home)` (SPEC §6.1 Previews), and WP-91's `ProfileStore::list_ids()`;
- `app/src-tauri/src/{commands.rs, profiles.rs, themes.rs, history.rs, pinned.rs}`;
- `app/src/lib/api.ts`, `app/src/lib/screens/home/Home.svelte` (focus refresh).

Owns:
- `app/src-tauri/src/**` and `app/src-tauri/tests/`;
- `app/src/lib/api.ts`;
- `app/src/lib/screens/home/Home.svelte` (focus refresh only).

## Deliver

1. **Theme previews (`themes.rs:248-378`).**
   - Track the latest request per preview slot; a newer `theme_preview` / `theme_page` request kills the superseded CLI child process.
   - Previewing a draft theme (`291-299, 431-455`) no longer writes a full temporary `.formwork-profile` with its Word templates: pass a theme-only draft package.
   - `theme_gallery` (`312-328`): render page 1 only (WP-96b page limit), skip temp ZIPs on a cache hit, and run cold themes with bounded concurrency (2–3).
2. **Profiles and paths.**
   - `profile_previews` (`profiles.rs:470-494`): load the profile once; call `prune_stale_previews` at startup and on profile delete.
   - `installed_ids` (`commands.rs:752-760`): use `ProfileStore::list_ids()`.
   - Cap or prune `OpenablePaths.listed` (`commands.rs:157, 207-213`).
   - Mark `open_path` and `reveal_path` (`commands.rs:692-740`) `#[tauri::command(async)]`.
3. **Window focus (`Home.svelte:61-75`, `history.rs`, `pinned.rs`).** One snapshot command reads `history.json` and `pinned.json` once per focus; replace the `2 × N` threads per focus (`pinned.rs:198, 347-356`) with a small bounded pool or a single worker.

## Tests

`cargo test -p formwork-app`: a newer preview request kills the older child; `profile_previews` loads the profile once; the focus snapshot returns the same data as the two separate commands.

## Acceptance

- "Done means" passes, including `cargo test -p formwork-app`, `cd app && npm run check` and vitest.
- No real organization name; never read `samples/`.
- Branch `wp/97b-app-backend-previews` from `main`, in `../md2docx-wp97b`.
- Report in at most 15 lines, with what you cleaned up.
