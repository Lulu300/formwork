# WP-184 report

- Changes: `copiesOf` (convert.ts) finds the fields that read a key another field reads (`source`, else own key); the typed one is the field named like the key, else the first non-property, else the first. `splitProperties` no longer hides copies.
- Form: a copy is greyed, `readonly`, shows the typed field's value live and "Takes its value from the field {label}" (linked by `aria-describedby`). The typed field says "Also fills: {labels}" for property copies. Both translations (`form.copiesField`, `form.alsoFills`).
- Copies are not required, not counted as filled and not sent in the request (ConvertWork passes only typed fields to `missingFields` and `formValues`). Non-property twins (`issued` reading `date`) behave the same.
- Tests: Vitest in convert.test.ts (listing, copy detection, twins, property versus plain, nothing sent) and components/fields-section.test.ts (read-only render, note, also-fills, twins). Spec §14 and GUIDE updated.
- Not done: copies show the raw typed value (no date or multi-choice formatting); a copy's own profile default shows only when the typed field is empty.
- Evidence: base 961a41f1544297207f2faa88af47d9362a82bc00, code tip e38a08791371ac1d3f8c6958a7524be190de3c52, tree e39132801df718bc22468fff8d2c295a5c989b63.
- `fw verify` (fw from base), 636 s, load about 18-30: cargo test 1910 passed/0 failed/9 unavailable; tooling 53/0; CLI build ok; npm test 521/0; app cargo test 134/0 (2 unavailable). Clippy, fmt, npm check ok.
- Logs: scratch folder `formwork-scratch-XXXX.8QIC5YWsWS` in `$TMPDIR` (WP-184.json, .txt, .log), kept for the verifier.
- Cleanup: archived fw copy removed; retained worktree target/ and app/node_modules.
