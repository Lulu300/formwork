# 6.3 Embedded metadata

Each generated DOCX carries a hidden custom XML part (namespace `urn:formwork:v1`). Word keeps it on save.

| Content | Used for |
|---|---|
| Schema and tool version | Compatibility |
| Profile id + hash, and the variant language | Pick the right profile and variant on return. The hash covers `profile.yaml`, the templates and the `theme/` files, so other package entries (originals, preview images) do not change it. Files written by 2.0.0 have no language and still read |
| Full front matter, as resolved: explicit values and a title taken from the first heading included, in the user's layout with these values patched in (FMT-09). Files before 4.0.4 hold it rendered canonical | Restore keys not visible in the document, as written |
| Title source: the title came from the leading `# Heading`, which left the body (`heading`) or stayed in it (`kept-heading`); absent for a title from the front matter or an explicit value | Give the title back as that heading (HDG-05) |
| Version table: its position among the tables of the main document outside the body, its header cells and columns, the date format and language of its dates, the row order, and the cells of each row with the `history` entry it shows | Read rows edited in Word back into `history` (§8, WRD-11), without the profile |
| Source Markdown + per-block hash | Source reuse, change detection |
| Field record: key, target, text written, format, and the template text around each `text:` placeholder | Read back field values edited in Word (§8), without the template |
| Image manifest (hash → original path, alt) | Restore image files (§9) |
| Code block languages | Restore what Word cannot show |
| Mermaid diagrams: each diagram drawn as a picture, in document order, with its source and the SHA-256 of its SVG part. Files from 3.x have none | Give back the fence of a picture left unchanged in Word (MER-01) |
| Equations: each formula of the body in document order, refused ones included, with its LaTeX, the fingerprint of its Word equation and whether it was refused. Files from 3.x have none | Give back the LaTeX of an equation left unchanged in Word (MTH-02) |

## Plain mode

If the part is missing (plain Word file, or a file saved by LibreOffice or Google Docs), DOCX → MD runs in plain mode: default profile mapping, images to `<name>_assets/`, no source reuse.

- The title comes back as a `# Heading` at the top of the body, unless the body already starts with it: what the profile's title field shows when its target is a content control or a property, else the `Title` document property.
- The other fields and the version table are read through the places of the profile ([§8](docx-to-md.md), WRD-09).
- When the profile's body start (marker, TOC) cannot be found, the whole body is read, with a warning (WRD-09).
