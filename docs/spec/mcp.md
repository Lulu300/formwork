# 13. MCP server

| Topic | Page |
|---|---|
| The server, results, calls, cancel | This page |
| Tools that convert, read, check or start a document | [mcp-documents.md](mcp-documents.md) |
| Tools for profiles, their languages, themes and folder | [mcp-profiles.md](mcp-profiles.md) |
| Tools for the Word template of a profile | [mcp-templates.md](mcp-templates.md) |

`formwork mcp` runs an MCP server on stdio (`rmcp`), named `formwork` with the crate version. Each tool calls `formwork-ops`, like the CLI: "Same as CLI" in the tables means the rules of [§12](cli.md) apply.

## Paths and results

- **Paths** are local and must be absolute: a relative path is a tool error asking for an absolute one. Tools read and write only the paths they are given, and the files those reference (images next to the Markdown).
- **Results** are JSON (text and structured content) with a `warnings` list of `{id, message, location?, key, args}`: `message` is in English, and `key` and `args` name the catalog message (§14).
- **Errors** are tool errors carrying the ops message. An existing output adds a hint to set `force` or `on_existing`, an existing profile one to set `force`.
- **Languages.** Variant keys are primary language subtags (`fr`), while `document_info` gives a Formwork DOCX its language with its region (`fr-FR`): clients compare its primary subtag with the variant keys.

## Guide

Server instructions point to the resource `formwork://guide`: a short Markdown guide for agents covering supported syntax, markers (`<!-- pagebreak -->`, `<!-- toc -->`), front matter keys, layout and what to avoid. It lives in `crates/cli/src/mcp/guide.md`. Tests check it against the reserved keys and `formwork:` options of `formwork-core` and the keys of the `layout` record.

**Tool tables.** The tables of the three pages above and of `docs/GUIDE.md` ("mcp") list each tool the server registers exactly once, and the embedded guide names each one. A CLI test compares them, arguments included for these pages, with `tools/list`. A tool added, renamed or removed fails it until the tables and the guide follow. No document gives a tool count.

## Calls and cancel

The protocol runs on one thread and each tool call holds a thread of a small pool, two calls at once (a third waits for one to end): `ping`, `resources/read` and `notifications/cancelled` are answered while a conversion or a PDF export runs. A call that still runs when the client disconnects ends before the server exits.

**Helper process.** Each call runs in a [job helper](app.md#the-job-helper) of the server's own executable, whose memory goes with it ([§15](quality.md#what-keeps-the-mcp-server-light)). `list_profiles`, `list_themes` and `profile_folder`, which read no document and no whole profile, run in the server.

- A helper that crashes or is killed gives a tool error that says so, and the server goes on.
- When no helper can start or it has another version, as after an update that replaced the executable, the server runs the call itself and says why on stderr, the first time. Diagrams, the theme PDF and the fonts of a web page need the executable too: until the server restarts, they fail as with a missing helper (MER-02, SMP-07).

A cancelled call ends at once, and MCP lets the server send no reply for it. `formwork_ops::Cancel` tells its conversion, which:

- stops the drawing of its diagrams, and then writes nothing;
- stops the theme PDF compile (nothing is written when it was the only output) and a theme or Word preview render;
- makes the web page without its fonts (SMP-07);
- stops its Word, LibreOffice or ONLYOFFICE export ([§11](pdf.md#time-limit-and-cancel)): the export looks at the cancel every 50 ms, also while it waits for another export of its engine, then kills the engine and every process it started, and writes no PDF. On macOS, Word is asked to close the document instead, which it does once the step it is in ends. Only when the user's own Word keeps the document does the conversion's result say so, as a PDF error (`pdf.failed`, "Word could not be cleaned up").

A document or web page already written stays. A server that is killed cancels its calls the same way.
