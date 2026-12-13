# Web checks

From `app/`, run `npm ci`, `npm run check`, `npm test` and `npm run build`.
The Svelte check uses the app's TypeScript settings for components and tests alike.

## TypeScript and Svelte

On the WP-159 base, enabling `noUnusedLocals`, `noUnusedParameters` and
`noFallthroughCasesInSwitch` reported two unused declarations. Both files
matched the v4.12.0 release.

- The TPL-40 tests in `profiles.test.ts` pass the full collection of rows
  to the property helpers. No test needed the single-row lookup `row`.
- `ConvertWork.svelte` already calls `loadedValues`. That function calls
  `switchValues` for profile and language changes and `reloadValues` for
  disk changes. Only the direct import was stale. The TPL-41 controls still
  use `multipleSwitch` in the editor and pass multiple values one per line
  from the conversion form.

Probing `noImplicitReturns` alone reported three effects, in `Select`,
`MultiSelect` and `DatePicker`. Each open popup calls `watchPopup` and
returns its cleanup so Svelte can remove the scroll and resize listeners
when the effect reruns or the component unmounts. A closed popup installs
no listeners and needs no return value. Keep this check advisory.

## Catalogs

The i18n test compares the English and French message keys, rejects blank
text in either catalog and checks each pair's placeholder names. It records
the parameter lookups made by `formatMessage` so token syntax stays in one
place. Translators can reorder or repeat a name.

To reproduce a failure without editing either catalog, temporarily set
`messages.fr["warnings.heading"] = "Example {total}"` inside the catalog
test before it reads the keys. Run `npm test -- src/lib/i18n/i18n.test.ts`.
The failure names `warnings.heading` and shows `count` (expected en) and
`total` (received fr). Remove the assignment and rerun. The WP-159 probe
also caught a missing name, an extra name and whitespace-only text in
each language. Reordering and repeating names in `work.modifiedOn` passed.
