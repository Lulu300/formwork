# FIX-61: the `dependencies` CI job fails on the `notify` licences (Sonnet)

Goal: the `dependencies` job of `ci.yml` is green on `main` again, with the licences WP-131a brought in reviewed and listed.

Read:
- AGENTS.md (Done means);
- `deny.toml` `[licenses]`, `about.toml`, `THIRD_PARTY.md` "Dependencies", `scripts/notices.mjs` (header comment) and the `dependencies` job in `.forgejo/workflows/ci.yml`.

Owns: `deny.toml`, `about.toml`, `THIRD_PARTY.md`, `THIRD_PARTY_NOTICES.txt`.

## The failure

Since WP-131a was merged (run 1104), `cargo deny --workspace check advisories licenses` rejects three crates of `formwork-app`: `notify` 8.2.2 (`CC0-1.0`), `inotify` 0.11.5 and `inotify-sys` 0.1.8 (`ISC`). Both licences are permissive (ISC is MIT-like; CC0-1.0 is a public-domain dedication with a fallback licence) and Formwork may ship them: coordinator review, 2026-12-12.

## Deliver

1. Add `ISC` and `CC0-1.0` to `deny.toml` and `about.toml`, keeping the lists sorted.
2. A short `THIRD_PARTY.md` entry under "Dependencies" naming the crates, their versions, the licences and why they are there (the app's file watch), in the style of the other entries.
3. Regenerate `THIRD_PARTY_NOTICES.txt` with `scripts/notices.mjs` (cargo-about 0.9.3 as in CI; install it in a `mktemp -d -t formwork-XXXX` folder and remove it after) so that `node scripts/notices.mjs --check` passes.
4. Note the yanked-crate warnings `cargo deny` prints (`pin-project-lite`, `serde`): do not update them here, list them in the report.

## Acceptance

- `cargo deny --workspace check advisories licenses` and `node scripts/notices.mjs --check` pass locally (give the output's last lines).
- The `dependencies` job is green on the branch: dispatch `ci.yml` with `jobs: linux` and give the run number, or say it is still queued after 4 minutes.
- Branch `fix/61-notify-licences` from `main`, worktree `../md2docx-fix61`. Report in at most 10 lines. Keep the worktree for the verifier; clean up anything else.
