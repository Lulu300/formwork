# 10. Templates: marking the template

TPL-28, TPL-29. A profile works with a copy of the user's template in which each place a field fills carries an invisible content control tagged `formwork:<key>`. The user's file is never changed: the profile keeps it as given, as the variant's `original` ([§6.1](profile-compat.md#originals)), and `templates/<lang>.docx` is the marked copy.

## When

- `profile new` and `save_profile` with a template, `variant add` with a template and `template replace` mark the new copy by themselves, unless the file already holds `formwork:` marks, which are used as they are. A copy of a marked variant keeps its marks and original.
- An existing profile is marked only by `profile template mark <id> [--lang] [--dry-run]` (MCP `mark_template`, an app button), never silently. Its template as it is becomes its original at that first marking, and again when a Formwork 4.0.x replace left the variant's fields targeting marks its template lost (PRF-11, `template-unmarked`; those fields become `disabled` + TPL-20 warning).
- A profile that is not marked is not marked by an edit. Marking an already marked variant changes nothing. A place that cannot be marked stays as it is + warning (TPL-28).

## Targets

- A field whose places are all marked targets `cc:formwork:<key>`. A checkbox group keeps `choice:<label>` and is found by its mark first.
- The marks mirror the field's label, date format and options. A date format makes a date picker, and options a drop-down list, only for a field with one value. A field with `multiple` is marked as a plain text control, which takes several lines (`w:multiLine`) with `join: line` (TPL-41).
- A mark on several controls (one field filling two cells) has one place for each in the places listing, addressed `cc:formwork:<key>#n` in document order. The target without `#n` reaches them all. Giving one of them to a field under a new key (the editor's split) retags only that control on save. The field then targets `cc:formwork:<new key>`, and filling and reading back treat each key's controls on their own.
- A target `cc:formwork:<key>#n` on a variant that is not marked is refused at save.

## Saves

A save that changes the fields of a marked variant (`profile save`, MCP `save_profile`, the app's editor) rewrites the marks in the same save (TPL-29):

- a key rename retags, a format change rewrites the date format, an options change rewrites the list items;
- turning `multiple` on or off switches a mark between a plain text control and a date picker or drop-down list;
- associating, retargeting or splitting a place into its own field moves or adds marks;
- disabling a field keeps its mark.

**Previews.** A marking changes the template bytes but not the pages: `mark_template` keeps current previews current, and says so in its report (`previews`: `kept`, `stale` for those already out of date, `none`). A field edit that rewrites marks makes the previews stale, as any edit of the profile does.

## Export

`profile template export <id> [--lang] --marked|--original -o <file>` (MCP `export_template`) writes the marked copy (default) or the original. A variant that lost its original (PRF-11) gives its template with the marks taken off (`unmark`) + warning; a variant never marked gives its template as it is.

A [bake](template-bake.md) applies to the marked copy; the original stays as the user gave it.
