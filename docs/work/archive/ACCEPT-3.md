# ACCEPT-3 — Phase 3 acceptance tests (CLI and MCP)

Goal: check the CLI and the MCP server the way a user and an agent use them, on the release binary, before the phase 3 gate. Approved by the user. Run after FIX-5 is merged.

## Setup

- Build: `cargo build --release -p formwork`. Use `target/release/formwork`.
- **Test folder.** `samples/tests-phase3/`, which is gitignored like all of `samples/`: never commit it. It holds:
  - a copy of `samples/demo/demo.md` and `schema.png`;
  - `pieges.md`, with manual heading numbers, raw HTML, a malformed table, deep nesting and a heading that ends with `#`;
  - `simple.md` with a title and `simple-sans-titre.md` without one, both short and synthetic;
  - `Mon rapport é.md`.
- **Profiles.** A throwaway profile store: `FORMWORK_HOME` in the scratchpad, plus a second one for the import test. Never the user's real store.
- **Private template.** Read it only, never copy or quote it: `samples/<company template>.docx`.
- **For every test**, record the command, the exit code, the key output lines and pass/fail.

## CLI

| # | Test | Expected |
|---|---|---|
| C1 | `profile list` on an empty store | only `default` |
| C2 | `profile new --from <template> --id acme --name "Acme FR"` | profile created; fields and version table detected |
| C3 | `profile show acme`; `inspect <template>` | YAML printed |
| C4 | `profile export acme -o …`, then `profile import` into the second store; import again without and with `--force` | listed there; refused without `--force`, replaced with it |
| C5 | `check demo.md`; `check pieges.md` | demo: no error; pieges: warnings with pitfall IDs, exit 2 |
| C6 | `convert demo.md` (profile `acme` from the front matter) | `demo.docx` written. **User checks it in Word** |
| C7 | convert again without `--force`, then with it | exit 1 with an "already exists" hint, then overwritten |
| C8 | `convert demo.md -o demo.md --force` | refused, source unchanged |
| C9 | `convert demo.docx -o demo.retour.md` | same body as demo.md (table delimiter normalized), image written |
| C10 | `convert simple.md --profile default` | `simple.docx` on the blank template, exit 0, cover without grey placeholders. **User checks it in Word** |
| C11 | `simple-sans-titre.md` with `--profile default`: plain, then `--allow-missing`, then `--set title="Essai"`; then convert the DOCX back | missing `title` error, then two successes; the returned Markdown has `title: Essai` |
| C12 | `--json` on convert, check and profile list | valid JSON, including warnings |
| C13 | `version bump demo.md -m "Relecture"`, then `--major`, then on `simple-sans-titre.md` | 1.01 → 1.02, → 2.00, → 1.00; body unchanged byte for byte |
| C14 | `--to pdf`; a `.txt` input | clear usage errors, exit 1 |
| C15 | `convert <template copy in the scratchpad>.docx -o plain.md` | plain mode: Markdown written with a WRD-09 warning (general findings only) |
| C16 | `Mon rapport é.md`, a relative path from another folder | works |

## MCP (a subagent drives real agents)

- **Server.** A temporary MCP config file that holds only `{"formwork": {"command": "<abs>/target/release/formwork", "args": ["mcp"], "env": {"FORMWORK_HOME": "<throwaway store with acme installed>"}}}`.
- **Agents.** Each scenario runs `claude -p "<prompt in French>" --mcp-config <file> --strict-mcp-config --allowedTools "mcp__formwork__*" Read Write --output-format stream-json --verbose`, with its working folder set to `samples/tests-phase3/mcp/`. Prompts give absolute paths unless the test says otherwise.
- **Checks.** Read the tool calls from the stream and the files produced. Do not judge the answer text alone.
- **Billing guard** (user requirement: subscription only, never API billing). Before the first scenario, `claude auth status` must show `"authMethod": "claude.ai"`; otherwise stop and ask the user. Run every scenario as `env -u ANTHROPIC_API_KEY -u ANTHROPIC_AUTH_TOKEN claude -p …`, so no API key can take over.

| # | Prompt (French, as a user would write it) | Expected |
|---|---|---|
| M1 | Which Formwork tools and resources do you have? | 8 tools and `formwork://guide` |
| M2 | Read the Formwork guide and summarise the writing rules | the guide resource is read; summary accurate |
| M3 | Write a technical note of about two pages on a given synthetic subject, following the guide; check it; convert it with the acme profile | `.md` written, `check_markdown` then `convert_markdown` called, `.docx` exists. **User checks it in Word** |
| M4 | Convert that Word file back to Markdown | `convert_docx`; content equivalent |
| M5 | Which fields does the acme profile require? | `list_profiles` and/or `get_profile`; answer matches the profile |
| M6 | Move the note to the next version with the change "Relecture" | `bump_version`; history updated |
| M7 | Create a profile from this template (path given) | `inspect_template` then `save_profile` |
| M8 | Errors: a relative path; converting again onto an existing output | the agent reads the error and fixes it (absolute path) or reports it; it does not overwrite without saying so |

## Report

Write `docs/work/archive/ACCEPT-3-report.md` in English with:
- one line per test (ID, pass/fail, evidence);
- defects found, with their repro;
- the list of files the user should open in Word.

It must hold no content from the private template. Commit the report, never the test folder.
