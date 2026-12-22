# Formwork

Formwork converts Markdown to Office documents with company templates, and back. Speak French to the user. Write everything else in English: issues, pull requests, agent messages, docs, code, comments and commits.

Read this page, your role page and your issue, then open the code. Roles: [implementer](docs/agents/implementer.md), [verifier](docs/agents/verifier.md), [coordinator](docs/agents/coordinator.md).

## Work

- Issues and pull requests are on Forgejo, the `origin` remote. The keychain item `formwork-forgejo-api` holds the API token. GitHub is only a public mirror.
- One issue, one branch `<issue>-<slug>` in its own worktree, one pull request. Keep to the issue and its dated user decisions. Ask when unclear.
- Ask the coordinator before widening the scope or changing public types or signatures of `formwork-core` or `formwork-docx`.
- Read only the [spec](docs/spec/README.md) sections and pitfalls the issue cites (TPL-07 is in `docs/pitfalls/TPL.md`).
- Wait at most four minutes for CI, the Mac runner or the Word VM, then report what is pending and stop.
- Only the user approves a release or a new phase.

## Code

- Keep it simple and readable. Search before writing a function, share logic, remove dead code, prefer proven crates.
- Drops and fallbacks warn with a pitfall ID, unless the spec or pitfall allows silence.
- No network at run time, except the app's update check, which the user can disable.
- Use synthetic fixtures. `samples/` is private: never commit it or repeat its contents or names.

## Machines

- Prefix external resources (Docker objects, CI artifacts, temporary folders) with `formwork-` and leave the others alone.
- Build only in your worktree's `target/`. Remove what you created. Never delete samples, user installs or profiles, shared caches or other projects' files.
- Open web pages in the host tool's integrated browser, not in Chrome. Take only the screenshots the issue asks for and shrink them before reading (`sips -Z 1000`).
