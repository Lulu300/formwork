# WP-83: 4.2 design proposal: theme texts per language and a clearer profile page

Date: 2026-12-06, revisions 1 to 3 the same day (the user's feedback at the end of WP-83: §1.3, §2–§5
and "Later" follow it). Repo at `f464f18` (`main`), read only. `samples/`, the user's Formwork folder, their
profiles and the installed app were not touched. All content is synthetic (Acme, Orbis, Globex).
Mock-ups: `mockups/index.html` shows every picture (14 screens × 1280 × 800 and 900 × 600, light and dark).
They are static HTML built from the app's `tokens.css` and the values of `layout.css`, `base.css` and the
Svelte components, with French strings from `fr.json` where they exist.

## Summary

- **Theme texts.** Three fixed slots join the header and footer: **Mention** (`notice`, one line above the
  title), **Note de garde** (`cover_note`, under the title block or at the foot of the cover) and **Texte de fin**
  (`closing`, after the body). Every built-in theme shows all three. They take plain text, inline Markdown and
  field tokens, and live where the header and footer already live: the family `theme` record for the default
  language, the variant `theme` override for the others.
- **Theme words.** The 26 words of `enum Word` become editable per language: `variants.<lang>.theme.words`,
  only the changed ones. Built-in words grow from en, fr to en, fr, de, es, it, nl (+ pt, D4). Any other
  language gets English + **SMP-19**.
- **Compatibility.** No new format. Every new key sits inside a `theme` record, which 4.1 keeps (SMP-04).
- **App.** Général lists **one card per language**: its Word template on one line, its theme texts and
  words on the other; a new profile opens on one start area. Général and Champs are shared, then WORD › Mise en page and THÈME ›
  Apparence ("Pour toutes les langues" + "Textes de la langue" behind `Variante`). Typographie has a `Word |
  Thème` control, linked per language by default (`VariantTheme.typography` when unlinked).
- **Work:** 6 packages, about **13.5 agent-days**.

## Assumptions (where the brief left room)

- **A1.** The "profile page" is the editor's **Général** section. Adding a level between the list and the
  editor would make every section one click further away.
- **A2.** "Textes…" and "Mots du thème…" on a card open Apparence on that language, scrolled to its texts.
  They do not open a page of their own.
- **A3.** Today the theme words follow the **document's** language (`look::language`: the document `lang`,
  else the variant's). This stays. Profile overrides apply only when the variant in use is that language.
- **A4.** Unread: the theme API 1 guide. Custom Typst and CSS should get the resolved words (check in WP-86).

## 1. Theme texts per language

### 1.1 Fixed slots

| Slot (FR / EN label) | Theme PDF | Web page | Built-in themes |
|---|---|---|---|
| `notice`: Mention / Notice | One line in small capitals above the title. With a cover, at the top of the cover band | Above the title in the title band | all 7 |
| `cover_note`: Note de garde / Cover note | Under the title block. With a cover, at the foot of the cover page above a rule | Under the title block | all 7 |
| `closing`: Texte de fin / Closing text | After the last block of the body, after a short rule, before the footnotes | At the end of `main`, before the footnotes | all 7 |
| `header`, `footer` (exist) | Unchanged | Unchanged (not shown) | unchanged |

Per theme: **report** has a cover, so the Mention and Note de garde go on it. **memo** puts the Mention above
its memo header and the Note de garde under the To / From / Date / Subject rows. **spec** puts the Note de
garde before its revision history. **handout** puts the Note de garde in the margin beside the title.
**docs** puts the Mention above the title in the PDF and in the page, not in its top bar. **paper** and
**article** follow the table. If `cover: true` is set on a theme that has no cover, the Mention and the Note de
garde move to the cover, as in report. Every theme shows every slot, so no setting is ever lost without a
warning.

### 1.2 YAML shape

```yaml
theme:                          # family: the look + the default language's texts (unchanged rule)
  base: report
  header: "{title}"
  footer: "{organization} · Diffusion interne"
  notice: DIFFUSION INTERNE                 # 4.2
  cover_note: "Document préparé par **{organization}** pour un usage interne."   # 4.2
  closing: "Pour toute question : [support](mailto:support@acme.example)"        # 4.2
variants:
  fr:
    theme:
      words: { contents: Sommaire, history: Suivi des versions, draft: Projet }  # 4.2, changed words only
      typography: { space_before: nbsp }  # 4.2, only while FR is unlinked: the theme's own rules (§2.3)
  en:
    theme:                      # this language's override: texts, words and pdf
      footer: "{organization} · Internal"
      notice: INTERNAL USE
      cover_note: "Prepared by **{organization}** for internal use."
      pdf: default
```

- **Content of a slot.** Plain text, **inline Markdown** (emphasis, strong, code, links) and **field
  tokens** as in the header and footer (`{title}`, `{organization}`, `{date}`, any field key). They are filled
  by the same `fill_tokens`, with SMP-15 for a token that matches nothing. Links follow the SMP-11 rule.
  `cover_note` and `closing` accept paragraphs separated by a blank line. In `notice`, a line break becomes a
  space.
- **Not allowed:** pictures, raw HTML and block syntax (headings, lists, tables). They show as plain text (a
  picture as its alt text), with a warning naming the slot: **SMP-20 (new)**.
- **`theme.typography`** has the shape of the variant's `typography`. Absent, the theme uses the variant's
  rules (linked); present, even `{}`, the theme uses it alone (unlinked). It is a language's own setting,
  never inherited.
- **Resolution per language** (same rule as the header and footer, `Theme::for_variant`): the variant's
  text, else the family's. An empty string in an override means "nothing in this language", which differs from
  an unset key. The app writes `""` when the user clears an inherited text (D3).

### 1.3 Theme words

- **Stored** in `variants.<lang>.theme.words`, keyed by `Word::key()` (the 26 keys of §1.4). Only the
  words that differ from the built-in word of that language are stored. An empty value, or one equal to the built-in word, is dropped on save.
- **Not on the family.** A family-level word would leak into every language ("Sommaire" in English).
- **An unknown key** (a word from a later Formwork) is kept and has no effect, with SMP-04. A value that is not
  a string is an error naming the key.
- **Resolution per word,** for the document's language (A3): (1) the override of the variant in use, when its
  language is the document's; (2) the built-in word of that language; (3) English, with **SMP-19**.
- **Built-in table:** one row per word and one column per language, in `crates/docx/src/theme/words.rs`. It
  replaces the `(en, fr)` match in `Word::text`. A test checks that every language has every word.
- **In the app** each word has a label in the UI language that says where it shows ("Titre du sommaire"),
  held in the app's catalog by key; the key is only a tooltip (§2.3).
- **"Page 3 of 12"** stays `Page` + number + `of` + total. A language with another word order is out of scope.

### 1.4 New languages

Draft translations, **synthetic, to be reviewed by a native speaker** before the release (marked
`// review` in the table):

| key | de | es | it | nl | pt (D4) |
|---|---|---|---|---|---|
| note / tip / important | Hinweis / Tipp / Wichtig | Nota / Consejo / Importante | Nota / Suggerimento / Importante | Opmerking / Tip / Belangrijk | Nota / Dica / Importante |
| warning / caution | Warnung / Vorsicht | Advertencia / Precaución | Avvertenza / Attenzione | Waarschuwing / Let op | Aviso / Atenção |
| contents / on-this-page | Inhaltsverzeichnis / Auf dieser Seite | Índice / En esta página | Indice / In questa pagina | Inhoudsopgave / Op deze pagina | Índice / Nesta página |
| footnotes / back-to-text | Fußnoten / Zurück zum Text | Notas / Volver al texto | Note / Torna al testo | Voetnoten / Terug naar de tekst | Notas / Voltar ao texto |
| abstract / history | Zusammenfassung / Versionsverlauf | Resumen / Historial de versiones | Riassunto / Cronologia delle versioni | Samenvatting / Versiegeschiedenis | Resumo / Histórico de versões |
| version / date / status | Version / Datum / Status | Versión / Fecha / Estado | Versione / Data / Stato | Versie / Datum / Status | Versão / Data / Estado |
| author / authors / changes | Autor / Autoren / Änderungen | Autor / Autores / Cambios | Autore / Autori / Modifiche | Auteur / Auteurs / Wijzigingen | Autor / Autores / Alterações |
| memo / to / from / subject | Mitteilung / An / Von / Betreff | Memorando / Para / De / Asunto | Promemoria / A / Da / Oggetto | Memo / Aan / Van / Onderwerp | Memorando / Para / De / Assunto |
| specification / draft / figure | Spezifikation / Entwurf / Abbildung | Especificación / Borrador / Figura | Specifica / Bozza / Figura | Specificatie / Concept / Figuur | Especificação / Rascunho / Figura |
| page / of | Seite / von | Página / de | Pagina / di | Pagina / van | Página / de |

- **Dates.** Long dates already have month names in de, es, it and nl (`front_matter::format_date`), so the
  title block reads "4. Dezember 2026" once the words exist. pt has none: its dates stay as written, unless
  D4 also adds month names.
- **Any other language** (`pl`, `ja`…) uses English for each word the profile does not set, with **SMP-19
  (new)**: one warning per conversion that names the language and the words actually shown ("pl: no
  built-in theme words; English used for Contents, Page, of: set them in the profile's theme words"). A
  profile that sets every word it shows gets no warning.

### 1.5 Interfaces

**CLI**
```
formwork theme words [--lang <l>] [--profile <id>] [--json]   # the 26 words, each with its source: built-in, profile, english
formwork profile save <id> --mapping <file>                     # the variant `theme` override takes notice, cover_note, closing, words, typography
formwork profile typography unlink <id> --lang <l>              # copies the variant's typography into theme.typography
formwork profile typography link <id> --lang <l>                # drops theme.typography (no question asked: the CLI's usual rule)
formwork profile theme set <id> --look <folder>/theme.yaml      # also reads <folder>/texts/*.yaml when present
formwork profile theme export <id> [-o <folder>] [--force]      # also writes texts/<lang>.yaml
```
**`profile theme export` folder:** `theme.yaml` (the family record, as today), `theme/…` (as today), and new
`texts/<lang>.yaml`, one per language: its override without `pdf`, with all 26 words listed (set ones as
values, the others commented with their default word) and each inherited text commented ("# header: {title}
(from fr)").
`--look` reads `texts/` when present: each file replaces its language's texts and words, and keeps that
language's `pdf` unless the file gives one. A file for a language the profile lacks is an error that names
it, and nothing changes. A language with no file keeps its override. A 4.1 export folder (no `texts/`)
reads as it does today.

**MCP: still 17 tools**, with new fields only:
- `get_profile` returns the new keys, and per variant `theme_words` (key → `{ text, source }`) and
  `typography_linked`; `save_profile` accepts them in `theme` and in each override (`typography: null` relinks).
- `convert_markdown` and `render_profile_preview` (`part: theme`) show the slots and return SMP-19 and SMP-20.
- `formwork://guide` gains "Theme texts and words", and its test checks the slot names.

**Compatibility (checked in `crates/core/src/theme.rs` on `main` = 4.1.x)**
- A 4.2 profile that uses none of this is written byte for byte as in 4.1: same hash, same previews. The
  format stays 2, or 3 by the existing rule. No new format.
- **4.1 reading a 4.2 profile** keeps everything, `theme.typography` included (4.1's theme then follows the
  Word rules, as if linked). The new keys are unknown keys of an open `theme` record,
  kept through load, save, import and export (SMP-04). An override with only `words` stays an override
  (`VariantTheme::over` counts unknown keys). The 4.1 app drops them in JSON and `over` merges them back.
  4.1 converts without the new texts, with its en/fr words, and warns SMP-04 for each unknown key at each
  load or list: the designed cost, and nothing is lost silently.
- 4.0.x keeps the whole theme part (F0). 3.x drops it on save, as for any theme today.
- The theme counts in the profile hash, so new texts make the theme previews stale and leave the Word
  previews current.

## 2. The profile page (revisions 1 to 3)

### 2.1 Today (4.1)

Rail: Général, Champs, Typographie, then WORD › Mise en page ("Pages") and THÈME › Apparence. Général: Identité,
Fichiers produits, part cards, one row per language (Ouvrir dans Word, Remplacer…, Marquer les champs,
Exporter le modèle, ✕), Début du corps, Supprimer. Champs, Typographie and Mise en page share the `Variante`
selector (`editor.lang`); Apparence has its own "Texte en" switch for the header and footer. A language's
settings are spread over several places, behind two different selectors.

### 2.2 Général: a start area, then one card per language (`page-empty`, `page-word`, `page-theme`, `page-both`)

- **A new profile** has no language. Général opens on one larger DropZone: "Commencez ici", "Déposez un
  modèle Word (.docx, .dotx) ou partez d'un thème.", **Choisir un modèle Word…** (primary), **Choisir un
  thème…**, then "Vous ajouterez d'autres langues ensuite." It replaces today's "Point de départ" radio cards
  and drop zone. The header keeps "Brouillon"; the rail shows only the shared pages until a part exists.
- **What the profile produces** goes into the header subtitle, the app's place for a profile's details:
  "Acme · Rapport · Word et thème · FR, EN". No chip and no sentence on the page. The subtitle is hidden
  below 1100 px, as today; the cards' WORD and THÈME lines still say it there.
- **Langues** keeps one short hint in its heading, as every block of the app does: "Chaque langue associe
  un modèle Word et les textes du thème." It says what the cards alone do not: the two lines belong together.
  Then one card per language, "Ajouter une langue" and "Nouveau document Markdown":
  - **one grid for every row of every card:** label column (64 px; 50 at 900 px), info column, two button
    columns of equal width (128 px; 118 at 900 px), then the "⋯" column (30 px). The WORD and THÈME buttons
    share widths and start, and the header's "⋯" lines up with the rows'. The grid holds at 900 px; long
    info wraps between its parts;
  - **header:** language pill, name, "Par défaut" or "Définir par défaut", "⋯" (Retirer la variante);
  - **WORD:** the file, **Ouvrir dans Word**, **Remplacer…**, "⋯" (Marquer les champs, Exporter le modèle,
    Début du corps). Without a template, "Pas de modèle Word" and **Ajouter un modèle Word…** across both
    button columns;
  - **THÈME:** "Textes : 3/5, 2 comme FR · Mots : par défaut" (X/5 = texts the language sets itself; "comme
    FR" = taken from the default language; "Mots : anglais (SMP-19)" in the warning colour without default
    words), **Textes…** and **Mots du thème…** (both open Apparence on that language), "⋯" (Réinitialiser
    les textes, Copier depuis FR…). The line exists as soon as the language does: the "theme variant" the
    user asked for, with texts but no file;
  - **without a theme**, no THÈME line, and one dashed "Pas de thème · Ajouter un thème…" after the cards.
- **Then Identité** (four fields in a row, two at 900 px), Fichiers produits and Supprimer.

### 2.3 The pages behind the rail

- **Général and Champs: no Word / Thème switch.** Their settings are one set for both outputs (SPEC §6.1,
  "What each setting does in the theme outputs"), checked one by one:
  - Général: name, organization, kind, default language, output name and clean names apply to both. The body
    start is Word-only, and moves into the WORD line's "⋯".
  - Champs: key, label, required, format and default apply to both. The Word-only parts of a field stay with
    it: the place (`target`) and its picker, the suggestions read from the template, "Scinder", and the
    checkbox options matched across templates (`option_aliases`; the theme shows the value as written). Their
    column reads "Emplacement (Word)", and it is hidden for a language without a template.
  - These pages keep the preview's Word / Thème switch.
- **Typographie: option (b), with per-language links** (`typography-linked`, `typography-linked-tooltip`,
  `typography-unlinked`, `typography-relink-confirm`).
  - A `Word | Thème` control sits just left of `Variante FR | EN`, in the same header row, at the
    SegmentedControl's height. No line under the header in either state.
  - **Linked (the default).** One set of rules serves both outputs, as in 4.1. The control reads as one
    selected block: Word, a small link button and Thème on one green pill. The button's tooltip (the app's
    `title` tooltips) says "Word et thème suivent les mêmes règles en français. Cliquer pour délier." The
    preview keeps its Word / Thème switch, as on the shared pages.
  - **Unlinked.** A click on the link gives that language's theme its own rules, copied from Word, so nothing
    changes yet. The control becomes two normal segments, one selected, with a broken-link button between
    them ("Le thème a ses propres règles en français. Cliquer pour relier à Word."). The selected segment
    picks the rules edited and the preview. Every rule keeps three lines (title, hint, origin); where the
    theme differs from Word, "Word : Fine insécable" sits in the control column on the origin line.
  - **Relink** asks first (narrow Modal listing the rules that change), then drops the theme's rules.
  - Formules and Mermaid are options, not typography, so they stay one setting for both. Their hint becomes
    "Écrire $…$ comme des formules (équations dans Word, formules dans le thème)".
- **WORD › Mise en page:** per language, behind `Variante`, as today. It always shows the Word preview.
- **THÈME › Apparence** (`theme-settings`, `theme-settings-en`) has two blocks, each with a plain block
  heading as in Général. It always shows the theme preview, with PDF / Page web.
  - **"Pour toutes les langues"**: the look, with no language selector (V4-D12).
  - **"Textes de la langue"**: `Variante` in its heading, then En-tête, Pied de page, Mention, Note de garde,
    Texte de fin, and "Mots du thème…". Textes… on a card opens the page scrolled to this block.
  - An inherited text shows as a placeholder ("Comme FR : {title}"); inherited **prose** (Note de garde,
    Texte de fin) gets a warning line: "Ce texte vient de FR : il sera en français dans les documents en anglais."
  - **Retirer le thème…** sits at the foot of the page (same rule as today).
- **One selector.** `editor.lang` stays shared by Champs, Typographie, Mise en page and Apparence's texts;
  FR → EN on one page shows EN on all of them. Mise en page lists only the languages with a template.
- **Mots du thème** (`theme-words`, `theme-words-pl`): a dialog for one language at a time, `Variante` in
  its header, one sentence, search and "Modifiés seulement". One row per word, in groups, with a plain label
  that says where it shows ("Titre du sommaire", "Alerte « Note »") and one input: the placeholder is the
  default word, a changed word gets a reset button, the key is only in the tooltip. A language without
  default words gets an SMP-19 note and English placeholders. Appliquer gives a draft until Save.
- **Ajouter une langue** keeps its three choices. Its note gives the state of the words in that language:
  default words exist, or "pas de mots par défaut… SMP-19".
- **No annotation on the pictures.** What each one shows is in its caption in `index.html`.

### 2.4 What moves, and why

| What | From | To | Why |
|---|---|---|---|
| Header and footer per language | Apparence, "Texte en" switch | Apparence › Textes de la langue, behind `Variante` | one selector for every per-language setting; reached from each card |
| Ce que produit ce profil (part cards) | Général, third block | header subtitle + language cards | the user asked for languages at once, with no separate Word and Thème blocks |
| Point de départ (new profile) | two radio cards + drop zone | one start area | one clear first step |
| Retirer le thème… | part card | foot of Apparence | the part cards are gone; it acts on the whole theme |
| Body start per language | Général, list of all languages | the card's WORD "⋯" | a Word setting of one language, next to its template; the replace check's "Changer le début du corps" opens it |
| Marquer les champs, Exporter le modèle | row buttons | the WORD line's "⋯" | room for the THÈME line; one click more, on the same card |
| Identité, Fichiers produits | first and second blocks | after the cards | Identité stays on the first screen at 1280 × 800 for two languages |
| Preview switch on Typographie | preview column | the `Word \| Thème` control by `Variante` | it now also picks which rules are edited |

Unchanged: tabs, rail names and groups, Mise en page, the look settings, the bake window.
Only Marquer les champs and Exporter le modèle take one click more.

## 3. Mock-ups

`mockups/index.html`: 14 screens in `png/<screen>-<1280x800|900x600>[-dark].png` (the Typographie tooltip
and dialog at 1280 only), 52 pictures, each with its caption. `build.py` writes `screens/*.html`; `render.sh`
renders them with headless Chrome (own temporary profile, no network). They follow the app's components:
SegmentedControl, Select, Switch, Menu triggers, Button, DropZone, Modal (420 / 560 px), TypographyTab rules,
AppearanceTab rows, and the preview column with its pills and pager.

| Screen | Shows |
|---|---|
| `page-empty` | a new profile: the start area |
| `page-word`, `page-theme`, `page-both` | Général: one card per language on one grid, Identité |
| `theme-settings`, `theme-settings-en` | Apparence on FR, then EN, scrolled to the seam between the two blocks |
| `typography-linked`, `-linked-tooltip` | FR linked (one pill), then the link's tooltip |
| `typography-unlinked`, `-relink-confirm` | FR unlinked with Thème selected, then the relink question |
| `theme-words`, `theme-words-pl` | the words of FR (three changed); PL without default words (SMP-19) |
| `add-language-word`, `add-language-theme` | DE with its own template; PT theme-only with the SMP-19 note |

## 4. Decisions for the user

1. **Theme texts:** in Apparence › Textes de la langue, behind the shared `Variante` selector, reached from
   each language card (Textes…, Mots du thème…). **Recommended: yes.**
2. **Pages:** option (a) everywhere (shared Général and Champs, WORD and THÈME pages) and option (b) on
   **Typographie only**, with Word and theme rules linked per language by default; the link button unlinks and relinks.
   The alternative keeps one typography for both outputs. **Recommended: (b) on Typographie, linked by default.**
3. **Inheritance:** a language without its own text takes the default language's, as the header and footer
   do today. The app shows it as "comme FR" and flags inherited prose. The alternative: Note de garde and
   Texte de fin are never inherited. **Recommended: inherit, and flag it.**
4. **Built-in languages:** de, es, it, nl, **plus pt**, since the app already offers PT and the language
   guesser knows it. **Recommended: add pt.**
5. **Slots and words, to confirm:** the three slots of §1.1 in all seven themes, and the words stored per
   profile and per language, only the changed ones. **Recommended: yes**, as the user liked them.
6. **Général:** a start area for a new profile; then the outputs in the header subtitle, one card per
   language on one strict grid, Identité and Fichiers produits. **Recommended: cards** rather than two-line
   rows: a card keeps WORD and THÈME on the same columns from one language to the next.

## 5. Work split (one page each)

| WP | Content | Model | Agent-days |
|---|---|---|---|
| WP-84 contract | `Theme` and `VariantTheme` gain `notice`, `cover_note`, `closing`; `VariantTheme.words` (an open map, SMP-04); `VariantTheme.typography` (optional, the record of `typography`, absent while linked); `for_variant` merges the slots; the empty-string rule; SMP-19, SMP-20 in `docs/pitfalls/SMP.md` and the EN/FR catalog; SPEC §6.1, cli.md, §13 MCP shapes, §14 text; tests: round trip, old profiles byte for byte, an override with only `words` or `typography` stays one; theme outputs use `theme.typography` when present. Changes `VariantTheme` (WP-00 contract): needs the coordinator's approval | Opus | 1.5 |
| WP-85 words | `words.rs` table (en fr de es it nl + pt if D4, `// review` marks), pt month names if D4, the 3-step resolution with SMP-19, `theme words` CLI, `get_profile.theme_words`, guide section; tests: every language complete, fallback warns once with the shown words | Sonnet | 1.5 |
| WP-86 slots in outputs | Typst and HTML rendering of the 3 slots in the 7 themes at the places in §1.1, tokens + inline Markdown, SMP-20, SMP-11, `cover: true` moves; theme preview sample fills the slots; golden PNGs; theme API 1 words check (A4) | Opus | 3 |
| WP-87 export and ops | `profile theme export` `texts/`, `--look` reading it back, `profile save` and MCP `save_profile` keys and checks, bundle round trip; manual check with the 4.1.0 release CLI that a 4.2 profile loads, saves and exports unchanged | Sonnet | 1.5 |
| WP-88 app structure | Typographie `Word \| Thème` control, linked pill, link button with tooltip, relink confirmation; Général: start area, outputs in the header subtitle, language cards on one grid (WORD and THÈME lines, "⋯" menus, dashed "Ajouter un thème…"), Retirer le thème… to Apparence, body start into the WORD "⋯" and the replace-check link; Apparence in two blocks, its own switch replaced by the shared `Variante`; preview rule per page; "Emplacement (Word)" in Champs; Formules hint; FR/EN strings; app tests | Opus | 3.5 |
| WP-89 app texts and words | Textes de la langue editor (5 texts, tokens, inherited placeholders and flags, `""` on clear), card state "Textes X/5 · Mots", Mots du thème dialog (labels per word, placeholders, SMP-19 note), Ajouter une langue notes and switch, preview refresh | Sonnet | 2.5 |

Total **13.5 agent-days**, plus reviews. Order: WP-84 first; then WP-85, WP-86, WP-87 and WP-88 in parallel
(WP-88 needs only the contract); WP-89 after WP-85 and WP-88. A native-speaker review of the words table comes
before the release gate: a task for the user, not an agent.

## Later (not 4.2)

- **Edit a copied template's texts from the app.** Add a language by copying another language's Word
  template (today's "Copier le modèle de la variante FR"), change some of its fixed texts from the app (labels,
  headers, a cover line), then reopen it in Word.
  It needs a template text editor that rewrites runs safely and keeps fields, marks and styles. It is close
  to "bake into the template" (WP-52) and the field marks (4.1 decision D2), and deserves its own proposal after 4.2.

## Cleanup

- **Removed:** the Chrome temp profiles (`mktemp -d -t formwork-wp83…`, deleted on exit); the dropped screens
  (`languages-*`, `typography-shared`, `alt-switch`); the crops made to check alignment. No worktree, build, VM, Docker or download.
- **Kept:** `wp83/` in the scratchpad (5.8 MB: this proposal, `mockups/` with `build.py`, `index.py`, `render.sh`,
  `css/`, `assets/`, `screens/`, `index.html`, 52 PNGs) and its copy in `~/Downloads/formwork-4.2-maquettes/`.
- **Not touched:** the repo, `samples/`, the user's Formwork folder and profiles, the installed app, caches.
