# WP-187a report

Branch `wp/187a-conversion-options-app`, base `23db5761ddfc8750db9986fcd9f53b4691fd7598`, work tip `89050af2e44e7fb600ac45de33b2670fecaf3e75`.

## Result

1. **Request fields.** `ConvertRequest` (`api.ts`) has `skip_layout`, `skip_typography`, `math`, `mermaid`. `choiceFields` (`convert.ts`) sends them only for a Markdown input and only when set; a Word input gets `output` at most, so never `PDF-10.options-unused`.
2. **Work screen.** New `ConversionOptions.svelte`, closed by default ("n changed" while closed), placed in `OutputSection` (new `options` snippet) between the planned files and Convert. Rows: PDF engine (Default with the name that applies, Automatic, the engines Settings' probe found, Theme when the PDF row switches; only while a PDF from Word is written), layout off, typography off (Profile: on/off | Off), formulas and Mermaid (Profile: on/off | On | Off), output name or path. Reset when another file is chosen, kept on a profile or language change. Choosing Theme or a Word engine moves the PDF source of the output row, and the row clears a disagreeing engine.
3. **Styles list.** Tauri command `template_styles` (`commands.rs`, `lib.rs`) wraps `formwork_ops::template_styles`; `api.templateStyles`; the Advanced tab's styles fields are `SuggestInput`s listing the template styles of the role's kind (`RoleRow.kind`, `styleNames`), a typed name stays possible and a name the template lacks says so (TPL-15). A profile not installed yet has no list.
4. **WP-188 notes.** `setOption` keeps a whitespace-only `author_separator` (only `""` unsets it); the stray `setThemePdf` call in `advanced.test.ts` is gone.
5. **Texts and spec.** `options.*` and `advanced.styleAbsent` in `en.json` and `fr.json`; `docs/spec/app.md` (Work screen, new "Options of one conversion" paragraph, Avancé).

## Tests

Vitest: `convert.test.ts` (defaults send nothing, Markdown options only for Markdown, output trimmed, engine list, source of an engine), `conversion-options.test.ts` (closed by default, count, profile values as defaults, Markdown rows only for Markdown, engine only with a PDF), `advanced.test.ts` (style names by kind, space separator), `api.test.ts` (`template_styles`). Rust: `the_styles_of_a_variant_template_are_listed` (command through the mock app, PRF-08 failure for a language without a template).

## Evidence

- `cargo clippy -p formwork-app --all-targets -- -D warnings`: clean. `cargo test -p formwork-app` (3 threads): 68 + 70 passed. `npm run check`: 0 errors, 0 warnings.
- `fw check WP-187a` (fw archived from the base): scope OK, 16 changed paths. `fw verify WP-187a --base 23db5761…` at tip `89050af2`, tree `3af7e345`, 3 test threads: complete in 299.6 s; cargo test 1960 passed, node 74, `cargo build -p formwork` ok, npm test 562, app tests 136 (2 unavailable).

## Open points

- No screenshot: the app started with a temporary `FORMWORK_HOME` and the Vite dev server, but the Mac screen was locked, so Orca could not see or click the window. The reviewer can open the area by hand; the SSR test shows its markup.
- "Reset on a new file" is the one line `choices = { ...NO_CHOICES }` in the new-session block of `ConvertWork.svelte`, not covered by a Vitest (the screen has no test harness).
- The output name is sent as typed (trimmed); a wrong extension fails in ops with its message, shown in the banner.

## Cleanup

Scratch, temporary home, documents and the archived fw removed; the dev server and the app I started are stopped. Retained: worktree `target/` 13 GB, `app/node_modules` 115 MB.
