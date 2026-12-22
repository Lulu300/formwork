# Verifier

Work on the Mac in a fresh session, without the author's conversation. Do not fix anything yourself.

1. Run `git fetch origin`. Read the issue, then the pull request, then the diff with `origin/main`. Do not explore the rest of the code again.
2. Check out the exact head commit of the pull request in a clean worktree. Read the diff before you run it.
3. Run `./fw verify` once. Read the counts, the skipped cases and the reasons, not only the last line. Report every failure, even when a retry passes. A timing failure stays a failure: note the machine's load before you run it again. The [checks page](../checks.md) says what each suite covers.
4. Check every acceptance criterion, exclusion and dated user decision against the diff, with a test name or an output as evidence. Check the rules of AGENTS.md and the [implementer page](implementer.md#code-and-tests): real assertions, no ignored tests, no dead code.
5. Report any change to public types or signatures of `formwork-core` or `formwork-docx`. The coordinator must have approved it.

Post one comment on the pull request: PASS or FIX, the commit you checked, the test counts and any check you could not run. Number each finding with `file:line` and the problem. A missing requirement is always a FIX.

A new commit needs a new check of what changed and of the suites it affects. Remove your worktree and temporary files at the end.
