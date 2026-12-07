# WP-96b: cache-first previews and no repeated profile loads (Opus)

Goal: check preview caches before rendering anything, cache web-page theme previews, and stop loading the same profile or template many times per operation.

Needs: WP-91 and WP-92b merged to `main`.

Read:
- AGENTS.md;
- SPEC §12 (`docs/spec/cli.md`), §13 (`docs/spec/mcp.md`), §15 (`docs/spec/README.md`);
- `docs/pitfalls/PRF.md`, `docs/pitfalls/SMP.md` (SMP-03);
- `crates/ops/src/{previews.rs, templates.rs, template_check.rs, themes.rs, summary.rs}`;
- `crates/cli/src/{main.rs, mcp/mod.rs}`.

Owns:
- `crates/ops/src/{previews.rs, templates.rs, template_check.rs, themes.rs, summary.rs}`;
- `crates/cli/src/{main.rs, mcp/mod.rs}`;
- tests in `crates/ops` and `crates/cli`.

## Deliver

1. **Cache-first theme previews (`previews.rs`).**
   - `render_theme_preview` (`234-313`): compute the cache key from the resolved theme and variant **before** creating a `TempDir` or running the Typst writer. On a hit, check that the files exist and have a size; do not read whole PNGs to check their signature.
   - Add a page limit (e.g. `max_pages`) so a caller that shows only page 1 renders 1 page instead of 4.
   - `render_theme_page` (`321-356`): add a content-addressed disk cache keyed by the theme and language inputs, so switching PDF ↔ web page hits the cache.
2. **Profile previews (`previews.rs`).**
   - `preview_files` (`162-219`): remove the per-card `remove_stale_profiles` full scan; expose `prune_stale_previews` for startup and profile delete. Do not read cached PNGs back to compare them when the content key matches.
   - `render_preview` (`72-149`): load the profile once, not 3 times; pass owned PDF bytes with `raster::page_images_owned` (WP-92b), then remove the borrowing `page_images` wrapper in `crates/pdf/src/raster.rs` if nothing else uses it (you may change that file for this only).
3. **No repeated loads (`templates.rs`, `template_check.rs`, `summary.rs`, CLI, MCP).** Pass `&FamilyPackage` (or the template bytes) through `profile_suggestions`, `replace_template`, `check_variant`, `profile show --suggestions --layout-report`, MCP `get_profile`, `inspect` and `profile preview -o`, instead of calling `store.load()`, `inspect()` or `Package::open()` 3 to 15 times. `Document::read` (`summary.rs:127-174`) opens the DOCX ZIP once.

## Tests

Add to the existing test binaries:
- A `render_theme_preview` cache hit does not run the Typst writer or a helper and returns the cached paths; a 1-page limit renders only page 1.
- A second `render_theme_page` call hits the disk cache without spawning `render-page`.
- `profile show --suggestions --layout-report` and MCP `get_profile` give the same output as before.

## Acceptance

- "Done means" passes; all CLI and MCP tests pass.
- No real organization name; never read `samples/`.
- Branch `wp/96b-preview-cache` from `main`, in `../md2docx-wp96b`.
- Report in at most 15 lines, naming the new preview helper signatures for WP-97b and what you cleaned up.
