# AUDIT-108: repository and history audit for the public GitHub mirror (Opus)

Goal: tell the user, with evidence, whether this repository and its whole history can be mirrored publicly on GitHub, and what must change first. Report only: no commit, no history rewrite, no push.

Read:
- AGENTS.md, including Private files;
- `docs/work/STATUS.md`: "User decisions" and the AUDIT-108 row;
- `LICENSE*`, `THIRD-PARTY*` or notice files, `scripts/notices.mjs`, `deny.toml` if any, the `license` fields of the crates and `app/package.json`;
- `.forgejo/workflows/` and `docs/RELEASE.md` "CI machines".

Owns: nothing. Work in a fresh `git clone --mirror` of `origin` in a `formwork-` temp folder (all branches and tags, not only `main`), removed at the end.

User decisions (2026-12-08, word for word): "je veux bien qu'on mette dans le prochain lot, en fin du prochain lot, l'audit complet pour que ça puisse nous débloquer le miroir GitHub avec les mises à jour automatiques."

The user's real organization name: take it from the file name in `samples/` (the word after `Template-`) and search for it case-insensitively, also split or in other forms (lower case, accents, a profile id made from it). Never write it in your report: say "the organization name".

## Deliver

A table: area, finding (file and commit, or "none"), severity (blocker, should fix, note), suggested fix. Cover at least:

1. **Organization name** in every blob, path, commit message, tag message and author field of the whole history (`git rev-list --all`, `git log --all --format=…`, `git grep` over each tree, or `git cat-file --batch-all-objects`).
2. **`samples/` content**: any blob of `samples/` ever committed, and any file whose text or bytes match a file in `samples/` (hashes, distinctive strings).
3. **Secrets**: tokens, keys, passwords, private URLs with credentials, `.env`-like files, in every blob of the history. Use pattern searches (and `gitleaks` only if already installed; install nothing).
4. **Personal data**: author and committer names and e-mail addresses (list the distinct ones, counted, without judging which are fine: the user decides), home paths (`/Users/<name>`, `C:\Users\<name>`), host names of the home network, machine names, the Forgejo host, in files and messages.
5. **Licences and notices**: a licence file at the root and its match with the crates' `license` fields; vendored code (`easydoc-math`, fonts, any copied file) with its licence and notice kept; the third-party notice in installers; fonts' licences (OFL) present.
6. **Private infrastructure in files** that would be public: CI workflows naming home runners, internal hosts, registry, `docs/work/` (briefs, STATUS, archive) and memory-like notes: list what would expose, and whether `docs/work/` should be in the mirror at all.
7. **Large files** in history (over 5 MB), which a GitHub mirror refuses or warns about (100 MB hard limit).
8. **What "automatic updates" will need from the repo** only as far as the audit sees it (for example a public release location); no design.

End with a short verdict: mirror as is / mirror after the listed fixes / needs a history rewrite, and the order of fixes.

## Acceptance

- Every area has a result with the command that shows it.
- **Never write** the organization name, secret values or full e-mail addresses in the report: mask them (`l***@s***.fr`).
- Never touch the installed app, the real Formwork folder, Word, VMs or `docker`. No push, no rewrite, no new remote.
- Report: the table and the verdict, then at most 15 lines (open points, cleanup). Clean up per Disk hygiene.
