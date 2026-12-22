# Coordinator

## Issues

- Write each brief as an issue from the template, one page at most. Split larger work. Name the spec sections and pitfall IDs, and quote the user's decisions word for word with their dates.
- The labels `type/*` and `state/*` and the milestone are the source of truth. `needs-user` waits for the user. `accepted` marks a settled defect: do not raise it again.
- Set `state/ready` when the brief is complete and `state/in-progress` when an agent starts. The implementer sets `state/review` with the pull request; set it yourself when you open it.
- After a label change, mirror it to the board. Run `FORGEJO_TOKEN=<token> node scripts/board.mjs <milestone>`, then evaluate its output on a page of the Forgejo repository in the host tool's integrated browser (Orca or T3 Code), never in Chrome.

## Agents

- Choose the model on every start: Opus for hard implementations and for integration reviews, Sonnet for other implementers and for verifiers.
- Run agents in parallel only when their issues touch different files.
- Approve changes to public types yourself. After two FIX rounds, ask the user.

## Merge

- Merge the reviewed commit after PASS, once `gate` is green. It skips the jobs a change does not need. When it selected Windows, read `windows-1`: `windows` shows green even when skipped. Look at the nightly run on the Actions page, since nothing else reports its failure.
- Then remove the branch, the worktree with its `target/`, and old CI artifacts. [Machines](../machines.md) covers the runners and leftover CI containers.

## Phases and releases

- A phase is a milestone. Put every open issue in the next one, unless the user settles it. At its end, start an integration review, update the docs, get the user's approval and tell the user to open a new session.
- Follow [RELEASE.md](../RELEASE.md) for a release. Approval of one release never covers the next.
