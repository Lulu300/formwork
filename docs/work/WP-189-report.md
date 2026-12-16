# WP-189 report: CLI and MCP gaps

Branch `wp/189-cli-mcp-gaps`, base `2051dd38078ed73e8397565fa3c420d63b1c496e`, first code commit `2125e6fc`, follow-up code commit below the report.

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

## Follow-up (coordinator request)

- MCP `import_profiles` with `dry_run` now returns `profiles` (the per-choice outcome from `plan_import`, as the CLI dry run: id, installed_as, outcome, custom_theme) and `entries` (the former status and dates list).
- Profile folder copy and move: the copy, move and conflict code is in the ops `set_profiles_dir` (`FolderMode`, `OnConflict`), which the app calls through `change_folder` in `app/src-tauri/src/commands.rs`. CLI `profile dir --set|--reset --copy|--move [--on-conflict replace|keep]` and MCP `profile_folder` with `copy`, `move`, `on_conflict` use it, and return `copied` and `conflicts` (MCP). Not moved: the app's per-id mixed choices (`change_folder` and `replace_profiles` live only in `app/src-tauri`, outside Owns); CLI and MCP take one choice for every conflicting id. Without a choice a conflict changes nothing and is reported.
- Tests: 1 CLI, 1 MCP, the MCP import test extended. `fw check` scope OK (14 paths); `fw verify` complete, all ok (rust 1952 passed), 3 test threads, temporary FORMWORK_HOME.

## Open points

- The app's per-id conflict choices when changing the profile folder stay app-only (see above); everything else is on all three surfaces.
- No Word run and no Mac review.
