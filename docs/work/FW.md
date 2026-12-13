# Checking a work package

Run from the root of the assigned Git worktree with Node and Git on PATH. The coordinator supplies a full commit ID for the approved base. Keep that ID fixed throughout implementation and review. A branch name, short hash or unrelated commit fails.

## Entry points

With the approved tooling in the checkout, use the shell launcher on macOS and Linux. Replace `<sha>` with the supplied ID and use the assigned package number.

```sh
./fw context WP-156 --base <sha>
./fw check WP-156 --base <sha>
```

On Windows the same commands run directly in Node.

```powershell
node scripts/fw.mjs context WP-156 --base <sha>
node scripts/fw.mjs check WP-156 --base <sha>
```

Both commands validate the current phase's headers, dependencies, selected references, branch and registered worktree. They compare ownership with other current packages checked out in local worktrees. The coordinator still confirms dependency integration, remote assignments and any narrower human restrictions. See [Brief format](WORKFLOW-CHECKS.md#brief-format).

- `context` prints the approved goal, dependencies, scope, section locations, pitfall rows, dated quotes, acceptance and exclusions. Read each section at the indicated file and line in the approved base.
- `check` exits nonzero on a violation. It checks every commit since the base, the index, unstaged changes and non-ignored untracked files. A revert cannot hide a prior violation. Renames count as both a deletion and an addition. Check before building and again before handoff.

Patterns match whole repo-relative names with exact case. A single `*` stays within one component and `**/` covers zero or more directories. A listed Cargo.toml also grants the root Cargo.lock.

The checker compares tracked filenames and their parent directories with the spelling on disk, even when an ignore rule matches the new name. It accepts equivalent Unicode normalization forms in this comparison. Changed links, aliases, unmerged or hidden index entries and tracked private paths fail closed. Keep local `samples/` ignored. The check never stages or removes files.

## Bootstrap and review

WP-156 introduces the tool. Its base contains the approved brief but no checker. Review the new code, run `node --test scripts/fw/*.test.mjs` on synthetic repositories first, then run both commands on the WP branch against the supplied base. Keep the existing Done means checks and independent review.

For later verification, run the **code from the approved base** in the candidate worktree. A branch can edit its own launcher. For example, on the Mac verifier, set `base` and `wp` from the assignment and run this in the worktree root.

```sh
(
  set -eu
  work=$(mktemp -d -t formwork-fw-XXXX)
  trap 'rm -rf "$work"' EXIT
  git archive "$base" fw scripts/fw.mjs scripts/fw > "$work/fw.tar"
  tar -xf "$work/fw.tar" -C "$work"
  "$work/fw" context "$wp" --base "$base"
  "$work/fw" check "$wp" --base "$base"
)
```

The checker reads headers and references from Git objects at the base. Editing a brief in the candidate cannot grant new paths. Historical prose briefs need no changes.
