# FIX-54: French dates write the first of the month "1er" (Sonnet)

Goal: in French, a date shown with a day `d` and a month name writes the first of the month `1er` (`1er septembre 2026`), as French Word does, so a date picker Formwork fills keeps its `w:fullDate` when Word saves the file again.

Read:
- AGENTS.md;
- PITFALLS FMT-07 (`docs/pitfalls/FMT.md`), TPL-26 and TPL-37 (`docs/pitfalls/TPL.md`);
- SPEC §6.2 dates (`docs/spec/front-matter.md`);
- `crates/core/src/front_matter.rs`: `format_date`, `apply_date_format`, `read_date`, `first_of_month`, and their tests.

Owns: `crates/core/src/front_matter.rs` and its tests, test expectations elsewhere that show a French first of the month, the FMT-07 row, the SPEC §6.2 sentence on displayed dates, a CHANGELOG `[Unreleased]` line.

User decision (2026-12-11), word for word: "je veux bien que tu fasses le fix du 12 septembre" (the open point from WP-128: French Word writes the first of the month "1er septembre 2026" where Formwork writes "1 septembre 2026"; at its next save Word drops that date picker's `w:fullDate`; the text still reads back).

## Deliver

1. **Check Word first** on the Windows VM (`ssh -o BatchMode=yes vm-windows`, Word LTSC 2024 fr-fr through COM; rules in `docs/work/STATUS.md` Notes), synthetic files only: what a French date picker shows for the 1st of a month with `d MMMM yyyy`, `dd MMMM yyyy`, `dddd d MMMM yyyy` and `d/MM/yyyy`. Write the result in the report. Keep it under 4 minutes; start Word only if it is not running, quit it after, clean up.
2. **Write**: `format_date` writes `1er` for day 1 in French exactly where Word does (expected: a one-letter day `d` in a format with a month name; not `dd`, not numeric dates). Other languages unchanged.
3. **Read** keeps accepting both `1` and `1er`; a round trip MD → DOCX → MD of a French date on the 1st gives the same date, with no warning.
4. **Tests** for each form checked in item 1, another language unchanged, and the round trip.

## Acceptance

- "Done means" passes.
- Word's own output in item 1 decides the rule; if Word writes `1er` in no format, stop and report.
- Branch `fix/54-french-first-of-month` from `main`, worktree `../md2docx-fix54`. Report (at most 15 lines) to the file the coordinator names. Clean up per Disk hygiene, the VM included.

Out of scope: other ordinals or languages; the app.
