# WP-165 report (implementer)

Base 961a41f1544297207f2faa88af47d9362a82bc00, tip 193af3725f60eb9dd8d5a37de4a5ecc388ea4e3a (tree edf53a0e54c0dad546eb1751e41ddebfd0d48df3), branch wp/165-release-preflight, 2 commits.

1. Changes: new `scripts/release-preflight.sh <version> <folder> [<evidence>]`. It needs only bash and Node (git with evidence): no jq and no OpenSSL (coordinator answer 1). It derives the 16 files from `release_names` in `scripts/package-paths.sh`, which `write-latest-json.sh` (now Node, not jq) shares; its latest.json equals the base script's apart from `pub_date`. Sourcing package-paths.sh has no side effects now. Checks: exact set of regular files, `.sha256`, four minisign "ED" signatures (key ID, Ed25519 of the BLAKE2b-512 and of the trusted comment, `version:<v>`), latest.json version, notes, pub_date, exactly six platforms with URL and signature routes.
2. Evidence: 8 runs (ci-linux/macos/windows, package-macos/windows/linux, word-macos/windows) and 5 installs keyed by package, each `pass` on the release source with a report, and each install bound to the package's SHA-256. Cargo.toml at source = version. The tag, or HEAD when there is no tag, must be the source or add only CHANGELOG.md (the changelog-only tagging step). RELEASE.md shows a complete 4.14.0 example, and a test pins it to the required records (answer 2).
3. `publish-github-release.sh [--dry-run] <version> <folder> <evidence>` runs the preflight before any gh call. `--dry-run` calls gh not at all. RELEASE.md §4–6 updated. The `.app.tar.gz` content check stays manual (answer 3).
4. Tests (`scripts/fw/release.test.mjs`, 4 tests, about 3 s, skipped only on Windows): valid set; 21 folder cases (missing, extra, link, other version, signature bound to another version, altered package, update file and trusted comment, other key, same-ID key, routing, platform set, notes, non-JSON); 7 evidence cases (failed, absent or other-file install, pending, no report, other commit, older source); a tag with a non-CHANGELOG change. The mocked gh gets 0 calls in the rehearsal and on refusals. A control run shows the mock records real calls. Mock jq and openssl write to the same log, so the empty log proves the scripts never call them. Disabling the signature, file-set or source checks makes the tests fail.
5. Evidence (tip 193af372): `fw verify` complete in 227 s (load 14.5 at start, RUST_TEST_THREADS=3). rust 1910 passed, 9 unavailable (env skips); tooling 57 passed, the 4 release tests included; cli ok; npm 513 passed; app 134 passed, 2 unavailable. `fw suite scripts` ok (ShellCheck 0.12.0, actionlint 1.7.12). `fw check` OK before and after both commits. Logs: evidence-2/WP-165.{json,txt,log}, evidence-2/CI-scripts.*, verify-2.out. The first-tip run (8e81b570) is in evidence/ and verify.out.
6. Open: the release tests have not run on the Linux CI image yet. They need only bash, git, coreutils and Node 24, so they should run, not skip, in CI/tooling after the push.
7. Cleanup: removed the downloaded linters, the archived fw and all test temp folders. Kept: this scratch folder (evidence 332 KB and evidence-2 288 KB), worktree target/ 11 GB, app/node_modules 107 MB.

## Independent review

# WP-165 review: PASS

Revision: tip 193af3725f60eb9dd8d5a37de4a5ecc388ea4e3a, tree edf53a0e54c0dad546eb1751e41ddebfd0d48df3, base 961a41f1544297207f2faa88af47d9362a82bc00, branch wp/165-release-preflight, clean worktree before and after. fw archived from the base.

## Checks run
- fw context OK; fw check: "WP-165 scope OK (6 changed paths)". All six paths are in Owns.
- fw verify (RUST_TEST_THREADS=3), 171 s: cargo test 1910 passed, 0 failed, 9 unavailable (env skips); node tooling 57 passed, 0 unavailable (includes the 4 release tests, not skipped); cargo build ok; npm 513 passed; app 134 passed, 2 unavailable. Files: WP-165.json/txt/log, verify.out here.
- fw suite scripts (ShellCheck 0.12.0, actionlint 1.7.12 present on PATH): CI-scripts partial result, exit ok (CI-scripts.*).

## Acceptance, my own harness (own disposable keys, synthetic packages, mock gh; not the author's tests)
1. 16 files derived from release_names; valid set passes. Altered package fails (sha256 and sig). Signature from another key with the same key ID fails, even when latest.json is regenerated to carry it. Extra file and missing latest.json fail. Wrong version fails. The changelog-only tag step passes; a tag with another changed file fails. Pubkey is read from tauri.conf.json.
2. Evidence: valid record OK. Failed install, wrong source commit, and unknown source commit are refused. Notes mismatch with CHANGELOG is caught.
3. Mock gh: zero calls in --dry-run and when the preflight refuses (failed install, missing evidence arg). Control: the real path with valid evidence does call gh (view, api, release create).
4. No bypass: publish-github-release.sh runs the preflight unconditionally before any gh call; no env var or flag skips it (tried FORMWORK_SKIP_PREFLIGHT and SKIP_PREFLIGHT; grep finds no env reads). Evidence is self-attested JSON, accepted by the coordinator.
5. write-latest-json.sh output: byte-identical to the base jq script on a synthetic folder apart from pub_date.
6. package-macos.sh and package-linux.sh use none of the home/cargo_home/rustup_home variables that package-paths.sh no longer sets at source time.

## Findings
None blocking.

## Unavailable
Linux CI image run of the release tests (the author's open point); the .app.tar.gz content check stays manual by decision. Windows skip by design.
