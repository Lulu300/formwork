# 10. Templates: baking the layout rules

A bake writes the [layout rules](profile-layout.md) of a variant that a template can carry into the template, with the code a conversion uses on its output, so every Word user of the template gets them. `profile template bake`, MCP `bake_template` and the app run it.

## What it can write

| Rule | Where |
|---|---|
| Page breaks before headings, keep with next, widow control | The template's own heading styles, its document defaults and its body style (§7). A heading style the template lacks is not added |
| TOC levels | The `\o` range of the template's TOC (the first one outside the replaced body), and the `TOC n` styles that depth needs, from the Formwork defaults. Without a template TOC the rule stays |
| Page numbers | The footers of the body section (§7), unless where they go depends on whether the document's body starts a new page after a cover, which only the document tells (LAY-07) |
| Table width, split rows, cell padding, default borders | The profile's table style: `w:tblW` (100 % for `page`, `auto` for `content`), `w:cantSplit` in its `w:trPr` (`w:val="0"` for `true`), `w:tblCellMar` (its other sides kept) and borders, each only when the style does not already give it. A template without the profile's table style keeps the rules, reason `no_table_style`: Formwork adds its own style to each document (LAY-09, LAY-15, LAY-16) |
| Body rules | A `Formwork Body` style added to the template, based on its body style (LAY-17) |
| Heading numbering | The template's own heading styles and its `numbering.xml` (LAY-18) |

Never: page breaks after headings, since no style property breaks after a paragraph (LAY-12); number columns and lists kept with their introduction, which depend on content (LAY-20, LAY-21; reasons `tables` and `lists`); the picture rules and the captions (LAY-13, LAY-14, LAY-19; reason `images`).

A bake into the table style also changes the template's own tables that use it (cover, header, version table).

The report names each rule by its key: `table_width`, `split_rows`, `cell_padding`, `table_borders`, `image_max_width`, `image_align`, `captions`, `first_line_indent`, `justify`, `line_spacing`, `heading_numbering`.

## When a rule leaves the profile

A rule leaves the variant only when the baked template, prepared as a conversion prepares it (TPL-15, style learning, HDG-08) for a document with every heading level, already does all it asks. The layout report then sees it. Otherwise it stays with its reason (LAY-11): a rule no template can carry, a template without the profile's table style, no template TOC, a cover that depends on the document, a page number that cannot change (LAY-06), the rules turned off, or a template that still differs (`still_needed`: learned samples, copied or missing heading styles).

A conversion with the baked template and the remaining rules gives the same document as before the bake.

## Languages

V4-D4, LAY-10. The bake lists the styles whose own proofing language (`w:lang`) is not the variant's, except the code styles of the profile, the styles based on them, and the styles that turn proofing off (`w:noProof`, along `basedOn`).

- Each one asked for takes the variant's language with a region, as TPL-14 writes it. Its East Asian and complex script languages stay.
- Each listed style names the styles that inherit its language through `basedOn` (`inherited`), which follow it, and the code or no-proof styles among them (`kept`), which get their current language written on themselves when it is aligned, so that they keep it.
- A name not listed is a usage error.

## Installing

It goes through the replace-template path (fields matched, TPL-15 styles, previews dropped). A bake that changes neither the template nor the variant installs nothing. `output` writes the fixed template for its owner instead and installs nothing.
