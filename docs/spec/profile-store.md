# 6.1 Profile: store, previews and pending templates

Where the store lives: §12.

## Profile store

A package is found by its file name, `<id>.formwork-profile`. `list` skips a package whose file name differs from the `id` in its `profile.yaml`, like a corrupt file, with a PRF-01 warning naming the file, so `list` and `load` always agree. A save writes a temporary file in the same folder, then renames it over the package, so a reader never sees half a file.

**Reading less.** Reads take only what they need:

- `list` checks a template stored as Formwork writes it from the zip directories alone, its own read in place, never inflating it (a compressed template is read whole). It gives the same errors and warnings as a load, except that damaged bytes inside a template or a preview image fail only the read of that whole entry.
- One language (`load_variant`: conversions, theme renders) reads `profile.yaml`, that language's template and previews and the theme files whole. It never reads the originals, the other languages' previews or the files this version does not know, and reads the other templates only a piece at a time, for the profile hash.
- One language's Word previews (`load_previews`) read those previews whole and the templates a piece at a time, for the Word hash.
- The theme previews and web page in the cache are keyed by what the hash covers, so a render made before shows with only `profile.yaml` and the zip directories read.
- A template whose bytes are damaged fails only the whole read of it. A conversion, a preview render or a read of previews then gives one error `PRF-13.template-damaged` that names the profile, the language and the template, in the CLI, the MCP server and the app.

## Previews

A variant may carry PNG images, about 800 px wide, of the first 4 pages of a sample document made from it, and a record: the sample's page count, the engine that exported it (`word` or `libreoffice`), when (local time), and the hash of the profile it was rendered from (absent in older records).

- **Sample.** Markdown converted with the variant, every enabled field filled: today for a date, the default or first option for a choice, the first version of the field's format for the version (with one history entry, so the version table shows), else the field label, else a readable form of its key in the variant's language (English, French and German words; English otherwise). Fields that read the same key share the value of the first of them. Its body is short, with two heading levels, so the table of contents shows.
- **Render.** It is exported to PDF like a conversion (§11), and `formwork-pdf` draws the pages with `hayro`, a PDF renderer in pure Rust, the same on every OS. Nothing renders on its own: `profile new` and `profile import` never start an engine. A failed render keeps the template and the earlier images, and returns the engine error.
- **In the package.** The images travel with the export and import of the profile, and the profile hash ignores them. Replacing a variant's template removes its images. Previews that cannot be read (a broken record, a missing image, a file that is not a PNG) are left out with a warning, and the profile stays usable (PRF-05). At most 4 images per variant are read.

**Cache.** For the app, the images are copied to `cache/previews/<id>/<lang>/<key>/<n>.png` in the Formwork folder. The key comes from what the Word pages draw (the hash text and each template) and the images, by the size and CRC-32 that the package's zip directory declares for each entry, so an edit that keeps both for every entry reuses the cached images. Each copy removes what is stale in the profile's folder: other images of the variant, removed variants, theme previews of a removed language or theme part. The folders of every profile no longer installed go when the cache is pruned: at `profile remove`, MCP `remove_profile` and the app's start.

**The built-in `default`** ships with its previews (`profiles/default/previews/en/`, built into Formwork), so it shows its pages with no render on the user's machine. The maintainers render them with `scripts/default-previews.sh` whenever `profiles/default/` changes; a test fails while the hash in their record differs from the built-in profile's.

- Rendering the built-in `default` never installs it, since an installed copy would stop later releases from updating it. While no installed profile replaces it, the new images and record live in `cache/previews/default/<lang>/<hash>/`, under the hash of the built-in profile, and show instead of the shipped ones (also when the cached ones cannot be read, with PRF-05).
- An installed `default` shows its own previews, or none: its first save keeps the shipped ones, since its template is the same. A new profile started from the blank template takes none.

## Pending templates

While a [replaced template](template-replace.md) is not accepted (TPL-23), the store keeps what the variant was before, outside every package. `.pending/<id>/<lang>/` in the profile folder holds:

- `previous.formwork-profile`, the package file as it was before the first replace not yet accepted, byte for byte (absent when the profile was the built-in one, not installed). A second replace keeps the first previous file;
- `replace.json`, the report of the last replace with the SHA-256 of the template it installed. Its presence makes the variant pending.

What ends the pending state:

- **Accepting** deletes the folder.
- **Going back** installs the previous file as it was, or, when the profile changed otherwise since, puts back that variant only (its template, settings and previews).
- **Removing** the profile or that language, importing a profile over it, or `profile new --force` deletes its pending templates.
- **Another template.** A variant whose template is no longer the one the replace installed (a bake, which keeps the baked template; an edit by an older Formwork; a profile folder copied over) is not pending. Its pending state is deleted when it is next listed, checked, accepted or restored, so going back never puts an old variant over another one.

Older Formwork versions do not see it: a store lists only the `*.formwork-profile` files of its folder itself, and export, bundles and import handle packages alone, so a pending template never leaves the computer. When the app copies or moves the profiles to another folder (§12), it takes the packages only: a pending template stays in the old folder, and the new template stays installed. An id or a language is a plain file name on every system (no `/`, `\`, `:`, `<>"|?*` or control character, not `.` or `..`), so `.pending` paths never leave the folder.
