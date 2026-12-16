# WP-187a report

Branch `wp/187a-conversion-options-app`, rebased onto base `4c9982d5ed8df2d04210b2e34a5c88ceb52f2db4` (first base `23db5761`; no conflicts), work tips `89050af2` (first review), `286e9bf6` (FIX round 1) and `cec04733` (item 6, before the rebase hashes changed: see `git log`).

## Result

1. **Request fields.** `ConvertRequest` (`api.ts`) has `skip_layout`, `skip_typography`, `math`, `mermaid`. `choiceFields` (`convert.ts`) sends them only for a Markdown input and only when set; a Word input gets `output` at most, so never `PDF-10.options-unused`.
2. **Work screen.** New `ConversionOptions.svelte`, closed by default ("n changed" while closed), placed in `OutputSection` (new `options` snippet) between the planned files and Convert. Rows: PDF engine (Default with the name that applies, Automatic, the engines Settings' probe found, Theme when the PDF row switches; only while a PDF from Word is written), layout off, typography off (Profile: on/off | Off), formulas and Mermaid (Profile: on/off | On | Off), output name or path. Reset when another file is chosen, kept on a profile or language change. Choosing Theme or a Word engine moves the PDF source of the output row, and the row clears a disagreeing engine.
3. **Styles list.** Tauri command `template_styles` (`commands.rs`, `lib.rs`) wraps `formwork_ops::template_styles`; `api.templateStyles`; the Advanced tab's styles fields are `SuggestInput`s listing the template styles of the role's kind (`RoleRow.kind`, `styleNames`), a typed name stays possible and a name the template lacks says so (TPL-15). A profile not installed yet has no list.
4. **WP-188 notes.** `setOption` keeps a whitespace-only `author_separator` (only `""` unsets it); the stray `setThemePdf` call in `advanced.test.ts` is gone.
5. **Texts and spec.** `options.*` and `advanced.styleAbsent` in `en.json` and `fr.json`; `docs/spec/app.md` (Work screen, new "Options of one conversion" paragraph, Avancé).

## FIX round 1

1. Bare output name: `placedOutput` joins it to the output folder shown (`/` or `\\` as the folder uses); a path stays as typed. Tested both.
2. Wrong extension: `outputExtensions` and `wrongExtension` mirror ops `ensure_extension`; the options area shows an inline alert with the extensions that fit, at once. Tested.
3. Defaults test asserts per row (engine, layout, typography, formulas, Mermaid, output).
4. `freshChoices()` replaces `NO_CHOICES` (no longer exported) and is what a new file calls; tested.
5. The engine default reads Settings, then the document's `pdf_engine`, then the profile's. "Profil : non" became "Selon le profil (non)" / "Profile default (off)". Front matter `math` and `mermaid`: see item 6.
6. `fw check` OK (17 paths); `fw verify` at `286e9bf6`, tree `cb52489b`: cargo 1960, node 74, npm 566, app 136; clippy clean. Screenshot retried once: the screen was still locked.

## Item 6 (math and Mermaid defaults)

`DocumentChoice` (`crates/ops/src/convert.rs`) carries `math` and `mermaid` from the front matter `formwork:` keys, left out of the JSON when unset, so the `document_choice` test of `app/src-tauri/tests/all/commands.rs` (outside Owns) still holds unchanged. `OpenedFile` keeps them; `switchDefault` gives the options area the document's value as the default, labelled "Document default (on|off)" / "Selon le document (oui|non)", else the profile's. Tests: ops unit `document_choice_carries_the_front_matter_math_and_mermaid`, Vitest `switchDefault` and the options rows. `fw check` OK (19 paths); `fw verify` from the new base: cargo 1962, node 74, npm 568, app 136; clippy workspace clean. The earlier open point on math and Mermaid is closed; the screenshot is still missing (screen locked).

## Tests

Vitest: `convert.test.ts` (defaults send nothing, Markdown options only for Markdown, output trimmed, engine list, source of an engine), `conversion-options.test.ts` (closed by default, count, profile values as defaults, Markdown rows only for Markdown, engine only with a PDF), `advanced.test.ts` (style names by kind, space separator), `api.test.ts` (`template_styles`). Rust: `the_styles_of_a_variant_template_are_listed` (command through the mock app, PRF-08 failure for a language without a template).

## Evidence

- `cargo clippy -p formwork-app --all-targets -- -D warnings`: clean. `cargo test -p formwork-app` (3 threads): 68 + 70 passed. `npm run check`: 0 errors, 0 warnings.
- `fw check WP-187a` (fw archived from the base): scope OK, 16 changed paths. `fw verify WP-187a --base 23db5761…` at tip `89050af2`, tree `3af7e345`, 3 test threads: complete in 299.6 s; cargo test 1960 passed, node 74, `cargo build -p formwork` ok, npm test 562, app tests 136 (2 unavailable).

## Open points

- No screenshot: the app started with a temporary `FORMWORK_HOME` and the Vite dev server, but the Mac screen was locked (twice), so Orca could not see or click the window. The reviewer can open the area by hand; the SSR test shows its markup.
- "Reset on a new file" calls `freshChoices()` in the new-session block of `ConvertWork.svelte`; the function is tested, the call site is not (no screen harness).
- The output name is sent as typed (trimmed); a wrong extension fails in ops with its message, shown in the banner.

## Cleanup

Scratch, temporary home, documents and the archived fw removed; the dev server and the app I started are stopped. Retained: worktree `target/` 13 GB, `app/node_modules` 115 MB.

## Independent review

## WP-187a review: FIX

Revision: review tip 2c18f8ed (work tip 89050af2), base 23db5761, tree f2f1a48b.

### Evidence
- fw check WP-187a: scope OK (17 paths).
- fw verify WP-187a (fw from base, 3 threads, temp FORMWORK_HOME): complete 251.9 s; cargo 1960 pass / 9 unavailable; node 74; npm 562; formwork-app 136 (2 unavailable).
- clippy -D warnings on formwork-app: clean. Test the_styles_of_a_variant_template_are_listed: ok.
- Visual check: PENDING. The screen is locked (CGSSessionScreenIsLocked true). No retry.

### Acceptance
1 ok (convert.ts choiceFields: Markdown only, only when set; DOCX gets output only). 2 ok except finding 1. 3 ok. 4 ok. 5 ok except weak default test (finding 3).

### Findings
1. ConversionOptions.svelte output row and convert.ts choiceFields: a bare name such as "report.docx" is sent as `output` unchanged. ops uses `output` as-is (crates/ops/src/convert.rs:462, 931), so it is relative to the app process cwd, not to the chosen output folder, though the hint says "A name or a full path" and the planned-files rows show the folder. Scenario: type "report.docx" with the folder "Modify…" set; the file lands in the cwd (or fails on a bundled app). Fix: join a bare name (no separator) to chosenFolder/Settings folder in the app (testable, in convert.ts), or say "full path" only.
2. ConvertWork.svelte:~373 outputPaths error: a wrong extension (e.g. out.pdf with Word on) empties the planned list silently; the error only shows after Convert. Acceptable but not guided; the trimmed path outside the folder is accepted as written (expected).
3. conversion-options.test.ts "shows the profile's values": asserts "Profile: on" and "Profile: off" anywhere in the page, so it does not tie a default to its row (a swap of layout and typography would pass). Assert per row.
4. Reset on new file (ConvertWork.svelte, `choices = { ...NO_CHOICES }`) is untested. One line, but it is the acceptance "reset on a new file" with no Vitest. Move the session-start state into a small function in convert.ts (e.g. `freshChoices()`), or test the screen's session switch; recommend at least a test that the reset keeps the engine out of a new Word input.
5. Minor: engineDefault (ConvertWork.svelte) ignores a document front matter or file engine, so "Default (X)" can differ from the engine used. FR "Profil : non / Non" reads ambiguously for the layout row.

### Checks without findings
- Engines: only those the probe found (all while unknown); Theme only for Markdown with word+theme; a choice for the other source is cleared.
- Styles: command wraps ops, list filtered by kind, typed name possible, absent name warns (TPL-15). Space-only author_separator written (setOption), setThemePdf call removed.
- EN/FR keys present for all options.* and advanced.styleAbsent. Spec §14 (docs/spec/app.md) updated and matches the code.

## Round 2 (base 4c9982d5, tip 7a93a981, tree 39139cde): PASS

Evidence: fw check scope OK (19 paths). fw verify (fw from new base, 3 threads, temp FORMWORK_HOME): cargo 1962, node 74, npm 568, formwork-app 136 (2 unavailable), all ok (verify2.log). clippy -D warnings on formwork-app clean.

Round 1 findings
1. Bare name: fixed. placedOutput joins a name without separator to the output folder (convert.ts, folder = chosen, else base, else input folder); tested.
2. Extension: fixed. wrongExtension mirrors ensure_extension (document first, else PDF, else page; Word input md/markdown); shown inline with role=alert and aria-invalid; tested.
3. Per-row defaults test: fixed (row() helper).
4. freshChoices(): fixed, used in ConvertWork; tested not to share the object. The call site itself is still untested, acceptable.
5. Engine default: now Settings, then document (Markdown only), then profile, matching pdfChoice and ops. FR "Selon le profil (...)" replaces the ambiguous wording.

Item 6: DocumentChoice gains math/mermaid as Option<bool> with skip_serializing_if, so the JSON is unchanged when unset (app command exact-JSON test untouched). The only struct literals are in ops (updated); TS fields are optional, mapped to null in work.svelte.ts (both openFile and reconvertFile). Rust test document_choice_carries_the_front_matter_math_and_mermaid covers set and unset. Defaults now show the document's value and say it comes from the document (switchDefault, tested).

Visual check: PENDING. The screen is unlocked now and the app (dev build, temporary home) launched, but orca computer could not click or type in the background (the dialog needs foreground input); --restore-window would take over the user's screen, so I did not use it. Dev server and app stopped; temp files removed. The user's installed Formwork.app was left alone.
