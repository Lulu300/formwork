# FIX-42a: proofing language and language reports (Opus)

Goal: one proofing language across a template's styles when the profile asks for it, a warning when they differ, and the right language in `formwork info`.

Read:
- AGENTS.md, including Private files;
- `docs/pitfalls/TPL.md`: TPL-14; `docs/pitfalls/PRF.md`: PRF-06, PRF-07 (unknown keys kept);
- `docs/spec/profile.md` (§6.1), the options of a variant and "4.2 and 4.1" (how a new key stays readable by older versions);
- `docs/spec/cli.md` (`info`) and `docs/spec/mcp.md` (`document_info`, `get_profile`, `save_profile`);
- where TPL-14 is applied in `crates/docx` (search for `w:lang`), and `crates/docx/src/theme/words.rs`.

Owns:
- `crates/core`, `crates/docx`, `crates/ops`, `crates/cli` (including `src/mcp/`), only for the items below, with their tests;
- the message catalog entries a new warning needs;
- `docs/spec/profile.md`, `cli.md`, `mcp.md`, `docs/pitfalls/TPL.md`, `crates/cli/src/mcp/guide.md`, for the items below.

Not `app/`: FIX-42b adds the app switch for item 1 after this package.

User decisions:
- 2026-12-07, on the proofing language: "oui on l'ajoute à FIX-42". What was approved, from `STATUS.md`: one proofing language across the template's styles. Some templates set another language on heading or quote styles; TPL-14 keeps it on purpose, so Word checks those headings in that language.
  - Formwork warns when a style of the template has a proofing language other than the profile variant's.
  - A profile option aligns those styles to the document language. It leaves "do not check" styles (such as code) untouched.
  - The option is off by default, so existing profiles do not change.
- 2026-12-07: the user accepted the coordinator's review of the de, es, it, nl and pt theme words.

## Deliver

1. **Proofing language.**
   - The warning: when a style of the variant's template has a proofing language (`w:lang`) other than the variant's, warn once per conversion, naming the styles (a short list) and the option that aligns them. Pick where it shows so the user meets it, but not on every conversion of a template where it is intended: at least at `profile new`, `inspect`/`check_template` and template replace; say in the report whether conversions warn too and why.
   - The option: a variant option (name it in the spirit of the existing `options` keys), off by default. On, every style's `w:lang` takes the document language, except styles marked "do not check" (`w:noProof`) and their `w:lang` left as is.
   - A profile that does not set the option is written byte for byte as today (PRF-06). Older Formwork versions keep the key as unknown.
   - Through CLI `profile save`, MCP `save_profile`/`get_profile`, and the JSON of `profile list` where options show.
   - Update TPL-14 and §6.1.
2. **`formwork info`** reports the variant language, not the language asked for (`--lang en-GB` gives `en`). Report the language the document was made in, as stored; check MCP `document_info` gives the same.
3. **Theme words.** Remove the `review` markers of the de, es, it, nl and pt words in `crates/docx/src/theme/words.rs` and the doc comment that explains them.

## Tests

In the existing test binaries:
- the warning names a heading style in another language, and stays silent when all styles agree;
- the option on: a heading style in English becomes French, a `w:noProof` code style keeps its language; off: nothing changes (TPL-14 as today);
- a profile without the option saves byte for byte as before;
- `info` after `--lang en-GB` shows `en-GB`.

## Acceptance

- "Done means" passes.
- No real organization name; never read `samples/`.
- Branch `fix/42a-proofing-language` from `main`, in `../md2docx-fix42a`.
- Report in at most 15 lines, with the option's name and shape (FIX-42b needs it), the changelog lines and what you cleaned up.
