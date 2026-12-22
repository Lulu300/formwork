# Fixtures

One folder per fixture: `tests/fixtures/<category>/<ID>-<slug>/`, e.g. `inl/INL-02-run-edge-spaces/`.

- `<ID>`: a pitfall ID from `docs/pitfalls/`, or `FTR-nn` for a feature from SPEC §7.
- `<category>`: the ID prefix in lowercase (`inl`, `ftr`…).
- `<slug>`: lowercase ASCII letters, digits and `-`.
- Synthetic content only, never from `samples/`. Harness: `crates/docx/tests/all/common/`.

| File | Required | Content |
|---|---|---|
| `input.md` | yes | The Markdown input (body only for round-trip checks) |
| `expected.md` | no | Canonical Markdown the conversion must produce. Without it, only models are compared |
| `expected.docx` | no | Reference DOCX for checks that need one |
