# WP-189 report: CLI and MCP gaps

Branch `wp/189-cli-mcp-gaps`, rebased onto base `b43b7f3333f61e0e8630cb72722fe21737ae5510` (first built on `2051dd38`), first code commit `2125e6fc`, follow-up code commit below the report.

## Already there (not rebuilt)

- CLI: `profile variant default`, `profile theme export`, `theme list`, `theme words`, `profile dir`, `profile remove --all --yes`, `profile preview --output`, `profile new --theme --lang a,b`.
- MCP: `import_profiles` with `dry_run` (lists the file's profiles with their status), `list_profiles` returning `dir`.
- App: `save_profile` (whole family) already edits name, organization, kind and output name; `set_profile_info` is the small-command form of that.

## Changes

1. `profile set` and MCP `set_profile`: ops `set_profile_info(store, id, &ProfileInfoEdit)`. An empty value clears an optional one, an empty name becomes the id, the rest is written back unchanged. The app has no `output_name` check; I added a syntactic one (an unclosed `{` or an empty `{}` fails, PRF-02 in the text, no new catalog key).
2. Styles: ops `template_styles(store, id, lang) -> Result<Vec<TemplateStyle>, Error>`, with `TemplateStyle { id, name, kind: StyleKind (paragraph|character|table, snake_case), built_in: bool }`, both `Serialize + Deserialize`. Read from `word/styles.xml` (in `templates.rs`, `crates/docx` is not in Owns). A variant without a Word template fails with PRF-08; a template with no styles part gives an empty list. CLI `profile template styles` (plain and `--json`), MCP `template_styles`. WP-187a: call it like `profile_places` (store, id, `Some(lang)`) and serialize the Vec as is.
3. MCP `list_themes`, `theme_words`, `export_theme`; `save_profile` with a theme and no template takes `lang: "fr,en"` (ops `split_langs`, shared with the CLI; ops `list_themes` shared with `theme list`).
4. MCP `set_default_language`.
5. CLI `profile import --dry-run` with the same flags: ops `plan_import` shares the import code and writes nothing. Prints `id, outcome, installed id, custom-theme`.
6. MCP `remove_all_profiles` (`confirm: true` required), `profile_folder` (`set`, `reset`), `render_profile_preview` with `output` and `force`.
7. Spec cli.md, mcp.md, profile.md §6.1 and the MCP guide updated. MCP has 35 tools (was 27). CHANGELOG not touched (not in Owns).

## Table B rows now D on CLI, MCP and app

| Row | Before (CLI / MCP / app) | Now |
|---|---|---|
| Import dry run | - / D / D | D / D / D |
| Theme export | D / - / D | D / D / D |
| Theme catalogue, built-in theme words | D / I / D | D / D / D |
| Default language | D / Y / D | D / D / D |
| Profile folder setting | D / I / D | D / D / D |
| Name, organization, kind, output_name after creation | Y / Y / D | D / D / D |
| Remove all, theme profile in several languages (text under table B) | one call CLI / several MCP | one call on both |
| Template styles list (new) | - / - / - | D / D / app picker in WP-187a |

## Checks

- Tests added: `cli.rs` (4), `mcp.rs` (5, tool list and count updated), unit tests in `templates.rs` and `profiles.rs`.
- `fw check WP-189` scope OK (13 paths). `fw verify WP-189` from the base's `fw`: status complete, all suites ok (rust 1950 passed, tooling 74, app 549 + 135), `RUST_TEST_THREADS=3`, temporary FORMWORK_HOME. Skips: Word, ONLYOFFICE, schemas, Typst render dir.
- Not run: Word, Mac review.

## Follow-up (coordinator requests)

- **Dry run, backward compatible.** MCP `import_profiles` with `dry_run` keeps `profiles` in its old shape (status and both dates, from `read_bundle`) and returns the per-choice outcome under the new key `planned` (id, installed_as, outcome, custom_theme; from `plan_import`, as CLI `profile import --dry-run`).
- **Item 8, per-id folder conflicts.** `change_folder` and `replace_profiles` moved from `app/src-tauri/src/commands.rs` into ops as `change_profiles_dir(home, store, dir, mode, &choices, default)`; the app command calls it with `OnConflict::Ask` as default, so its behaviour is unchanged (no app test covered the command; the ops unit test covers mixed choices). CLI `profile dir --set|--reset --copy|--move` takes `--conflict ID=replace|keep` (repeatable) and `--on-conflict` for the ids left out; MCP `profile_folder` takes `choices` (by id) and `on_conflict`, and returns `dir`, `copied`, `conflicts`. Without a choice for every conflicting id nothing changes and the ids are named.
- **Checks.** Tests: ops unit test (mixed per-id choices, nothing changes without a choice), CLI and MCP mixed-choice tests, MCP import dry-run keys. `fw check` scope OK (15 paths); `fw verify` from the base's `fw`: complete, all ok (rust 1953 passed, tooling 74, app 549 + 135), 3 test threads, temporary FORMWORK_HOME.

## Review fixes

- MCP `profile_folder` refuses `choices` or `on_conflict` without `copy` or `move` (and `copy`, `move`, `choices`, `on_conflict` without `set` or `reset`), as the CLI does. MCP `set_profile` with no value fails ("at least one"), as the CLI.
- PRF-02 on every save: new catalog key `PRF-02.malformed-pattern(pattern)` (EN and FR, message test) and the PRF-02 row of `docs/pitfalls/PRF.md` widened (no new ID). The shared save path (`apply_mapping`: `profile save`, MCP `save_profile`, the app's save) adds the warning for a malformed `output_name` and never refuses an existing profile; `profile set` and MCP `set_profile` still refuse it, with the same text.
- Tests: MCP and CLI for each fix, an ops unit test for the check. `fw check` scope OK (18 paths); `fw verify` from the base's `fw`: complete, all ok (rust 1960 passed, tooling 74, app 549 + 135), 3 test threads, temporary FORMWORK_HOME.

## Open points

- No Word run and no Mac review.
