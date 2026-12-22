# 14. Desktop app: editor, Appearance and theme

The theme part of a profile ([§6.1](profile-theme.md)). The section has two blocks: "For every language" (the look, no language selector) and "Texts of the language", behind the variant selector.

## The look

A draft until Save, the same for every language:

- **Starting theme**: the gallery of the seven built-in themes with their first page.
- **Accent**: the base's colour, five swatches and a `#RRGGBB` field.
- **Fonts** for text, headings and code: shipped families first, then this computer's, read when a font menu opens and released when the section closes. After the window was away, the next opening asks for a new scan.
- **Logo** (SVG, PNG or JPEG), chosen or dropped, shown as a thumbnail from `cache/theme-files/<id>/logo/`, saved at once with `set_theme_file`.
- The cover, the TOC (as the document, yes, no, and 1 to 6 levels), heading numbers, page size, and the web page's colours and fonts.
- **Advanced**: custom Typst and CSS (choose, replace, remove, saved at once), "Export a starting point…" (`profile theme export` into a chosen folder) and the trust note.

A setting set back to the base theme's value is left unset. A logo and custom files need a saved profile. "Remove the theme…" sits at the foot of the page. It is allowed only while every language has a Word template, and asks first.

## Texts of the language

Five texts, each with "+ Field" to insert a field token: Header, Footer, Notice, Cover note and Closing text (the last two are multi-line).

- The default language edits the family's text. Another language edits its own override, dropped once equal.
- A language without a text of its own shows the default language's as a placeholder ("As FR: {title}"). For the prose texts it adds that the text will be in that other language in the documents.
- Clearing an inherited text stores `""`: nothing in that language.
- A switch, for a language with a Word template, sets `theme.pdf: default`, so that its PDF comes from the theme. Off removes the key, and an override that sets nothing leaves the variant.

## Theme words

A window opened from a language card or from Appearance, on one language at a time, with a search and "Changed only". The 26 words come in five groups (alerts, contents and notes, cover page and history, memo, specification and page numbers).

- Each row has a plain label in the interface language saying where the word shows (its key is only the tooltip), an input whose placeholder is the built-in word, and, once changed, a button back to it.
- The built-in words come from the app's `built_in_words` command (`formwork theme words`). A language without built-in words (outside en, fr, de, es, it, nl, pt) shows a note, and English placeholders (SMP-19).
- The footer counts the changed words and shows "Page 3 of 12" with the words as set.
- "Apply" writes the draft of every language into the editor, only the words that differ from the built-in ones. It is kept until Save, and the theme previews refresh.

## Theme preview

The preview column shows "PDF" or "Web page" for the language shown, 350 ms after each edit, from the profile as edited. The app installs the draft in a temporary store, and the `formwork` CLI renders the pages (`render-theme`) and the page (`render-page`) of the same sample (ops `render_theme_preview`, `render_theme_page`), so the app links neither Typst nor the shipped fonts.

- Theme previews are rendered on demand and cached under `cache/previews/<id>/theme/<lang>/<key>/` (§12), never stored in the profile. The web page of a profile shown as installed is cached there too. The CLI and the MCP server share that cache.
- The page is written under `cache/theme-files/<id>/page/<lang>.html`, named after the language it resolves to, with a content security policy that refuses scripts and every request, and shown in a sandboxed frame.
- Only page 1 gets its thumbnail with the preview, the others when a pager or the preview window opens.
- The previews of a profile not installed (a new one, the gallery's) go under `cache/theme-files/`, beside the preview cache, which a read of the Word previews never clears.
- A gallery tile is a PNG at the thumbnail width, at a path known from the release, the theme and the interface language (`cache/theme-files/cache/previews/formwork-gallery-v<release>/`), so a start finds it without a render. The missing tiles are drawn together by one run of the helper, with no profile package written.
