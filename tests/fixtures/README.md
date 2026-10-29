# Fixtures

One folder per fixture: `tests/fixtures/<category>/<ID>-<slug>/`, e.g. `inl/INL-02-run-edge-spaces/`.

- `<ID>`: a pitfall ID from `docs/PITFALLS.md`, or `FTR-nn` for a feature from SPEC §7.
- `<category>`: the ID prefix in lowercase (`inl`, `ftr`…).
- `<slug>`: lowercase ASCII letters, digits and `-`.

| File | Required | Content |
|---|---|---|
| `input.md` | yes | The Markdown input |
| `expected.md` | no | Canonical Markdown the conversion must produce. Without it, only models are compared |
| `expected.docx` | no | Reference DOCX for checks that need one |

Content is synthetic. Never copy anything from `samples/`. The harness is in `crates/docx/tests/common/`.
