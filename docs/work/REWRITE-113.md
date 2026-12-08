# REWRITE-113: rewrite the history once, then clean the server (Opus)

Goal: no past commit, tag or message on Forgejo shows a private detail or an old colour taken from the company's brand, so the GitHub mirror (WP-114) can copy everything. Today's tree stays byte for byte the same.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: both "User decisions" sections;
- `docs/work/WP-110.md`, `docs/work/CHECK-112.md` and the files in `../formwork-rewrite/` (`replacements.txt`, `colours.txt`, `paths.txt`, `scan.py`, `verify.tsv`); read `scan.py` before running it, with `python3 -I`;
- the 2026-11-19 rewrite in `docs/work/archive/STATUS-history.md` (search "History rewritten").

Owns: the Forgejo repository's refs and its server-side storage (this repository only), the main checkout's `main` after the rewrite, one docs commit mapping old hashes (step 6), and `../formwork-rewrite/`.

User decisions, word for word:
- 2026-12-08, plan with the force-push: "Approuvé (Recommended)"; the `--help/` folder: "Oui, le retirer (Recommended)".
- 2026-12-08, old binary versions of the default template and its previews: "Remplacer partout (Recommended)": in every past commit they become today's version.
- 2026-12-08, server cleanup as on 2026-11-19 (reflogs expired, `git gc --prune=now`, this repository only), without asking again: "Oui, comme en novembre (Recommended)".

Access: the host is in `git remote get-url origin`, the API token in `security find-generic-password -s formwork-forgejo-api -w` (never printed), the home server through the fleet inventory skill. Never write the host, an original value or an old colour in a commit, a file in the repo, your report or a message.

## Deliver

1. **Preconditions.** `git ls-remote origin` lists only `main` and the tags (no other branch, no `refs/pull/`); no Formwork CI job running; `git worktree list` shows only the main checkout; it is clean. Note `main^{tree}` and the tag list.
2. **Backup.** `git clone --mirror` of origin to `../formwork-rewrite/backup-pre-rewrite.git`. Keep it until the user says otherwise.
3. **Rewrite** a fresh mirror clone in a `mktemp -d -t formwork-XXXX` folder with `git filter-repo` (through `uvx`, no permanent install): `--replace-text` and `--replace-message` with `replacements.txt` and `colours.txt` joined, `--path=--help/ --invert-paths`, and a callback that replaces every past version of `profiles/default/template.docx` and of the default profile's preview pictures with today's blob (a past preview path that no longer exists is dropped). Any other binary file that CHECK-112's diff changed is handled the same way.
4. **Checks before pushing:** `main^{tree}` unchanged; the same tag names; `scan.py` and a search for every left side of both lists over all objects, zip parts and messages: zero hits; no old template or preview blob left; author e-mails unchanged; `--help/` gone; `cargo test` on the rewritten `main` in a worktree.
5. **Push.** If `main` is protected against force pushes, lift it through the API for the push and restore it right after. `git push --force origin 'refs/heads/*:refs/heads/*' 'refs/tags/*:refs/tags/*'`. Then every Forgejo release (API) still has its tag, now on the new commit, and its assets. Reset the main checkout to the new `origin/main`.
6. **Old hashes in docs.** With filter-repo's `commit-map`, replace the short and full hashes quoted in `docs/`, `CHANGELOG.md` and `AGENTS.md` by the new ones, in one commit `docs: map commit hashes after the history rewrite`, pushed to `main`.
7. **Server cleanup**, this repository only, as on 2026-11-19: expire its reflogs and run `git gc --prune=now`; check that the old `main` tip and one old blob that held a private value are no longer readable (`git cat-file` on the server); the code search indexer stays off.
8. **Final scan:** a fresh `git clone --mirror` of origin, the step 4 searches again: zero hits.

## Acceptance

- Every step has evidence (counts, ref names, commands), never a value.
- If any step 4 check fails, stop before pushing and report.
- Never touch another repository on the server, the installed app, `/usr/local/bin/formwork`, the Formwork config folder or `samples/`.
- Report in at most 15 lines: results per step, the backup's path and size, and what you removed. Remove the temp folders; keep `../formwork-rewrite/`.

## Round 2 (2026-12-08)

Round 1 stopped at step 4, before any push: six colour rules still matched inside three DOCX test fixtures. FIX-45 recoloured them on `main`. Run again from step 1 with the same backup (take a new one only if `main` moved past it, which it did: keep both). The step 3 callback also gives every past version of those three fixtures today's blob (`crates/docx/tests/data/mth-03-word-equations.docx`, `crates/docx/tests/data/quo-05-alerts-written-by-3.0.1.docx`, `tests/fixtures/mer/MER-01-word-saved/expected.docx`). The step 4 scan opens zip parts, as round 1 did.
