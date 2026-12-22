# 7. MD → DOCX: Mermaid diagrams

A ```` ```mermaid ```` fence becomes a picture of its diagram (MER-01). With `mermaid: false` it stays a code block: the option comes from the conversion (CLI `--mermaid on|off`, MCP `mermaid`), else the front matter `formwork:`, else the profile's variant, and is recorded as [`math`](md-to-docx-formulas.md#what-is-a-formula) is.

## Rendering

`formwork-mermaid` draws the diagrams with merman 0.11.0, which follows Mermaid 12.3.0: every family, Mermaid's `default` theme (a `%%{init}%%` may pick another), strict security, SVG text labels, a 2 s deadline and merman's size budgets per diagram, no network.

It always runs in a helper process, so that a renderer crash, which aborts a release build, never takes the conversion with it. The CLI and the MCP server run their own executable with the hidden `render-diagrams` command. The app, whose conversions run in the CLI's `app-job` helper, reaches the CLI installed with it. All the diagrams of a document go to the helper in one request; identical sources are drawn once.

## Text

The diagrams use the template's body font (MER-03): the body style's font along `basedOn`, then the document defaults, then the theme minor font.

- When its regular file is among the system fonts (on macOS also Word's own) and its licence allows embedding, the SVG holds real text in that family, so it can be searched and the readers' Word draws it with their copy of the font. The bold file is used for bold labels.
- Otherwise the text is drawn as outlines of the bundled Liberation Sans (Arial's metrics, OFL), with a warning that says whether the template names no font, the font is not installed, or it has no usable regular face.
- Either way the SVG has no CSS, no filter and no external reference: Word ignores CSS and drops filtered groups.

Typography never touches a diagram (TYP-01).

## Picture

The SVG goes in through the image path ([§9](images.md), IMG-04), with a PNG fallback drawn from it at ×2, at its native size at 96 DPI, capped to the text width (IMG-02) and to the text height of the page. Text that falls below about 7 pt gets a warning (MER-02).

Alt text: `accDescr`, else `accTitle`, else "Mermaid diagram (<type>)" in the variant's language. `accTitle` is also the picture title. Each drawn diagram is recorded in the [metadata](embedded-metadata.md).

## Failures

A syntax error, an unknown type, a size over budget, the deadline, a missing helper or one of another version keeps the fence as a code block, with one warning naming the diagram and the reason (MER-02). `formwork check` and MCP `check_markdown` draw the diagrams too, with outlined text, and report the same refusals at the line of each fence.
