# CHECK-105: re-check old findings on 4.4.1 (Sonnet)

Goal: know which old findings are still bugs on 4.4.1, so that FIX-44 fixes only real ones. Report only: no fix, no commit.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/work/STATUS.md`: the CHECK-105 row and "Old findings to re-check";
- `docs/work/archive/UI-AUDIT-303.md` N1 to N3 (lines 240–250);
- `docs/work/V4.md` "From the FIX-29 verification (2026-12-02)";
- for the override rules: the memory note quoted below, `docs/work/V4-layout-proposal.md` §3, §4 and §8, `docs/spec/` sections on layout rules and bake (`docs/spec/README.md` says which file), and the CHANGELOG 4.0.0 and 4.1.0 entries.

Owns: nothing in the repository. Work in a detached worktree `../md2docx-check105` at `main` (`git worktree add --detach`), removed at the end.

Template override rules, the user's idea of 2026-11-23 (memory note, quoted): "tables autofit to their content; a page break after the TOC; page breaks before or after chosen heading levels; more generally, any small Word layout setting an organization may not have defined. [...] set in the profile; [...] detect first whether the template already does it, and apply the rule only when needed; write it in the DOCX only, never needing Word to convert; ideally, a 'bake into the template' action that rewrites the profile's template with the rules."

## Deliver

1. **Each old finding** (N1, N2, N3, and the six FIX-29 verification lines in V4.md, not only the three STATUS names): `still a bug` with exact steps (CLI on synthetic files in a temporary `FORMWORK_HOME`, or the file and line in `app/src/` and the user path that reaches it), or `gone` with the commit (`git log -S`) or the test that shows it. For app items, read the code and run vitest if it helps; a throwaway test is fine but is not committed.
2. **Override rules**: a table of each rule and requirement above and of each item in §8, with `shipped` (where: spec §, CLI command, app place), `partly` (what is missing) or `missing`. Say whether "detect first" is done for every rule.
3. For each `still a bug` and each gap: a one-line fix idea, the files it would touch, and a size (S, M, L).

## Acceptance

- Every listed finding has a verdict with evidence; no verdict from memory alone.
- **Never touch** the installed app, `/usr/local/bin/formwork` or the real Formwork folder.
- **Never start Word**: use `--pdf-engine libreoffice` or a theme for any PDF.
- **Never take over the Mac**: no app launch except `scripts/app-screenshots.sh` (background), no clicks or keys.
- **Do not use** VMs, `docker` or `rustup`.
- Never write names or content from `samples/`, nor the real organization name.
- Report: the two tables, then at most 15 lines (open points, cleanup). Clean up per Disk hygiene.
