# FIX-77 — Gate review cleanups (Sonnet)

Apply the advisory findings of the 4.13 integration review that break project rules: a silent drop, test-only public code, a duplicated choice and a misleading message.

## Owns and dependencies

```json
{
  "id": "FIX-77",
  "branch": "fix/77-gate-cleanups",
  "dependsOn": ["WP-178", "WP-180"],
  "spec": ["§7", "§11", "§14"],
  "pitfalls": [],
  "owns": [
    "app/src-tauri/src/themes.rs",
    "app/src/lib/ui/LoadFailed.svelte",
    "app/src/lib/i18n/**/*",
    "crates/docx/src/lib.rs",
    "crates/docx/tests/all/**/*",
    "crates/docx/src/template/synthetic/field_results.rs",
    "crates/ops/tests/all/pdf.rs",
    "crates/ops/src/lib.rs",
    "crates/ops/src/convert.rs",
    "docs/pitfalls/**/*"
  ]
}
```

## User decisions

- 2026-12-15: "oui je suis d'accord avec toi, il faut reprendre et intégrer le reste des tickets qui étaient prévus"

## Acceptance

1. `app/src-tauri/src/themes.rs` near line 463: a gallery tile that fails to draw or write is logged with a pitfall ID, as every drop must be. Use the existing ID that fits; if none does, add one to the right file in `docs/pitfalls/` following its format.
2. `LoadFailed.svelte` is used outside the profile editor, so its toast must not say "editor". Use a generic message in every app language, with callers unchanged; keep one component.
3. `crates/docx/src/lib.rs`: the three PDF copy helpers only tests still use since WP-175 are removed from the public API; tests use `PdfCopy` directly or a test helper. No behaviour change.
4. `crates/ops/src/lib.rs`: `load_chosen` and `chosen_variant` choose the variant once, in one place.
5. `cargo test`, clippy with `-D warnings`, npm checks and the native app checks pass.

Out of scope — The other advisory notes (damaged stored template in previews, complexity counts), carried forward.
