# 7.1 Typography

Each variant can make the text of the Word output follow its language's typography, rule by rule. The rules run at MD → DOCX only: the Markdown source is never changed (TXT-07, TYP-01…TYP-05). The [theme outputs](profile-theme.md#per-language) use the same rules.

```yaml
typography:              # in a variant; every key is optional
  space_before: thin     # before ; : ! ?   thin | nbsp | none | keep
  quotes: french         # straight "…"     french | english | german | keep
  apostrophe: true       # ' that marks no quote → ’ (l’été, ’90s)
  ellipsis: true         # ... → …
  em_dash: semicolon     # spaced —         keep | semicolon | comma | colon | en_dash | parentheses
  dates: "d MMMM yyyy"   # keep | a date format
  numbers: french        # keep | french | german | english | plain
  hyphenation: true      # Word's automatic hyphenation (off unless set)
```

## Rules

| Rule | Choices |
|---|---|
| `space_before` | `thin`: U+202F before `; ! ?` and U+00A0 before `:` · `nbsp`: U+00A0 before all four · `none`: spaces there are removed · `keep` |
| `quotes` | Straight quotes that pair up. First level, then second level for nested double quotes and for single quotes: `french` `« … »` with U+202F inside (guillemets typed by hand get them too), then `“ … ”` · `english` `“ … ”`, then `‘ … ’` · `german` `„ … “`, then `‚ … ‘` · `keep` |
| `em_dash` | An em dash with a space on each side, between two words, becomes `;`, `,`, `:`, a spaced en dash `–`, or parentheses: two dashes of one sentence enclose the remark, a lone dash opens one that closes at the end of its sentence (else it stays); dashes never pair across sentences. A dash in a range or a compound (`1990—2000`) stays |
| `dates` | Rewrites ISO dates (`2026-11-12`) and dates with a month name of the variant language (`12 novembre 2026`, `November 12, 2026`) with the format (tokens: §6.1) |
| `numbers` | `french` `1 234,56` (U+202F) · `german` `1.234,56` · `english` `1,234.56` · `plain` `1234,56` |
| `hyphenation` | On adds `w:autoHyphenation` to `settings.xml`, off removes it |

**Defaults.** A variant without a record, or a rule the record leaves unset, takes the default of the variant language (its primary subtag). Hyphenation is off in every language and a profile turns it on explicitly: Word hyphenates the whole document, the template's cover included, and would break its labels in narrow cells.

| | `fr` | `en` | `de` | Other languages, `und` |
|---|---|---|---|---|
| `space_before` | `thin` | `none` | `none` | `keep` |
| `quotes` | `french` | `english` | `german` | `keep` |
| `apostrophe`, `ellipsis` | on | on | on | off |
| `em_dash` | `semicolon` | `keep` | `keep` | `keep` |
| `dates` | `d MMMM yyyy` | `keep` | `keep` | `keep` |
| `numbers` | `french` | `keep` | `keep` | `keep` |
| `hyphenation` | off | off | off | off |

**Date format errors.** A `dates` format that cannot be written in the variant language (e.g. month names Formwork lacks) turns the dates rule off, with an FMT-07 warning.

## Where they apply

The text of the body (paragraphs, headings, lists, tables, quotes, callouts, footnotes, link text) and the field values a profile fills. A rule sees the whole paragraph across its formatting runs (`**Note** :`). In a field value, the dates and numbers rules skip a value shaped by the field `format` and the version; `choice:` values are left. Heading slugs come from the Markdown text, so `#anchor` links keep their target.

**HTML.** Text that Formwork writes into Word as text is typeset like any text: the text of inline tags such as `<span>`, of HTML blocks rendered as text (HTM-01) and of merged-cell tables. The text inside code-like tags (`code`, `kbd`, `samp`, `var`, `pre`) is never typeset, nor, since Word only gets the text, the same text elsewhere in the body.

**Never** (TYP-01): code spans and blocks, code-like HTML tags, HTML tags and attributes, link targets and titles, autolinks, URLs and e-mail addresses written in the text, times and other digit:digit forms (`14:30`, `1:1000`), comments, math, front matter keys, Word field codes, and template text that Formwork does not write.

## When in doubt, leave as is (TYP-03)

- **Dates.** Left: numeric dates (`03/04/2026`, `12.11.2026`), dates glued to other text (`REF-2026-11-12`, `2026-11-12T10:00`), impossible dates, and ordinals (`1er novembre`).
- **Double quotes.** Straight quotes that do not pair up (an inch mark `12"`, a quote left open) leave every double quote of the paragraph as written.
- **Single quotes.** One is an apostrophe when in doubt: always between two letters (`l'été`), never a quote mark next to a digit (`'90s` → `’90s`; a foot mark `5'` stays). They pair only when all the others of the paragraph form clean pairs within one sentence, an opener at a word start and a closer at a word end with at least two letters between (`'oui'`). Otherwise none pairs, and each goes through the apostrophe rule (`rock 'n' roll` → `rock ’n’ roll`, `students'` → `students’`).
- **Numbers.** One is rewritten only when its separators can be read one way:
  - a lone decimal comma (`3,14`) with French numbers, or next to a currency or percent sign (`3,14 %`) with the other styles, since `(3,4)` may be a pair of numbers;
  - a lone decimal point next to a currency or percent sign (`12.5 %`);
  - both marks (`1.234,56`, `1,234.56`), or thousands repeated or grouped by no-break spaces (`1,234,567`, `1 234`).
- **Numbers left:** `1,234` and `1.234`, integers without separators (years, codes, postal codes), versions and section numbers (`1.2`, `v2.0.1`), IP addresses, phone numbers, numbers glued to letters or signs (`A4`, `12kg`, `#12`, `-12,5`), and numbers next to a plain space and another number.

## Way back

Source reuse sees a block that differs from its source only by typography as unchanged ([§8](docx-to-md.md)). A field value is recorded as the document shows it, typography included (WRD-11). An edited block comes back as Word wrote it.

## Bypass

`convert --typography off` (MCP `typography: false`) skips every rule for one conversion, hyphenation included: `settings.xml` stays as in the template. A profile can set `enabled: false` in the record for the same effect.
