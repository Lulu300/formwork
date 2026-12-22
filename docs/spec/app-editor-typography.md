# 14. Desktop app: editor, Typography and Advanced

## Typography

The rules of the language shown, each at its language default until set ([§7.1](typography.md)). A sample sentence shows the engine's result.

- **Apply the typography rules** (`typography.enabled`). Off writes `enabled: false` into the rules edited, greys them (a disabled group) and keeps their values; the sample shows the text as typed. On removes the key.
- **Formulas** (`math`) and **Mermaid diagrams** (`mermaid`) sit below, outside that group: they are options, not typography rules, and one setting serves Word and the theme. Off writes `false`, on removes the option, the default. They are here because they change how the body text of that language is written.
- The summary of unsaved changes names each, and "the FR typography of the theme" for the theme's own rules.

**Word and theme.** With a theme, a `Word | Theme` control sits left of the variant selector.

- **Linked**, the default (`theme.typography` absent): one selected block with a link button. The rules are the variant's and serve both outputs. A click unlinks: the language's `theme.typography` gets a copy of the Word rules, so nothing changes yet, and Theme is selected.
- **Unlinked**: two segments around a broken-link button. The selected segment picks the rules edited and the sample. Each rule whose value differs names the other part's on its origin line. Relinking asks first, listing the rules that change (theme value › Word value), then drops `theme.typography`.

## Advanced

A section after Layout, for every profile with a language, theme-only languages included, behind the variant selector. Each row has a one-line hint and "Default", which removes the key. Nothing is written until chosen, so an untouched profile saves byte for byte (a Vitest checks it).

| Option | Choices besides Default |
|---|---|
| `first_h1` | Use as title, Keep in the body, Change nothing |
| `strip_heading_numbers` | Yes, No |
| `date_format` | The five presets with today's example, and the variant's own format when it is another |
| `code_theme` | The seven `syntect` themes, and an unknown value as written |
| `thematic_break` | Rule, hidden |
| `styles_from_samples` | Off |
| `author_separator` | A text. A text of spaces is kept; only an empty text unsets it |
| `pdf_engine` | `auto`, `word`, `libreoffice`; another value written by hand stays listed as written |

For a variant with a Word template:

- **Version table**: a button to the template texts for the header cells, one list per column choosing its history key (choosing a key already shown trades places), the date format, the order, and "Remove the table", which deletes `version_table`. "Undo" restores the installed table until Save.
- **Styles** of the 22 roles, each a text field whose placeholder is the default name. It suggests the styles of the variant's installed template (`template_styles`), those of the kind the role takes (paragraph; character for inline code and links; table), each name once. A name the template lacks stays possible and says so (TPL-15: Formwork makes it from its defaults). A profile not installed yet has no list, so the names are typed.
