# FIX-7 — Readable field keys, minimal front matter edits

Goal: fix the two minor defects found by ACCEPT-3. Field keys proposed by `inspect` must be easy to guess. A version bump or a write-back must change only the front matter lines it needs to.

Read: AGENTS.md · SPEC §6.2, §10 · `crates/docx/src/template/inspect.rs` (`slug`), `crates/core/src/front_matter.rs` (`render`, `apply_values`), `crates/core/src/version.rs`, `crates/ops/src/document.rs`
Owns: `crates/docx/src/template/inspect.rs`, `crates/core/src/front_matter.rs`, `crates/core/src/version.rs`, `crates/ops/src/document.rs`, their tests, `profiles/default/**` (only if regenerated), SPEC §6.2 and §10, PITFALLS FMT rows

## Defects

1. **Keys cut into fragments.** `slug` turns every non-alphanumeric character into a separator. Labels with an elided article or a parenthesised plural give keys such as `…-d` (from `d'`) or `approbateur-s` (from `Approbateur(s)`).
2. **Whole front matter rewritten.** `version bump` and write-back render the whole front matter again. Custom keys move after `history`, flow-style history rows (`- { … }`) become block style, and comments disappear. No data is lost, but the user's diff is noisy.

## Deliver

- **Readable keys.** One `slug` (also used for profile ids) that:
  - drops French elided articles: `d'`, `l'`, `qu'`, `n'`, `s'`, `c'`, `j'`, `m'`, `t'`, with straight or curly apostrophes;
  - joins a parenthesised plural to its word: `Approbateur(s)` → `approbateurs`, `(es)` the same way;
  - trims stop words at the start and the end of the label only: French `le la les l de du des d un une et est sont`, English `the a an of and is are`. A label made only of stop words keeps its plain slug.
  - Examples: `Date d'applicabilité` → `date-applicabilite`; `Propriétaire du document` → `proprietaire-du-document` (unchanged); `Approbateur(s)` → `approbateurs`; `est la propriété d'` → `propriete`.
  - Two fields with the same key keep today's de-duplication.
- **Minimal front matter edits.** One core function updates a Markdown front matter in place for a set of changed keys. It replaces the value lines of the top-level keys that change, or adds new keys at the end. `history` gets the new entry appended after its last entry, in the same style as the existing entries: flow `- { … }` or block. A new `history` is written in flow style. Every other line stays byte for byte, comments and CRLF included. `version bump` and write-back both use it.
  - Fall back to the full render, with one warning, only when the YAML layout cannot be patched safely (for example `history` written as a flow sequence `[ … ]`). Never fall back silently.
- **Docs.** SPEC §10: the key rules. SPEC §6.2: write-back and bump keep the user's front matter layout.

## Acceptance

- The "Done means" checks in AGENTS.md pass.
- Tests:
  - `slug` on each example above, curly apostrophes, stop-word-only labels and English labels;
  - `inspect` on a synthetic template with such labels;
  - in-place update: custom key order kept, flow and block history, comments, CRLF, no `history` yet, no `version` yet, a value containing `:` or `#`, and the fallback warning;
  - `version bump` on a file changes exactly `version`, `date` and one added history entry (line diff);
  - write-back changes only the written keys.
- The default profile generator test stays green: if keys change, regenerate and commit.
- **Real template check:** `inspect` on `samples/*.docx` gives readable keys. Report general findings only, never the labels.

## Out of scope

- Renaming keys in already installed profiles: the user creates the profile again.
