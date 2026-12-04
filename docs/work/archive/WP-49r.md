# WP-49r — Review of the easydoc-math crate (phase 16)

Goal: before Formwork depends on `easydoc-math` 0.1.2 (V4-D8 D1), check that its source is safe, sound and maintainable enough to ship to the user's colleagues inside Formwork, and list what Formwork must guard against.

Read:
- AGENTS.md;
- `docs/work/archive/WP-48-report.md` (Q2, Q3, Q7);
- `docs/work/V4.md` (V4-D8).

The crate's source is on crates.io and in its repository. Download it into a `mktemp -d -t formwork-XXXX` folder. Never execute build scripts from it outside a throw-away crate.

Owns: nothing in the repo. Write in your scratchpad only.

## Questions

1. **Supply chain.**
   - Who publishes it, and what is its history?
   - Does it have a `build.rs`, proc macros, network or file system access, `unsafe`, process spawning, or environment reads?
   - What are its transitive dependencies (`easydoc-core`, `quick-xml` 0.42, `chrono`, `thiserror`), with their licences and the duplicates they bring into Formwork?
   - Does the published crate match its repository tag?
2. **Robustness on untrusted input.** The LaTeX comes from user documents, and the OMML from Word files.
   - Look for panics: `unwrap`, `expect`, indexing, recursion depth on nested input (`\frac{\frac{…}}`, ×1000), quadratic behaviour, huge inputs.
   - Fuzz or stress the two entry points (LaTeX → OMML, OMML → LaTeX) for a few minutes with `cargo fuzz` or a simple random generator, in a throw-away crate.
   - Formwork must never crash or hang on a document.
3. **Output validity.** Is the OMML always well-formed XML that is valid against the schema? Check escaping of `<`, `&` and quotes, and character ranges. Run `scripts/schema-check.sh`'s schema on the prototype outputs if practical.
4. **Licence compliance.** Apache-2.0, plus the MIT notices of tex2word, markitdown and dwml that its THIRD_PARTY.md lists. What must Formwork ship (a NOTICE, third-party notices) given that the crate ships no LICENSE file?
5. **Maintainability.** Code size and structure, tests, and how easy it would be to vendor or fork it into Formwork if upstream goes quiet. The non-English comments and errors: does Formwork need any error text from it, or only a refusal?
6. **Recommendation:**
   - depend (pinned `=0.1.2`), vendor into the repo, fork, or write our own;
   - the guards Formwork must add around it: timeouts or size limits, `catch_unwind`, a depth limit.

## Deliver

A report (English, about 100–150 lines) at <scratchpad>/wp49r-report.md, with findings ranked by severity and a clear recommendation. Clean up the temp folders and `cargo clean` any throw-away crate.
