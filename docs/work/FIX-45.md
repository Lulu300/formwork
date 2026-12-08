# FIX-45: recolour three Word-saved test fixtures (Sonnet)

Goal: three DOCX test fixtures still hold colours of the old default template inside their zip parts, so the history rewrite (REWRITE-113) cannot leave today's tree unchanged. Swap those colours to the new ones, keep everything else in the files as it is, and keep the tests green.

Read:
- AGENTS.md, including Private files;
- `docs/work/CHECK-112.md` and `docs/work/REWRITE-113.md`;
- `../formwork-rewrite/colours.txt` (`regex:(?i)old==>new` rules; never print or write its values).

Owns: `crates/docx/tests/data/mth-03-word-equations.docx`, `crates/docx/tests/data/quo-05-alerts-written-by-3.0.1.docx`, `tests/fixtures/mer/MER-01-word-saved/expected.docx`, and any test expectation that depends on their colours.

User decision (2026-12-08), on the old binary versions of the default template: "Remplacer partout (Recommended)". These fixtures carry the same old colours.

## Deliver

1. A small script in a `mktemp -d -t formwork-XXXX` folder (removed after) that applies every `colours.txt` rule to the XML parts of each fixture only, and writes the zip back with the same entries, in the same order, with the same compression method per entry. Every other byte of every part stays the same. Word-specific parts (equations, alerts, the diagram picture) must not change.
2. After the swap, no left side of `colours.txt` matches inside any zip part of any tracked Office file (`.docx`, `.dotx`, `.docm`); counts only.
3. The tests that read these fixtures still pass and still test what they test (MTH-03, QUO-05, MER-01).

## Acceptance

- "Done means" passes.
- Never write a colour value or anything from `samples/`.
- Branch `fix/45-fixture-colours` from `main`, in `../md2docx-fix45`. Report in at most 8 lines. Clean up per Disk hygiene.
