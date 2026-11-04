# FIX-5 — Phase 3 gate fixes

Goal: fix the defects found by the phase 3 gate review, and the issues a user sees first, before the CLI and MCP acceptance tests.

Read: AGENTS.md · SPEC §6.1, §6.2, §6.3, §8, §9, §10, §12, §13, §14 · PITFALLS HDG-05, TPL-01, WRD-09 · `crates/ops/src`, `crates/cli/src` (incl. `mcp/`), `app/src-tauri/src/commands.rs` and `app/src/lib`, `crates/docx/src/lib.rs`, `crates/docx/src/template/{convert.rs,fill.rs}`, `crates/core/src/{error.rs,front_matter.rs,profile.rs}`
Owns: `crates/core/**`, `crates/docx/src/lib.rs`, `crates/docx/src/template/**`, `crates/docx/src/read/**` (body location only), `crates/ops/**`, `crates/cli/**`, `app/**`, `Cargo.toml`, `Cargo.lock`, tests under each crate, SPEC, PITFALLS. Contract changes listed below are approved.

## Deliver

1. **Plain DOCX with the default profile.** DOCX → MD of a Word file with no Formwork bookmark and no body marker fails today ("the template has no body marker"), because the built-in `default` profile uses `body.start: marker`. When reading, a body start that cannot be found means the whole body is read, with one WRD-09 warning. Messages about a document being read must not say "template". WRD-09 also covers "embedded profile not installed" (`ops`), and its PITFALLS rule says both.
2. **Explicit values survive the round trip.** The embedded front matter is the resolved one: explicit values (`--set`, MCP `values`, app form) and the title taken from `# Title`, not the source front matter. One core helper applies explicit values to a `FrontMatter`, for both embedding and write-back. Today `with_explicit` (template/convert.rs) and `apply_values` (ops/document.rs) differ: `source` keys and custom keys are handled by one and not the other.
3. **MCP conversion direction.** `convert_markdown` only accepts a `.md` input and `convert_docx` only a `.docx` input. Each sets `to`, and a wrong input is a clear tool error.
4. **Empty optional fields** (user decision). When an optional field has no value:
   - a `cc:` target shows nothing: its placeholder text and `showingPlcHdr` are cleared;
   - a `text:` target has its placeholder text removed, and its label is kept.
   No warning. Required fields still fail when missing. A basic conversion with the default profile then exits 0.
5. **`first_h1`** (user decision). Unset means `title`. `title` takes the leading `# Heading` out of the body only when it is not redundant to keep it:
   - no front matter title: the heading becomes the title;
   - the same text as the title: the heading is a duplicate and is removed.
   A different heading stays in the body, without a warning. `heading` keeps the heading in the body and uses it as the title when there is none. `keep` changes nothing. Update HDG-05, SPEC §6.1 and the MCP guide.
6. **Typed errors** (approved contract change). Add `Error::OutputExists(PathBuf)` for an existing output and a usage variant for requests that cannot run: output is the input, already in the requested format, PDF in V2, wrong input type for the MCP tool. These replace the `io::ErrorKind::AlreadyExists` detection and the misuse of `Error::Unsupported` ("unsupported input: … is the input file"). Front ends match the variant: the CLI hint, the MCP hint, and the app dialog. The app shows its own French or English text for these errors. Engine warnings stay English with their ID.
7. **Output path before converting.** `ops::output_path(store, &ConvertRequest)` returns the path `convert` would write, with the same rules (one implementation). The app shows the exact file name and uses it as the default name in the save dialog.
8. **Profiles are not replaced silently.** `new_profile`, `import_profile` and `save_profile` fail with `OutputExists`-style errors when the id is already installed, unless `force` is set.
   - CLI `profile new/import --force`.
   - The MCP `save_profile` gets a `force` argument.
   - The app asks before replacing.
   The built-in `default` can always be overridden.
9. **MCP server info.** The server name is `formwork` and its version is the crate version. Remove `input_updated` from the MCP replies and SPEC §13: the MCP has no write-back, and item 2 keeps the values in the DOCX.
10. **Images.** Remove the ops image collision branch that duplicates `ImagePlacer::settle`. Write the placer's files as given, never replacing a file. Fix the `convert` doc so it matches SPEC §9 ("an image is never replaced").
11. **SPEC drift.**
    - §5: the repository layout lists `crates/ops/`.
    - §4 and §7: callouts (GitHub alerts) are in V1, since they are implemented.
    - §10 item 6: "else the first heading" is marked "later", not implemented.

## Acceptance

- The "Done means" checks in AGENTS.md pass. Also `cargo clippy -p formwork-app --all-targets -- -D warnings`, `cargo test -p formwork-app`, and in `app/`: `npm run check`, `npx vitest run`, `npm run build`.
- Tests, named after the pitfall ID where one exists:
  - WRD-09: a plain DOCX (built in the test, no bookmark or marker) converts to Markdown with the built-in default;
  - `--set title=X` and MCP `values` come back in the Markdown after DOCX → MD;
  - HDG-05: each `first_h1` case of item 5;
  - empty optional `cc:` and `text:` fields are cleared, with no warning and exit 0;
  - each new error variant, and its CLI exit code and MCP tool error;
  - `output_path` equals the path `convert` writes;
  - profile replacement is refused without `force`, in ops, the CLI and MCP;
  - MCP wrong input type; MCP server info.
- **Real template check.** With `samples/`: DOCX → MD of the template itself in plain mode, and MD → DOCX → MD of `samples/demo/demo.md`. Report general findings only.

## Out of scope (phase 4 or backlog)

- Internal API cleanup (making docx modules `pub(crate)`, `slug` in core, `ops::check_markdown`), and one date crate instead of two.
- Building the app in CI, and an MSRV job.
- Package file name vs profile id, limiting `open_path`/`reveal_path` in the app.
