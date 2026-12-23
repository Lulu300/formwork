# 14. Desktop app: picker, work screen and result

A drop, "Choose a file…" or the [home page](app-home.md) opens a `.md` or `.docx` through the profile picker, then the work screen. Another file gives a message instead.

## Profile picker

It fills the Convert tab: the file's name and folder with "Change…" and ✕, a search, "Group by" organization or kind, and the file's language with its source (a guess from the text says so).

- **Preselected.** The profile the file names, else the pinned folder's, else the Settings default. Enter or a click confirms it.
- **Lists.** "Most used" comes first, then the groups, which fold, then "Built-in themes". A click on a cover picks the variant of the file's language, else the profile's default one. A language pill picks another. The arrows move between the covers, Escape closes.
- **Outputs filter.** `All · Word · Theme`, next to "Group by", here, in the Profiles list and in the pin window, kept for the session like the search. The built-in `default` and a profile the file names stay listed.
- **Organization filter.** The pill of the top bar lists every organization with its profile count, the profiles without one, and no filter. The choice is saved (`organization` in `settings.json`: `null` for all, `""` for the profiles without one). It narrows the picker, the Profiles list and the default profile choice, under a line that names it with "Show all organizations". The built-in `default` and a profile the file names stay listed.
- Settings › Conversion uses the same picker for the default profile.

**Built-in themes.** They show with their count and "PDF and web page without a profile", folded at first and open in the "Theme" view. They never show in the "Word" view, nor when the picker chooses the Settings default profile. Each card shows a sketch, the name and the purpose; the names come from `built_in_themes` in the interface language (Paper, Article, Report, Memo, Spec, Docs, Handout; the ids stay English). A Markdown file whose front matter names one (`formwork: theme`, read with `document_choice`) has it preselected. A pinned folder's theme applies to Markdown files only: a Word file there takes the default profile. Picking one converts with `theme` instead of a profile: 02 Profile shows the theme and a list of languages set on the document's language as found ("Unknown" when none is), 03 says that the fields come from the front matter, 04 offers PDF and Web page.

## Work screen

1. **01 File**, with "Change…" and the [document tools](app-document.md#document-tools).
2. **02 Profile**, with its small cover (a click shows the template pages large), "Change", which opens the picker, and the language switch. Switching reloads the fields and keeps what was typed. So does a save of the profile in the Profiles tab meanwhile.
3. **03 Document fields**: see [document fields](app-document.md).
4. **04 Output**: the formats, the folder with "Modify…", the exact names `output_paths` gives (read again after each conversion), the closed area "Options for this conversion", then Convert.

Convert stays off while a required field is empty. "Convert anyway" converts with `allow_missing`. A Word input uses the same cards, and its result lists the review file.

**Formats.** The outputs are "Word" (`.docx`), "PDF" and "Web page" (`.html`), or Markdown and PDF for a Word input. The formats checked at first are the Settings `default_formats` among what the language allows, else PDF.

- A profile with a Word template and a theme lists Word, PDF and Web page as rows, each enabled by what the language allows ("no Word template in Spanish"), with the theme's name on the Web page row. Other profiles show boxes in the heading, with only their formats (a theme-only profile: PDF and Web page).
- Changing the language reads the allowed formats again. A language without a Word template has no Word output, and its PDF comes from the theme. The boxes the user wanted come back with a language that allows them.

**PDF source.** The PDF row switches between "from Word" and "Theme". It starts on "Theme" when the document's `formwork: pdf` asks for it, else when the language's `theme: { pdf: default }` says so, else on Word. One conversion makes one PDF. The file list tags it "Word" or "theme" when the profile has a theme.

**What runs is what the screen shows**, with the CLI's precedence:

- A theme PDF asks `pdf_engine: theme`.
- A PDF from Word asks the Settings engine when one is chosen, else nothing, so that the document's and the profile's `pdf_engine` apply. When a theme key would then win (`formwork: pdf: theme`, or the language's `theme: { pdf: default }` without `formwork: pdf: word`), it asks the document's Word engine, else the variant's, else `auto`, never the theme.
- A conversion without a PDF asks no engine.

## Options for this conversion

What the CLI and the MCP server switch for one conversion, the work screen switches too, in an area closed by default that says only how many options are changed.

| Option | Choices |
|---|---|
| PDF engine | Default with the name that applies, Automatic, Word, LibreOffice and ONLYOFFICE as the Settings probe found them (all while it has no answer), and Theme for a Markdown input whose profile has a theme and a Word template. Shown only while the conversion writes a PDF that can come from Word. Choosing Theme or a Word engine moves the PDF source of the output row. When they disagree, the row moves this choice back to Default |
| Layout, typography | Profile default (yes or no) / No |
| Formulas, Mermaid diagrams | Profile default, or Document default when the front matter sets `formwork: math` or `mermaid` / Yes / No |
| Output name or path (`output`) | A bare name goes in the output folder shown, a path is used as typed. The extension must fit the first output; a DOCX or a Markdown alone also takes no extension or one that names no format. The area says at once which extensions fit. The ticked formats decide what is written, never the name |

- The engine's default is the Settings engine, else the document's `formwork: pdf_engine`, else the profile's.
- The request carries `skip_layout`, `skip_typography`, `math` and `mermaid` only when set and only for a Markdown input, so a Word input never gets `PDF-10.options-unused`. `output` and `pdf_engine` go with both.
- The options reset when another file is chosen, and stay when the profile or its language changes. The PDF retry uses them. "Convert again" from the home page starts without them.

## Result

A card under Convert lists the files written, each with "Open" and "Show in folder" (Finder, Explorer or the folder per OS), what else happened, and the warnings as `ID: message` in the interface language. A web page opens in the default browser.

- **Partial result.** When the PDF fails, the document is kept. The card says that the PDF was not made and why, and offers "Retry the PDF". A window, over whichever tab is on screen, shows the technical detail, which can be copied. It never shows as a success.
- **After the conversion**, the Settings action runs: show the result, open the file, show it in its folder, or nothing. A message with "Open" and "Show in folder" says that the conversion is done when the result is not on screen.

**Existing file.** With the "Ask" rule, a window offers to keep both (with the name the new file gets) or to replace, "Do the same for the PDF" when the PDF exists too (else it asks again for the PDF), and "Don't ask again", which saves the choice as the rule.
