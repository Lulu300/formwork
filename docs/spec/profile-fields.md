# 6.1 Profile: fields

## Target and keys

| Target | Meaning |
|---|---|
| `cc:<tag>` | Word content control with this tag or title. A control tagged `formwork:<key>` [marks](template-marks.md) the field `<key>` |
| `prop:<name>` | Document property (also shows in SharePoint columns): a standard one, case aside, or a custom one. Standard: the core `Title`, `Subject`, `Author` (`Creator`), `Keywords`, `Description` (`Comments`), `Category`, `Status`; the extended `Company`, `Manager`; the cover page `Abstract`, `PublishDate`, `CompanyAddress`, `CompanyPhone`, `CompanyFax`, `CompanyEmail` (Word's custom XML part, created when missing). Any other name is a custom property |
| `text:<placeholder>` | Literal text, searched in body, headers and footers. `#n` picks the n-th occurrence. Only the placeholder is replaced (`Version : x.yz` keeps its label) |
| `choice:<label>` | Group of checkboxes next to a label. The option matching the value is checked, the others unchecked; with `multiple`, the option of each value. A group marked `formwork:<key>` is found by its mark first, then by the label |

- `source` reads another front matter key (default: the field key).
- `label` is the name shown in the conversion form. Without one, the app shows its usual name for a reserved key, else the key.
- `format` sets the date format, guessed from the placeholder (`JJ/MM/AAAA` → `dd/MM/yyyy`). A placeholder that does not look like a date, such as `[Nom du vérificateur]`, gets none. An empty `format` (`format: ""`) makes the field free text: its value is shown as written (§6.2).
- A version is always shown exactly as written. Its `format` (`x.y`, `x.yz` or `x.y.z`) only shapes the first version, when the document has none yet (`1.0`, `1.00`, `1.0.0`).

**Empty fields.** An optional field without a value shows nothing: a `cc:` control loses its placeholder text and look, and a `text:` placeholder is removed while its label stays. `prop:` and `choice:` targets keep their template value. No warning. A required field without a value stops the conversion; with `--allow-missing`, it keeps its template text, with a warning (TPL-01, TPL-06).

**Defaults** (`default`). A fixed text (`default: Limitée`), or for a date field `{date: conversion}` (the day of the conversion) or `{date: file}` (the day the input file was last modified, in local time). A default is used only when the document has no value (§6.2). A number written without quotes is read as its text; quote `"1.10"` to keep its zeros.

## Date formats

LDML letters: `d` (day, `5`), `dd` (`05`), `M` (month, `3`), `MM` (`03`), `MMM` (abbreviated month: `Nov` in English, `nov.` in French), `MMMM` (`novembre`), `yy` (`26`), `yyyy` (`2026`), `EEE` (abbreviated weekday, `jeu.`) and `EEEE` (weekday, `jeudi`). Other characters are copied. Word's weekday letters `ddd` and `dddd` read as `EEE` and `EEEE` (TPL-26).

Month and day names exist in English, French, German, Spanish, Italian, Dutch and Portuguese. They follow the document `lang`, else the language of the profile variant. A language without names gives English, with a warning only when the document asked for it (FMT-07).

## Options and several values

`options` lists the values a field offers, in template order: the boxes of a `choice:` group, the items of a drop-down list (TPL-25), or a list for any other place, which the conversion form offers. A value outside them keeps the rule of its place: a `choice:` group leaves its boxes (TPL-06), a drop-down list writes it (TPL-25), any other place writes it + warning (TPL-41). Option aliases count as options.

- **`multiple: true`**: the field holds several values. The front matter gives them as a YAML list. An explicit value (`--set`, given once per value, which a repeated key without `multiple` refuses, §12; MCP `values`, the app's form) and a fixed default give one value per line. A scalar is one value. A date field formats each value.
- **`join`** (`line` or `comma`; `line` when unset): how a text place or a content control shows the values, one per line, or on one line separated by `, `. A `choice:` group checks the box of each value. A drop-down list holds one item and gets the first value + warning (TPL-41): that is a list of another tool (`drop_down` in its place), since Formwork marks a field with several values otherwise. A theme shows them on one line, separated by `, `. [Marks](template-marks.md) says which control it gets.
- **Keys that hold one value.** `multiple` on a field whose source is `date`, `version`, `lang`, `profile` or `toc` stays in the file as written, and the form, the fill, the marking (a date field keeps its picker) and the read-back ignore it. Several values for one of them are refused. `title`, `subtitle` and `status` hold the values as lines of their text. `author` is a list (§6.2).
- **DOCX → MD** gives the values back as `source` holds them: split on the line breaks or on `, ` as `join` says (a value such as `1,5` stays whole), each date in ISO form, and the checked options of a `choice:` group. A field without `multiple` reads back as one value. Extra values typed in Word for a key that holds one value are not read back: WRD-11 warns and the key keeps its value.
- **`join: comma` and values with a comma.** A value that holds `, ` ("Paris, France") stays whole after an edit in Word when the document held it, or when it is an option, an option alias or the default of the field. Any other value typed in Word with `, ` inside cannot be told from two values and comes back as two. A warning says so (WRD-11, WRD-09 in plain mode), except when only one of the two is unknown and the list has no more values than before: `Paris, Texas` typed where `Paris` is known looks like an edit of one neighbour. Choose `line` for such values, or add them to `options`.
- Both keys are written only when set. Formwork 4.11 and older read the field as one value, joining a list with the author separator (FMT-06), and drop the two keys when they save the profile.

## Option aliases

`option_aliases` holds, by field key, the option labels of other languages, each mapped to the option at the same position (`Limitée: Restricted`), for the fields of a variant that have `options`. A value that names an alias checks the box or picks the item of its option, unless it is one of the variant's own options, which wins.

- **Written** when a checkbox group or drop-down list is matched at the same position in a new template (TPL-22) or associated by hand, even when it changes kind: in that variant, the old options to the new ones.
- **Other languages.** A conversion with a Word template also takes as aliases the options and aliases of every other variant with a Word template that has the field with as many options, whatever its kind, each naming the option at the same position. So one Markdown file converts in every language of the family. A value that is no option and no alias still warns (TPL-25 for a list).
- **DOCX → MD**: the front matter gets the option the document shows, in the language of the variant read, never an alias.
- A language without a Word template has none and gives none: its theme outputs show the value as written.
- It is a variant key: Formwork 4.0.x keeps it and converts without it (PRF-06).

## Property fields

A new profile with a Word template gets one optional field per standard document property that no field targets yet, so that `formwork new` and the conversion form list them: `title`, `subject` (reading `subtitle`), `author`, `keywords`, `description`, `category`, `status`, `company`, `manager`, `abstract`, `publish-date` (format `yyyy-MM-dd`), `company-address`, `company-phone`, `company-fax`, `company-email`, each a `prop:` target with the property's name.

- A field that targets the property already, enabled or not, keeps its key and gets no twin. A key taken by another field gives `key-2`, which reads the front matter key `key`: a `title` text place gives `title-2: { source: title, target: "prop:Title" }`.
- Each `prop:` field of the new profile without a default takes the value the template sets for its property (`Company: ACME` gives `default: ACME`), except `Title`, `Subject` and `Author`, which describe the template and which every conversion resets (TPL-12).
- Every path that creates a profile does it: `profile new`, MCP `save_profile` with a template, with or without a mapping, `inspect` and MCP `inspect_template` (the proposal), the app's new profile from a template or the blank one. Existing profiles are not changed. To leave one out, disable it. A theme-only language gets none.

## Linked properties

`linked_properties: [Title, Company]` names the standard properties that Formwork binds to the content controls showing their value (TPL-40), so that Word keeps the property and every place in sync, as Insert > Quick Parts > Document Property does. [Filling](template-fill.md#linked-properties) says how.

- A property is linked through its `prop:` field: the controls are those of the enabled fields that read the same front matter key, such as `title` (`cc:formwork:title`) for `title-2: { source: title, target: "prop:Title" }`.
- A custom property, a property no field targets or a value that shows in no content control cannot be linked: TPL-40 warns and the places are filled as before.
- It is a variant key: Formwork 4.9 and older keep it and convert without the links (PRF-06). They also write the extended and cover page `prop:` names as custom properties.
