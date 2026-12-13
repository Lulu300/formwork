# Verifier

Use a fresh independent Mac session without the author's conversation. Read the assigned base's brief, the author's report and `git diff "$base" "$tip"`. Check each criterion, exclusion, dated user quote and cited rule against the diff. Respect narrower restrictions inside Owns. Flag WP-00 changes for coordinator approval against [the contracts](../archive/WP-00.md). Check [code review rules](implementer.md#code-review-rules), real assertions and no ignored tests. Avoid re-exploring the code.

Run the [Done means checks](../FW.md#done-means) yourself on the exact clean tip. Inspect actual counts, CLI presence for native tests and skipped cases. Require evidence for each criterion by test name or output. A tool cannot decide intent or approve a merge.

Write PASS or FIX to the named file. Number each finding with `file:line` and the problem. Include the revision, evidence and any unavailable checks. Never pass a missing requirement. Retain the report, JSON and logs for the coordinator. Remove your temporary archives, copies, downloads, Docker resources and test installs. Recheck a changed tip. The coordinator asks the user after two FIX rounds.
