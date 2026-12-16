# WP-177 report: the app's convert and preview run in the bundled CLI

Base `d9dbb36dc61794a21c87d4a58d7c0f2492db1690` (rebased from `1016d698` without conflict; WP-194 and the docs merged since touch no Rust), commits `6b7c76bb`, `e2c17ae8` and `cf55f873` (review fixes), branch `wp/177-convert-through-cli`. Machine: Apple M5 Pro, 18 cores, 64 GB, macOS 27.2. Release CLI and app bundle built from `1016d698` and from the branch before the rebase (`84913587`, the same code as `6b7c76bb`) in this worktree (`cargo build --release -p formwork`, `npm run tauri build -- --bundles app`), the CLI copied into each bundle's `Contents/MacOS/` and both bundles re-signed ad hoc, as in CHECK-176.

## What changed

- `formwork app-job` (hidden, `crates/cli/src/main.rs`; its name and protocol version are `formwork_ops::app_job::HELPER_COMMAND` and `PROTOCOL`, which the CLI, the app and the tests use): one JSON request on stdin (`protocol`, `version`, `job`: `convert { request, diagram_cli }` or `render_preview { id, lang, engine }`); on stdout a header line (`protocol`, `version`, and `error` when it read no job), then one answer line: `done` (the `Output` as `formwork_ops` returns it) or `failed` (`kind`: `output_exists`, `profile_exists`, `cancelled` or `other`; `subject`; `text`: the catalog `key` and `args`). The Formwork folder is the `FORMWORK_HOME` the app sets on the child, so its profiles, previews and font watch are the app's.
- The app (`commands.rs`, `profiles.rs`, `lib.rs`): `convert` and `render_preview` call `run_job` on a new `JobCli` state (the CLI installed with the app). The conversion still sends its diagrams and theme PDF to the `DiagramCli`, carried in the job, so the MER-02 and theme behaviour is the same. Warnings, the PDF failure and errors are rendered in the UI language when the answer comes back, as before. The history, openable files, write-back watch (`own_write`) and job tracking are unchanged. A missing CLI, one that cannot start, crashes (its stderr is the detail), answers for another version or answers what cannot be read fails with the new `error.helper` message ("the Formwork command line installed with the app did not answer: …" / FR), kind `other`. Nothing runs the job in process instead. A request JSON cannot hold (a path that is not UTF-8) fails with `error.helper` too, never a panic. Each helper leads its own process group (Unix), which the PDF engine it starts joins, and is listed while its job runs. When the app exits (`RunEvent::Exit`), `stop_jobs` kills the helpers still running with their engines: their process groups on macOS and Linux, their process trees (`taskkill /T`) on Windows. In process, they died with the app.
- Readable results (acceptance 4): `Deserialize` for `Text` (the key looked up in `CATALOG`, an unknown key or argument refused), `Warning` (its ID taken from the key), `Location`, `Output<T>`, `Converted`, `PdfError` and `Preview`. Only derives and impls were added; no public signature changed.
- No app dependency could be removed: `formwork-ops`, `formwork-docx`, `formwork-pdf`, `fontdb` and `image` are still used by the other commands. The linker drops the code only `convert` and `render_preview` reached: the app binary is 4.07 MB smaller.

## Measures (load = 1-minute average at the start and at the end of each run)

Method (CHECK-176 Gate 1): a temporary `FORMWORK_HOME` with synthetic profiles only (7 Word profiles, `word-1` EN+FR with the `report` theme, the others EN; `themed-1` EN+FR; LibreOffice previews made stale by a typography change; 30 history entries over `notes.md` and `report.md`; 2 pinned folders; `pdf_engine: libreoffice`), copied back before every run. The app ran in the background (`open -g -n`, `FORMWORK_TOUR=show:work`), driven through the accessibility tree (`orca computer`, background delivery, one priming snapshot). Test: idle 10 s, click Convert and wait for the whole `notes.docx`, Profiles, open and close the preview of Default, open the preview of Word 2, click "Mettre à jour l'aperçu" (a `render_preview` through LibreOffice) and wait for the package to be written, Escape. Idle 10 s, then `footprint`, `ps` RSS and `vmmap --summary` on the App process. The control makes the same moves without Convert and without the update. Footprint / RSS in MB (10^6 bytes). The runs alternate base and branch and start once the load is under 12. A run whose load ended above 18 was repeated.

| Measure (median of three) | Base | Branch | Branch − base |
|---|---|---|---|
| App footprint after a conversion and a preview render (timed series) | 47.9 | 46.2 | −1.7 |
| App RSS, same runs | 138.6 | 133.3 | −5.3 |
| App footprint, control (no conversion, no render) | 53.7 | 53.4 | −0.3 |
| App footprint, idle 10 s on the home screen (`app-memory.sh`) | 31.2 | 30.7 | −0.5 |
| Total footprint idle (App + WebKit helpers) | 99.9 | 96.0 | −3.9 |
| App binary `Contents/MacOS/formwork-app` | 29.49 MB | 25.42 MB | −4.07 MB |
| CLI binary `Contents/MacOS/formwork` | 87.67 MB | 87.71 MB | +0.05 MB |
| Bundle on disk | 114.5 MB | 110.6 MB | −3.9 MB |
| Wall time of a conversion (click to the whole DOCX) | 0.20 s | 0.20 s | 0 |
| Wall time of a preview render (click to the package written) | 2.51 s | 2.46 s | −0.05 s |
| `app-job` process, one conversion: peak footprint / max RSS | n/a | 8.4 / 20.3 MB | |
| `app-job` process, one Word preview render: peak footprint | n/a | 14.6 MB | |

Runs (App footprint / RSS, total footprint / RSS, conversion and preview time):

| Run | Load | App | Total | Conversion | Preview |
|---|---|---|---|---|---|
| idle base 1 / 2 / 3 | 8.89→8.44, 7.66→6.93, 6.41→5.66 | 37.5 / 116.6, 31.2 / 117.2, 31.1 / 117.2 | 102.5, 99.9, 96.6 | | |
| idle branch 1 / 2 / 3 | 8.44→7.66, 6.93→6.41, 5.66→5.81 | 30.7 / 112.2, 30.6 / 116.6, 31.0 / 116.4 | 96.1, 95.8, 96.0 | | |
| control base 1 / 2 / 3 | 5.81→4.53, 4.68→4.06, 10.75→8.41 | 52.3 / 145.6, 53.7 / 146.1, 53.8 / 145.7 | 145.7, 146.5, 146.3 | | |
| control branch 1 / 2 / 3 | 4.48→4.33, 3.29→11.30, 10.90→8.50 | 53.4 / 145.1, 53.1 / 145.1, 53.5 / 145.6 | 146.0, 145.8, 146.7 | | |
| test base 1 / 2 / 3 (timed) | 11.43→8.21, 6.08→5.67, 4.49→5.64 | 47.9 / 138.7, 47.9 / 138.6, 47.0 / 138.0 | 141.9, 141.7, 140.8 | 0.20, 0.21, 0.20 s | 2.75, 2.51, 2.44 s |
| test branch 1 / 2 / 3 (timed) | 8.21→6.08, 5.67→4.49, 5.64→8.84 | 46.2 / 132.9, 46.0 / 133.3, 48.9 / 135.8 | 140.1, 140.7, 142.3 | 0.22, 0.20, 0.19 s | 2.46, 2.43, 2.83 s |
| test base 1 / 2 / 3 (first series) | 4.53→4.48, 4.06→3.29, 8.41→10.90 | 52.2 / 143.7, 48.4 / 139.2, 52.2 / 143.6 | 146.3, 142.1, 145.4 | | 2.43, 2.36, 2.41 s |
| test branch 1 / 3 (first series) | 4.33→4.68, 8.50→6.25 | 47.1 / 133.3, 50.4 / 138.8 | 141.0, 144.0 | | 2.44, 3.08 s |

The first series timed the conversion only until its reserved empty file appeared, so its conversion times are left out. Its branch run 2 ended at load 42 and was discarded. The timed series repeats the test runs with the full document awaited; a base run that ended at load 20.8 was repeated.

## Observations

- After a conversion and a preview render, the branch keeps 1.7 MB less App footprint and 5.3 MB less RSS than the base (timed medians; 48.8 against 52.2 in the first series). Idle and control runs are the same within 0.5 MB, so the gain is only what in-process conversion and rendering leave behind. This matches CHECK-176's +3.4 MB.
- In both builds the test runs end below the control runs (−5.8 MB in the base). The conversion's `track_job(true)` trims the heap once the job ends, and the control runs no job.
- The app binary loses 4.07 MB (−13.8 %) without removing a dependency. Starting the CLI adds no time a run can measure: the conversion and the preview take the same time in both builds.
- The conversion engines now load only in the short-lived `app-job` process. The CLI was already in the bundle, so the bundle gets 3.9 MB smaller.
- The `app-job` process itself (`/usr/bin/time -l` on the release CLI, three runs each on a fresh copy of the home, load 10.8 to 11.8 at start): one conversion of `notes.md` peaks at 8.4 / 8.5 / 8.4 MB footprint (20.3 / 20.4 / 20.3 MB RSS) in about 10 ms of process time; one render of Word 2's preview through LibreOffice peaks at 14.6 MB footprint in all three runs, in 2.69 / 2.38 / 2.43 s. Its maximum RSS (264 MB) counts the LibreOffice child it waits for, so only the footprint is the helper's. That memory goes with the process when the job ends.
- Unmeasured: Windows and Linux (the protocol and the tests are cross-platform; the crash and version scripts in the app tests are Unix-only).

## Checks

- `cargo fmt --all`; `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo clippy --locked -p formwork-app --all-targets -- -D warnings`: clean.
- New tests: core `a_text_reads_back_from_its_json`, `a_text_of_an_unknown_key_or_argument_is_refused`, `an_output_reads_back_from_its_json`, plus `error.helper` in the EN and FR catalog cases; ops `a_conversion_reads_back_from_its_json`, `a_preview_reads_back_from_its_json`; CLI `the_app_job_helper_answers_a_conversion_and_a_preview_as_the_app_reads_them`, `the_app_job_helper_refuses_what_it_cannot_read`; app `a_conversion_and_a_preview_in_the_cli_fail_as_they_did_in_process`, `a_missing_or_broken_cli_fails_with_a_clear_message`. The app's unit-test `MockApp` now manages `JobCli` (the CLI built beside the test binary) and `FormworkHome`; its assertions are unchanged.
- Review fixes (`cf55f873`), app tests: `a_partial_result_comes_back_with_its_pdf_failure` (a theme PDF that fails beside the written web page, `pdf_error` in French), `a_large_answer_comes_back_whole` (3000 IMG-01 warnings in one answer line), `a_request_that_cannot_be_written_fails_with_a_clear_message` (a non-UTF-8 diagram CLI path, Unix), `a_running_job_stops_with_the_processes_it_started` (a helper with a child process, listed while it runs, stopped with its child, then off the list; Unix). The Windows branch of `stop_jobs` is not exercised by a test.
- `fw check WP-177` and `fw verify WP-177 --base d9dbb36d…` (fw archived from that base, `RUST_TEST_THREADS=3`), tip `cf55f873`: scope OK (13 changed paths); complete. `cargo test` 1969 passed, 9 unavailable; node 74 passed; CLI build ok; vitest 578 passed; `cargo test -p formwork-app` 142 passed, 2 unavailable. The test app of `app/src-tauri/tests/all/commands.rs` manages `JobCli` (the CLI built with the tests, through its existing `built_cli()`), so its conversions and previews run in the helper; its assertions are unchanged. `cargo clippy --locked -p formwork-app --all-targets -- -D warnings` clean. Logs: `$TMPDIR/formwork-wp177/verify/WP-177.{txt,log,json}`.

## For WP-192 (docs to update)

- `docs/spec/app.md:112` (V4 diagrams): every conversion of the app and every Word preview render now runs in the CLI's hidden `app-job` helper. A missing or broken CLI stops them with `error.helper`: diagrams are not simply left as code (MER-02 remains for a diagram helper that fails inside a running conversion).
- `docs/spec/README.md:137` (§15 memory): the WP-177 figures above.
- `docs/spec/pdf.md:18` and `docs/spec/md-to-docx.md:68`: the app's theme PDF and diagrams are now requested from the `app-job` process, which still runs the `render-theme` and `render-diagrams` helpers of the app's CLI.
- `docs/GUIDE.md:648` (CLI et IA): the app's conversions and previews need the CLI installed with it. `docs/GUIDE.md:1119` (MER-02): in the app, no CLI now means an error, not diagrams left as code.

## Open points

1. The user decides on the gain: −1.7 MB App footprint (−5.3 MB RSS) after a conversion and a preview, −4.07 MB app binary, no measured time cost.

## Retained

- Worktree `~/NAS-Lulu/Lulu/Workspace/Git_Projects/md2docx-wp-177` with `target/` and `app/node_modules` (sizes in the reply).
- `$TMPDIR/formwork-wp177/`: `tools/` (the run scripts), `logs/` (each run's `app-memory.sh` report, the TSV tables and the `app-job` answers and peaks), `verify/`, and the synthetic homes `cold`, `warm`, `stale` and `run` (about 6 MB). The two bundles were removed after the runs; the commands above rebuild them.
