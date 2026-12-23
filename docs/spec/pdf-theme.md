# 11. PDF: the theme engine

The theme PDF is made from the Markdown, read by the same code as for a DOCX (`read_document`: fields, `first_h1`, typography, formulas, diagrams). It is then written as Typst markup in which every text the user wrote is escaped (SMP-06), and compiled by Typst 0.15.1. Its failure next to a written document follows the rule of [partial results](pdf.md#partial-result). The looks are in [themes.md](themes.md), the profile's settings in [§6.1](profile-theme.md).

## The helper

Only the `formwork` CLI links Typst. The CLI compiles through its own executable's hidden `render-theme` helper. So does its `run-job` helper ([§14](app.md#the-job-helper)), where the conversions of the app and the MCP calls run. There is one process per PDF, with a versioned JSON protocol and a 60 s limit (SMP-07). The job's files and the PDF or PNG pages travel as they are through a `formwork-` temporary folder the request names, never in base64, and the folder is removed after.

**Sandbox.** The compiler sees the job's files only: no file of the disk, no package (`@preview/…` is refused, nothing downloads), no current date.

## The job

- **Logo.** The profile's, redrawn self-contained when it is an SVG (SMP-16).
- **Custom Typst**, as `custom.typ`, imported after the theme so that its definitions win. It has the same sandbox as the rest: a package import or a file outside the job fails the PDF (SMP-17).
- **Named files.** The files the theme names, under their own paths. Only the look, the theme and the custom Typst are Typst sources; the other named files are bytes.
- **Fonts.** Those of `assets/fonts/` (SIL OFL), built into the CLI, never Typst's embedded ones. Installed fonts are read only for a family the theme names that Formwork does not ship (SMP-03), or for characters the shipped fonts do not cover (SMP-08).
- **Pictures.** An SVG is redrawn self-contained, its linked pictures embedded when they lie in its own folder (IMG-04). A remote picture is not fetched (SMP-02).
- **Diagrams.** When a conversion makes both a DOCX and a theme PDF, each Mermaid diagram is drawn once, in the DOCX's font.
- **Formulas** become Typst equations through the same converter as Word equations, and the refused ones stay code (MTH-02).
- **Comments** are left out (SMP-01).

## The result

- The PDF is tagged. Its creation date is the document's `date` (none without one), so the same document gives the same PDF. PNG pages for previews come from the same engine.
- Very deep nesting fails the PDF (SMP-10).
- Typst's own warnings are passed on (SMP-09). Every Typst warning or error is capped, on one line, in NFKC form without invisible formatting characters or what looks like a warning ID. With custom Typst, each says first that it comes with the profile's custom Typst. A notice the custom Typst raises with a key Formwork does not know gives one fixed warning (SMP-18).
