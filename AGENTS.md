# AGENTS.md

Formwork converts Markdown to Office documents that follow company templates. What to build: `SPEC.md`. Conversion traps: `docs/PITFALLS.md`. How work is split: `docs/work/PLAN.md`.

## Language

- Chat with the user: French.
- Everything else: English. This covers code, comments, docs, briefs, commit messages and messages between agents.

## Principles

1. Pick the simplest solution that works. Prefer a proven crate over custom code.
2. Readability first. Keep code short, but when short and readable conflict, choose readable.
3. Before writing a function, search for an existing one. Never duplicate logic: extract it and call it from each place.
4. Leave no dead code: no unused functions, imports, files or commented-out code. Check this after every refactor.
5. Comments state the purpose of the code, not how it works. Every public item gets a doc comment. Add inline comments only where the intent is not obvious.
6. When you change code, update its comments and docs in the same commit.
7. Test what matters: each pitfall ID, the main paths of each public function, and each fixed bug. Do not test trivial code.
8. Never lose content silently. Every drop or fallback emits a warning with its pitfall ID.
9. No network calls at runtime.

## Done means

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cd app && npm run check        # only if app/ changed
```

- All four commands pass.
- Every acceptance criterion of your brief is met.
- You changed only the paths your brief lists under "Owns". To change anything else, ask the coordinator first.
- Your report has at most 15 lines: what changed, test results, open points.

## Work packages

- Your brief is `docs/work/WP-xx.md`. If it is unclear, ask. Do not guess.
- One work package = one branch `wp/xx-<slug>`, in its own git worktree.
- Public types and function signatures defined in WP-00 are contracts. Change them only with the coordinator's approval.
- Commit messages: `<scope>: <imperative summary>`, e.g. `docx: restart numbering for each list`.

## Private files

`samples/` holds real company files. Never commit them. Never copy their content into code, tests, docs or commits. Test fixtures are synthetic.
