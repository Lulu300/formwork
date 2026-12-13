# Advisory code quality comparison

Run from the repository root with Node and Git. The two arguments are full commit IDs. This example compares the integration baseline with the wave 2 tip.

```sh
node scripts/fw/quality.mjs \
  e188ff0784333a2bbd884b4fabb7b9824ad9d607 \
  88cfe775b7f1b75a70bc72e962618c12b04e8768
```

The JSON starts with counts. Inspect `base.unavailable` and `tip.unavailable` before interpreting zeros. Filter `findings` by `change` for the locations and values on each side. Findings always exit zero. Invalid IDs, Git errors, empty scope, nonregular sources, invalid UTF-8, NUL bytes or exceeding the 64 MiB Git output limit give a nonzero exit without a report. This runs independently of verification, Clippy and the web checks.

## Wave 2

| Finding | Base | Tip | Added | Worsened | Unchanged | Improved | Resolved |
|---|---:|---:|---:|---:|---:|---:|---:|
| Duplicate groups | 22 | 22 | 0 | 0 | 22 | 0 | 0 |
| Functions with at least 10 branch tokens | 216 | 226 | 10 | 0 | 216 | 0 | 0 |
| Potentially unused exports | 62 | 62 | 0 | 0 | 62 | 0 | 0 |
| Rust dead-code suppressions | 33 | 33 | 0 | 0 | 29 | 4 | 0 |

Both commits contain the identical 13-line `has_footnote` at `crates/docx/src/html_table.rs` lines 200–212 and `crates/html-writer/src/writer.rs` lines 1115–1127. All ten new branch findings are in `scripts/fw`, including `runChecks` (33) and `gate` (32). Four suppressions gained reasons. All 62 export candidates have another mention in their own file. Review visibility and callers before considering any change.

The corrected comparison identifies `mod common` behind `#[path]` in the DOCX examples `controls.rs`, `marks.rs` and `page_numbers.rs` on both sides. Only these three targets and their IDs changed. Counts and scores stayed the same.

## Coverage

Git lists committed paths and reads only selected regular blobs by ID with lazy fetching and replacement objects disabled. No checkout, installation or execution of the compared code is needed. The 503 baseline files and 513 tip files include tests and examples.

- Both sides include 249 Rust files under `crates` and `app/src-tauri`, 109 TypeScript and 125 Svelte files under `app/src`, and two app JS configs. Node tooling in `scripts` grew from one to ten MJS files. JS and TS tooling are also eligible.
- Duplicate analysis alone covers shell (14 to 15 files including `fw`), PowerShell (two including the installer) and AWK (one). Unsupported tools appear separately on both sides, namely the NSIS hook and the schema XSL transform. Other assets, workflows, manifests and styles are outside scope.
- The path filter excludes samples, the vendored `crates/math`, vendor and third-party directories, dependency and build trees, generated paths, minified JS and declaration files. New third-party or generated sources in ordinary source paths require updating the filter.
- Recognized function bodies grew from 5,885 to 5,943 and eligible export declarations from 1,032 to 1,045. Both sides list 11 Rust declarations without recognized bodies separately. No compiler, platform build, semantic reachability or type analysis runs.

## Reading the signals

An ID uses the category and a content hash for clones, or path and symbol or suppression target for declarations. Repeated keys use occurrence order. Line numbers are locations only. A higher value worsens an existing finding. A lower value improves it. Missing sides are `null`, including threshold crossings. Renames, reordered namesakes and changes to a clone's first window can appear as resolution and addition.

- **Duplicate blocks.** Compare 13 consecutive nonblank lines after trimming each line. Keep comments and literals. Merge adjacent matching windows by extending a shared prefix. Hash the first window with SHA-256. Value is matched length times extra copies. Boilerplate and overlapping runs can inflate this estimate. Edits inside a window can hide near matches.
- **Function complexity.** Count `if`, `for`, `while`, `&&`, `||` plus Rust `loop` and `=>` or JS/TS `case` and `catch`. Report at 10 tokens as a review prompt. This lexical count includes nested code. Named `fn` and `function` declarations use same-line or aligned closing braces. Arrows, JS methods, unusual formatting and syntax inside macros, regexes, strings or Svelte markup can escape or distort the count.
- **Potentially unused exports.** Look for column-one named JS/TS exports and Rust `pub(crate)` or `pub(super)` items whose name appears in no other scanned code file. Score 1 for local mentions, 2 for the declaration alone. Count imports, re-exports, registration and Svelte template or component mentions conservatively. Skip unrestricted Rust APIs, recognized cfg and Tauri command attributes, common platform files, routes, index/API modules and component exports. Unrelated names can hide unused exports. Dynamic access, external callers and conditional compilation can explain apparent nonuse.
- **Dead-code suppressions.** Count explicit Rust `allow` or `expect` clauses naming `dead_code`. Inner attributes target the module. For outer attributes, skip stacked attributes such as `#[derive(Debug)]` and `#[path]` to identify the following item. Unrecognized targets, including intervening attributes with nested square brackets, appear in `unavailable`. Score 1 inside `cfg_attr` and 3 otherwise, plus 1 when that same clause lacks a `reason`. A sibling lint clause has no effect. This ranks wider scope ahead of missing explanation. The check cannot determine whether a target is dead, a condition holds or a reason is adequate. Broad lint groups and compiler flags are outside this check.
