# What's new

<!--
The short "what's new" the app shows after an update, in English (SPEC §14, Updates). The
full CHANGELOG.md stays the reference, in English only, on the GitHub release page.

- One section per release, newest first: `## <version>`, then at most five short lines,
  each starting with `- `. Other lines are left out.
- Write for the people who use the app: what they see, what they can now do, what works
  better. Never crates, CI, APIs, file formats or warning IDs.
- Every app language has its own file in this folder, with the same versions.
- The release package writes the section of its version in every file (docs/RELEASE.md
  §1). Until then the section holds the line `- TODO`, which `npx vitest run` refuses once
  the app has that version.
-->

## 4.15.1

- When you convert, a file name whose extension does not match the format you chose is reported at once.
- Back in Markdown, Formwork now also warns you when a single column was widened in Word, and warns less often for nothing after you split or join cells.
- A Word document can no longer be replaced by its own review file.

## 4.15.0

- The AI assistant no longer holds on to memory from one conversion to the next, and the app frees more of it after "Check".
- Converting a document with pictures takes much less processor time.
- Back in Markdown, Formwork warns you when a picture resized or cropped in Word, or a widened column, cannot keep that setting.
- A damaged or oversized file no longer crashes the conversion: what is lost is reported.
- On Windows, replacing a file that another program is reading no longer fails as "read-only".

## 4.14.0

- The app, the command line and the AI assistant can now do the same things: what one offers, the others offer too.
- A "New version" button writes the next version with a note and an author, and a small button edits the whole version history.
- On the work screen, set the options of one conversion: PDF engine, formulas, diagrams, layout, typography and file name.
- Check a Word template whenever you want, or inspect one before creating a profile; fields can be reordered and can share a value.
- A Word file saved by another program, such as Google Docs, now gives its fields back in Markdown.

## 4.13.0

- Converting is faster and uses less memory, in the app and on the command line.
- The app is lighter: the profile list, the theme gallery and the pages you reopen show up faster.
- The AI assistant stays responsive during a long export, can cancel it, and frees its memory when idle.
- A file Formwork rewrites keeps its Finder tags, permissions and links.
- Pinned folders show up-to-date counts and their latest conversion.

## 4.12.0

- Fields in the form show their default value, and a field can be a list with one or several choices, take several values, or offer a calendar for dates.
- A profile can be deleted straight from the list.
- Linked document properties are shown only when they work, and say why when they do not.
- Amounts in tables line up on the right, and a list stays on the same page as the sentence that introduces it.
- Every layout setting has "As the template", table layout can be baked into the template, and Word can fill the table of contents page numbers when a document opens (optional).

## 4.11.0

- On Windows, a minimized app no longer holds on to your folders, and a USB drive can be ejected.
- Changes made elsewhere show at once, even while the app is saving.
- A template that SharePoint or ONLYOFFICE broke now has a "Repair" button.
- ONLYOFFICE PDFs show the right text in header fields, and new fonts are picked up without delay (on Linux, just Xvfb).
- The CLI and the AI assistant (MCP) now use the same font folders as the app.

## 4.10.0

- The app now follows changes made elsewhere at once: profiles, previews, the open Markdown file and pinned folders refresh with no restart.
- ONLYOFFICE and Euro-Office can now make the PDF, with the right page numbers in the table of contents and newly installed fonts picked up. Choose them in Settings.
- Drop-down lists convert in every language of a profile, as checkbox lists already did.
- Document properties (company, manager, author...) now have their own fields, with the template's values as defaults.
- PDFs made with LibreOffice now show the right text in headers that display a field, and on the Mac they use the Mac's fonts.

## 4.9.0

- Templates with a version table made for Word's + button now work: Formwork fills one row per entry, and the + button still adds a row with a working date picker.
- French dates now write the first of the month as "1er", as French Word does.
- The app uses less memory, at rest and after you have visited its screens.
- Opening Formwork on an empty folder no longer shows the "updated" window.

## 4.8.0

- A progress bar now shows the download and the installation of an update, so you can see that something is happening.
- After an update, Formwork comes back to the front and tells you what has changed, in a short window like this one.
- The update banner is tidier: its text and its buttons are now on the same line.
- Linux: the app can now install its updates itself.
- Linux: new AppImage, a single file that runs without installing anything.
