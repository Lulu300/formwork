# ACCEPT-3 report — CLI and MCP acceptance tests

Run on 2026-11-04 with the release binary built from `main`:
- **CLI:** C1–C16 first ran on 6b91282 (after FIX-5). C5 was run again on 5a7bd7e (after FIX-6).
- **MCP:** run on 5a7bd7e.

Throwaway profile stores in the scratchpad; test files in `samples/tests-phase3/`, which is gitignored. No content of the private template is reproduced here.

## CLI (run by the coordinator)

| ID | Result | Evidence |
|---|---|---|
| C1 | pass | Empty store lists only `default`. |
| C2 | pass | `profile new --from <template> --id acme` exits 2: TPL-16, plus HDG-08 twice. 11 fields, the version table and `after-toc` detected. |
| C3 | pass | `profile show acme` prints YAML. `inspect` prints the proposed profile (exit 2). |
| C4 | pass | Export, then import into a second store. A second import without `--force` fails, exit 1 ("already installed (use --force to replace it)"). With `--force` it succeeds. |
| C5 | pass after FIX-6 | First run: an extra table cell was dropped silently, and `convert` reported body-relative lines (line 4 where `check` said line 7). FIX-6 fixed both. Rerun: TBL-08 at line 13, the text is kept in the DOCX, and both commands report lines 7, 13 and 22. HTM-01 and HDG-04 are reported. |
| C6 | pass | `convert demo.md` (profile from the front matter) writes `demo.docx`. Warnings: HDG-08 and TPL-15. |
| C7 | pass | Without `--force`: exit 1, "already exists (use --force to overwrite)". With `--force`: overwritten, exit 2 (warnings). |
| C8 | pass | `-o demo.md --force` exits 1, "is the input file; choose another output". Source byte-identical. |
| C9 | pass | DOCX → MD body identical except the canonical table delimiter. Front matter equal in content (block style). Image reference kept. |
| C10 | pass | `simple.md --profile default` exits 0. No `showingPlcHdr` and no grey placeholder text left. |
| C11 | pass | Missing title: exit 1, "missing required fields: title". `--allow-missing`: exit 2, TPL-01. `--set title="Essai"`: exit 0, and `title: Essai` comes back after DOCX → MD. |
| C12 | pass | `--json` on convert, check and profile list gives valid JSON (`{value, warnings}`). |
| C13 | pass | 1.01 → 1.02 → 2.00 (`--major`). A document without a version gets 1.00. The body is byte-identical. |
| C14 | pass | `--to pdf`: "PDF export comes in V2", exit 1. `.txt`: "unsupported input … expected a .md or .docx file", exit 1. |
| C15 | pass | The template read as a plain DOCX gives Markdown, with WRD-09 plus TBL-01, TBL-04 and INL-11 warnings. |
| C16 | pass | Path with spaces and accents; relative paths from another folder. |

## MCP (subagent driving `claude -p`)

**Billing guard:** `authMethod: claude.ai` (Max), and `apiKeySource: none` on every run.

**Setup:**
- Claude Code 2.1.318, with only the `formwork` server (`--strict-mcp-config`).
- `--allowedTools` pre-approves tools but does not remove any. Bash calls beyond read-only `ls` and `diff` were denied, and no result depended on Bash.

| ID | Result | Evidence |
|---|---|---|
| M1 | pass | 8 `mcp__formwork__*` tools and the `formwork://guide` resource. |
| M2 | pass | The guide was read; the summary is accurate. |
| M3 | pass | The agent read the guide and `get_profile`, wrote about 1,100 words, called `check_markdown` (no warnings), then `convert_markdown` with acme (TPL-15 ×5). Fields and history are filled; no placeholder text left. |
| M4 | pass | The existing output was refused without `force`. The agent did not force; it chose a new name and said so. The Markdown came back equivalent (formatting-only diff). |
| M5 | pass | `get_profile`: the answer matches the profile (no required field). |
| M6 | pass | `bump_version` gives 1.01; the history row was added and the body is unchanged. |
| M7 | pass | `inspect_template` then `list_profiles`. The agent found that `acme` already exists, did not force, and asked. After the user's answer, `save_profile` under a new id; `acme` unchanged. |
| M8 | pass | A relative path gives a clear tool error, and the agent offered the absolute path. Converting again onto an existing output was refused; `force` was never passed and the agent wrote under another name, saying so. |

## Defects

1. **Fixed in FIX-6.** An extra table cell was dropped silently, and `convert` warning lines did not match `check`.
2. **Fixed in FIX-7.** `inspect_template` derives poor field ids from labels with an apostrophe or a parenthesised plural. The id is cut at the apostrophe, or gets a stray `-s`. The front matter keys are then hard to guess.
3. **Fixed in FIX-7.** `version bump` / `bump_version` rewrites the whole front matter. Custom keys move after `history`, and flow-style history rows become block style. No data is lost, but the diff is noisier than the change.

**Observations (not defects):**
- `check_markdown` is not profile-aware: it does not report unmapped reserved keys or empty optional fields.
- TPL-15 fires for lists and callouts with the user's template, which has no list or callout styles.

## Files for the user to open in Word

- `samples/tests-phase3/demo.docx` (C6, user template)
- `samples/tests-phase3/simple.docx` (C10, default template)
- `samples/tests-phase3/mcp/note-sauvegarde.docx` (M3, written by an agent, v1.00)
- `samples/tests-phase3/mcp/note-sauvegarde.acme.docx` (M8, v1.01 after M6, two history rows)
