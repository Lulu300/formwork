# 14. Desktop app: editor, Fields

One list per language, behind the "Variant" selector. A field that a template suggests joins the list as optional. A long list of places scrolls in a box of its own; in a window under 800 CSS pixels high the page scrolls instead. A place column and the place picker are hidden for a language without a Word template, whose fields need no place.

## One field

- **Label and Markdown key.** The key is made from the label for a new field.
- **Markdown key read** (`source`): the field's own key (the default), the key another field reads, picked by that field's name, or another key typed. Saving writes `source` only when it differs from the key. It refuses an empty typed key and fields that read each other's key in a loop. A field reading another key says that the conversion form lists that key once.
- **Place.** Picked among the template's places of a kind (Word input box, document property, template text, check boxes) with the fields already using each, or typed (a new custom property, a text, `#n` for its n-th occurrence), even when the template lists places of that kind. A typed place is checked as the profile reader checks a target.
- **State**: required, optional or disabled.
- **Kind of value**: Text, Date or Version, for any field but one reading `date` or `version`. "Add a field" asks it too. A date takes `dd/MM/yyyy`, a version `x.yz`, text no format.
- **Format.** Date presets, or a custom one typed with French letters (JJ, J, MM, MMM, MMMM, AA, AAAA, JJJJ) and stored in LDML; or the first version's format.
- **Default**, used when the document has no value. For a date: the conversion day (offered first, with the hint "today, when converting"), the file's day, a fixed value or none.
- **Order.** Arrows on each row, and Alt+↑ and Alt+↓ move it. A new order is an unsaved change. The saved order is that of the conversion form and of the Markdown starter.

A field for a standard property cannot be deleted, only disabled, since a new profile would add it again.

**Free-text dates.** The date format list ends with "Free text", hint "no date formatting". It stores `format: ""` (§6.2) and keeps the field a date field in the editor. Such a field offers no date default. For a field of `date`, a note says that Formwork 4.0.3 and earlier show it empty.

## Values to choose from

A list for any field: each value renamed in place, moved or removed, with a last line to add one. The values are the boxes of a check box group, the items of a Word drop-down list, or a list for any other place. The editor keeps them through load and save.

- Renaming a value in place keeps its old text as an option alias (TPL-22).
- **Other names of the values** (`option_aliases`), in a language with a Word template: each value with its other names, each removable, and a line to add one. A name that is a value of the field or already another name is refused. The names of values no longer offered are listed apart, to remove.
- **Several values** (`multiple`) and, once on, "In the document": one per line (default) or on one line, separated by a comma (`join`). The editor does not let the switch on for a drop-down list or a field reading `date`, `version`, `lang`, `profile`, `toc`, `history` or `formwork`. It explains what to change and lets the user turn off an existing incompatible setting (TPL-41).
- A field with values on a Word input box is marked as a drop-down list, which holds one value.
- The Markdown example uses the field's `source` if set, else its key. It shows several values as lines in one quoted string for `title`, `subtitle` and `status`, and as a list for `author` and custom keys (§6.2).

## Associate a suggested field

A suggested field offers to move a disabled field of the variant, or another field of the same kind, to its place instead of adding a new one ([§10](template-replace.md#associating-a-field-by-hand)).

## Linked document properties

Under the fields: Title, Subject and Author, which every conversion writes (TPL-12), every other standard property a field writes, and every property the variant links. Each has a switch "Keep {name} and its places in sync", which adds it to `linked_properties` ([§6.1](profile-fields.md#linked-properties)), saved with the profile.

The engine says, for the fields being edited and the variant's template, whether each link can be made, as a conversion would make it. The switch is on only when the variant links the property and the link can be made, and enabled only when it can. Otherwise it is off and disabled, with the TPL-40 reason in plain words and what to do:

- a custom property;
- no field writes the property (with "Add the field", which adds it as a new profile would, `key-2` reading `key` when the key is taken, labelled with the usual name of the property), or its field is disabled;
- no Word input box shows the key the property field reads: no such field, or its control is not in the template;
- the Word input box that shows it holds no plain text or is bound to other data.

A profile without property fields lists Title, Subject and Author all the same.
