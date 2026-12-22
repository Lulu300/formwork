# 12. CLI: themes in a profile

The theme part of a profile is in [§6.1](profile-theme.md), the built-in themes in [themes.md](themes.md).

- `theme list` prints one line per built-in theme: id, name and purpose.
- `theme words` prints the 26 words a theme writes on its own in the language `--lang`, each with its source: built-in, `--profile`, or English for a language without built-in words.
- `profile new --theme <id>` makes a profile without a Word template, whose theme starts from that built-in theme, with one language per `--lang` (comma separated, default `en`) and the fields title, subtitle, author, date, version and status. It is format 3 (§6.1).
- `profile variant add --no-template` adds a language that the theme alone serves. `profile template replace` gives such a language [its first Word template](cli-templates.md).

## Set and remove

`profile theme set <id>` adds the theme part or changes it. `<base>` sets the built-in theme it starts from. `--look <theme.yaml>` replaces the whole record with a file that holds it, as `profile show` prints the value of `theme:`.

- **Named files.** The files the record names (`logo: theme/logo.svg`) are read from beside it (`<folder>/theme/logo.svg`). One not there keeps the installed file, else SMP-16. A link that stays inside that folder is followed, one that leads out of it is an error. An installed file that only the replaced record named, such as an old logo, is dropped.
- **Texts.** `--look` also reads `<folder>/texts/<lang>.yaml` when the folder has some. Each file replaces its language's texts and words (and typography) and keeps that language's `pdf` unless the file gives one. A file for a language the profile lacks is an error that names it and changes nothing. A folder without `texts/` changes no language's texts.

`profile theme remove` removes the theme part and the language overrides. It is refused while a language has no Word template.

## Export

`profile theme export [-o <folder>]` writes a folder that `profile theme set <id> --look <folder>/theme.yaml` reads back:

- `theme.yaml`, the record, with `custom` set;
- the profile's `theme/` files and, when the profile has none of its own, commented starters `theme/custom.typ` and `theme/custom.css` (theme API 1);
- `texts/<lang>.yaml`, one per language: its override without `pdf`, each text it inherits from the family as a comment (`# header: {title} (from theme.yaml)`), and all 26 words, the changed ones as values and the others as comments with their built-in word.

## Typography

`profile typography unlink` gives a language's theme outputs their own typography: a copy of the variant's, stored as `theme.typography` of that language's override. `link` drops it, without asking, so the theme outputs follow the variant's typography again. Both default to the default language. A profile without a theme is refused.

## Theme previews

`profile preview --part theme [--lang] [-o <folder>]` renders the theme's first pages of a sample (every enabled field filled) to PNG through the theme helper. `-o` copies them as `<id>-<lang>-theme-<n>.png`.

- They are kept in `cache/previews/<id>/theme/<lang>/<key>/` of the Formwork folder, never in the package. The key comes from the profile hash, the language and the Formwork version.
- The cache is read before any render, so the same call finds them there, with the warnings of their render.
- Beside the images, `render.json` records the render (its page count, how many pages it drew, what it warned about), and `page.html` keeps the theme web page of the same sample once the app has shown it.
