# Formwork

Markdown to Office documents that follow your company templates. Local and offline, for people and AI agents.

- Markdown ⇄ DOCX with your Word template: cover page, fields, version table, TOC
- PDF export (Word, LibreOffice, built-in engine)
- Desktop app, CLI and MCP server

Status: early design. See [SPEC.md](SPEC.md) and [docs/PITFALLS.md](docs/PITFALLS.md).

## Layout

```
crates/core/       format-neutral core: profiles, front matter, metadata, images
crates/docx/       Markdown ⇄ DOCX
crates/pdf/        PDF engines
crates/cli/        `formwork` binary (CLI + MCP server)
app/               desktop app (Tauri 2 + SvelteKit)
profiles/default/  blank template + default profile
tests/fixtures/    conversion and round-trip fixtures
docs/              pitfalls and other design notes
samples/           private real-world files (git-ignored)
```

## Development

Rules for contributors and agents: [AGENTS.md](AGENTS.md). Plan and progress: [docs/work/](docs/work/).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
