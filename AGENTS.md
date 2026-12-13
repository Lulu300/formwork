# Formwork

Convert Markdown to Office documents using company templates. Speak French to the user. Use English everywhere else, including agent messages, briefs, docs, code, comments and commits.

Read your role before starting. Use the approved base for instructions and the brief.

- [Implementer](docs/work/roles/implementer.md)
- [Verifier](docs/work/roles/verifier.md)
- [Coordinator](docs/work/roles/coordinator.md)

One WP per branch and worktree. Respect Owns and dated user decisions. Ask the coordinator before widening scope or changing WP-00 public types or signatures. Ask when unclear. Read only cited sections via docs/spec/README.md and IDs in docs/pitfalls/ (TPL-07 in TPL.md). Resize requested visual checks first (`sips -Z 1000`). Take no other screenshots. Wait at most four minutes for CI, Mac runner or Word VM, then report pending work and stop.

Keep it simple and readable. Prefer proven crates. Search before writing a function, share logic and remove dead code. Every drop or fallback warns with its pitfall ID. No runtime network except the user-disableable app update check (SPEC §14). Use synthetic fixtures. Never commit private `samples/` or copy their contents into code, tests, docs or commits.

Prefix external resources (including Docker objects and CI artifacts) with `formwork-`. Leave unprefixed external resources alone. Use session scratch or self-cleaning temporary folders and build only in your worktree's `target/`. Clean up your own disposable resources. Never delete samples, user installs or profiles, shared caches or other projects' resources. Report changes, results, open points, removals and retained paths with sizes in ≤15 lines.

Independent Mac review precedes merge. Only the user approves phase transitions. Follow the phase's release authority. This engineering phase authorizes no release.
