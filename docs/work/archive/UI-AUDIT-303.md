# Formwork 3.0.2: small-window layout audit (input for 3.0.3)

Date: 2026-11-23. App: `/Applications/Formwork.app` 3.0.2, run as a separate instance with a throw-away `FORMWORK_HOME` and a failing `SOFFICE` wrapper. PDF engine: LibreOffice. Data: 11 synthetic profiles (Acme, Globex, Hooli, Initech, Umbrella, no-org). The stress profile has a 91-character name, a 72-character organization, a 60-character kind, 3 languages, 12 fields with long labels and a long file-name pattern. Inputs: a pinned folder 5 levels deep with long folder and file names, plus a Markdown file that raises 6 warnings.

Screenshots: kept outside the repo (session scratchpad, `ui-audit-303-shots/`). Names are `<screen>-<width>-<zoom>.png`, e.g. `home-tree-900-120.png` = 900 × 600 window at 120 %.

Sizes checked: 900 × 600 at 100 % and at 120 %, 1024 × 680 at 100 %, and 1200 × 680 at 100 % as the reference. At 120 % a 900 px window is 750 CSS px wide. At 100 %, 1200 px is 1200 CSS px, which puts the app in tier T1 (≥ 1100); every other size checked is in tier T0.

## Summary

| ID | Screen | Worst size | Severity |
|---|---|---|---|
| D01 | Profile editor side rail: "Typographie" overflows | 900/100, 900/120, 1024/100 | ugly |
| D02 | Editor › Général: the "Donnera …" example crushes the file-name pattern field | **1200 × 680 default**, 100 % | **blocks use** |
| D03 | Home › pinned folder tree: name column crushed by fixed columns | 900/120 (900/100 at depth) | **blocks use** |
| D04 | "Organization — name" titles hide the profile name (work screen, recents, preview, pin dialog) | every size | ugly |
| D05 | Work › Sortie: output names cut at the end, `.docx` and `.pdf` look identical | every size | ugly |
| D06 | Work › field form: long labels wrap 3–5 lines, inputs misaligned | 900/100, 900/120 | ugly |
| D07 | Work: the output card with "Convertir" scrolls away (not sticky) | 900 × 600 | ugly |
| D08 | Search fields fixed at 160 px, placeholder cut | 900/100, 900/120 | cosmetic |
| D09 | Picker: header eats the height, less than one row of cards visible | 900/120 | ugly |
| D10 | Custom select popup clipped by the scroll container | 900/120 | ugly |
| D11 | Dialog titles unbounded (3–6 lines) | 900/120 | ugly |
| D12 | Profile list card: organization · kind unbounded (6 lines) | every size | cosmetic |
| D13 | Settings › default-profile row: language pills stack vertically | 900/120 | cosmetic |
| D14 | Recent-count select blank for a value outside the list; its popup overflows the window | any | cosmetic |
| D15 | Nested scroll areas in dialogs and cards | 900/120 | cosmetic |
| D16 | Typography tab: controls not aligned | 900/120 | cosmetic |
| D17 | Editor preview column keeps 168 px in T0 | 900/120 | cosmetic |
| D18 | Preview window: centered pages + horizontal scroll (code risk, not seen) | — | cosmetic |

Recommended for 3.0.3: D02, D03, D01, D04, D05, D06, D07, D09, D10, D11. The rest are cheap once those are open.

## Defects

### D01 — Editor side rail: "Typographie" overflows the rail
- **Where:** profile editor, left rail. Seen at 900 × 600 100 % and 120 %, and 1024 × 680 100 %. At 1200 × 680 it just fits.
- **What:** the icons are fine, but the label "Typographie" is wider than the rail, so it crosses the selected pill and the card edge. English "Typography" is the same width.
- **Severity:** ugly.
- **Cause:**
  - `app/src/lib/screens/profiles/Editor.svelte:279`: the rail column is `var(--nav-rail)`.
  - `app/src/lib/styles/layout.css:15` and `:41`: `--nav-rail` is 78 px in T1 and 64 px in T0.
  - `Editor.svelte:284-302`: the rail has 6 px padding and `.section` has 2–4 px padding, with no `min-width: 0` or overflow handling.
  - `Editor.svelte:355-365`: T0 only lowers the font to 10 px. The label needs about 55 px at 10 px and has about 48 px.
- **Fix:** give the rail room for its longest label: `--nav-rail: 84px` in T1 and 76px in T0. Alternatively use `.label { max-width: 100%; overflow-wrap: anywhere; hyphens: auto }` with `lang` set. A shorter label ("Typo") also works.
- **Shots:** `editor-typo-900-120.png`, `editor-general-900-100.png`, `editor-general-1024-100.png`.

### D02 — Editor › Général: the file-name example crushes the pattern field (user report 2)
- **Where:** the "Fichiers produits" block. This is the **default window size**: 1200 × 680 at 100 % (T1, ≥ 1100 CSS px).
- **What:** the "Donnera <name>.docx" example takes its full max-content width.
  - The pattern input shrinks to a box about 100 px wide.
  - The absolutely positioned "+ Champ" button is pushed past the left edge of the card and overlaps the example text.
  - The pattern can no longer be read or edited.
- **When it does not happen:** below 1100 CSS px (900 or 1024 at 100 %, any width at 120 %) the block stacks and works.
- **Severity:** blocks use.
- **Cause:**
  - `app/src/lib/screens/profiles/GeneralTab.svelte:418-423`: `.output { grid-template-columns: minmax(0, 1fr) auto }`. The `auto` track grows to the example's max-content, and the `minmax(0, …)` track gives way down to 0.
  - `GeneralTab.svelte:425-438`: the menu button is `position: absolute; right: 4px` inside the crushed `.pattern`.
  - `GeneralTab.svelte:543-546`: the stacking is only turned on in T0.
- **Fix:**
  - Simplest: always stack, with the example under the input as in T0 (drop the two-column rule).
  - Or keep two columns with `grid-template-columns: minmax(16rem, 1fr) minmax(0, 40%)` and `.example code { overflow-wrap: anywhere }`.
- **Shots:** `editor-general-1200-100.png` (broken); `editor-general-900-100.png` and `editor-general-1024-100.png` (stacked, fine).

### D03 — Home › pinned folder tree: names unreadable
- **Where:** Convertir › a pinned folder, tree view.
- **What:**
  - At 900 × 600 120 %, top-level names show as "Archive…" and "Comp…". One level down they show as "Ra…", "br…", "br…", so `brouillon-1.md` and `brouillon-2.md` cannot be told apart, and "Quat…" is all that is left of a folder.
  - At 900 × 600 100 %, names at depth 5 keep about 10 characters ("Note de synthè…"), while the "Dernière conversion" column on the right is mostly empty.
  - The pinned-folder title wraps to 3 lines above the tree.
- **Severity:** blocks use at 120 % (files cannot be identified); ugly at 100 %.
- **Cause:**
  - `app/src/lib/styles/layout.css:24`: `--files-cols: minmax(0, 1fr) 84px 214px 96px` is fixed and has no T0 override. It is used at `app/src/lib/screens/home/FolderView.svelte:327`.
  - About 394 px of fixed columns leave about 130 CSS px for the name at 120 %.
  - `--folder-col: 260px` (`layout.css:15`) also stays in T0, and each tree level indents further.
- **Fix:**
  - T0 override, e.g. `--files-cols: minmax(0, 1fr) 0 minmax(110px, 28%) 64px`, or move the status under the name as a second line.
  - Reduce the indent per level in T0.
  - Collapse the folder column automatically under about 800 CSS px; the toggle already exists.
  - Optionally clamp the folder title to 2 lines.
- **Shots:** `home-tree-900-120.png`, `home-900-120.png`, `home-tree-900-100.png`; reference `home-tree-1024-100.png`, `home-1200-100.png`.

### D04 — "Organization — name" titles hide the profile name
- **Where:**
  - Work screen › 02 Profil card: the title "Globex Inter…" and the subtitle "Globex Internatio…" both start with the organization.
  - Home › recent rows: the meta line "Globex Internationale des Industries Mécaniques et Électroniques Réuni…" cuts off the language and the time, even at 1200 × 680.
  - Pinned-folder header (PROFIL line) and Pin dialog profile select ("Globex Internationale des In…").
  - Preview window title: 6 lines at 900/120.
- **What:** with a long organization, the profile's own name never shows. The organization is also repeated in the second line.
- **Severity:** ugly (no information loss in data, but the user cannot see which profile is used).
- **Cause:**
  - `app/src/lib/profiles.ts:32-34`: `profileTitle()` returns `` `${organization} — ${name}` ``.
  - Callers:
    - `components/ProfileSection.svelte:35,48-49`, where the title is followed by `profileDetails()`, which starts with the organization again;
    - `screens/home/home.ts:217-219` (`profileName`, used by RecentList and the folder header);
    - `screens/profiles/PreviewWindow.svelte:32,41`;
    - `screens/home/PinDialog.svelte`.
- **Fix:** show `profile.name` as the visible title, with organization · kind on the second line (as ProfileCard already does). Keep `profileTitle()` for aria-labels and tooltips.
- **Shots:** `work-900-100.png`, `work-result-900-120.png`, `work-1200-100.png`, `home-recents-1200-100.png`, `home-recents-900-120.png`, `preview-900-120.png`, `pindialog-900-120.png`.

### D05 — Work › Sortie: output names lose their extension
- **Where:** "Fichiers à écrire", at every size (900, 1024, 1200).
- **What:** both lines read "Note de synthèse préparatoire au co…". The ellipsis eats `.docx` / `.pdf`, so the two outputs look identical. The output folder name is also cut ("Versions de tr…").
- **Severity:** ugly.
- **Cause:** `app/src/lib/components/OutputSection.svelte:68-70` and `:150-158`: one `<li>` with `text-overflow: ellipsis; white-space: nowrap`.
- **Fix:** split the name into stem and extension: the stem as a flex child with `min-width: 0` and ellipsis, and the extension with `flex: none`. Alternatively let it wrap on 2 lines with `overflow-wrap: anywhere`. The full path already sits in `title`.
- **Shots:** `work-900-100.png`, `work-result-900-120.png`, `work-1200-100.png`.

### D06 — Work › field form: labels wrap 3–5 lines, inputs misaligned
- **Where:** 03 Champs du document, at 900/100 and 900/120.
- **What:**
  - The two-column grid keeps about 240 px per column at 100 % and about 200 px at 120 %.
  - Labels such as "NOM, PRÉNOM ET FONCTION DU RÉDACTEUR PRINCIPAL RESPONSABLE · OBLIGATOIRE" take 5 lines.
  - Inputs in the same row start at different heights.
  - The status select shows "Par défaut : Broui…".
- **Severity:** ugly.
- **Cause:** `app/src/lib/components/FieldsSection.svelte:138`: `repeat(var(--form-cols, 2), minmax(0, 1fr))`. `--form-cols` stays 2 in T0 (`styles/layout.css:20`). Each field is a label-over-input stack, so the inputs follow the label height.
- **Fix:**
  - Switch to 1 column when the fields card is narrow, with a container query on the card (about < 560 px).
  - Align the inputs to the bottom of each grid row: `align-items: end`, or a two-row subgrid per field.
- **Shots:** `work-900-100-b.png`, `result-900-120.png`, `result-warnings-900-120-b.png`.

### D07 — Work: the output card scrolls out of view
- **Where:** work screen at 900 × 600 (also at 1200 × 680 with 12 fields).
- **What:** the right column (04 Sortie + Convertir, then the result card) scrolls away with the page. While the user fills a long form, the right half is empty and "Convertir" is off screen.
- **Severity:** ugly.
- **Cause:** `app/src/lib/screens/ConvertScreen.svelte:554-558` (`.convert` grid, `align-items: start`) and `:573-578` (`.side`, no `position: sticky`).
- **Fix:** `.side { position: sticky; top: calc(var(--page-py) * var(--short)); max-height: calc(100% - …); overflow: auto }`. In T0, where the result card is long, keep at least the output card sticky.
- **Shot:** `work-900-100-c.png`.

### D08 — Search fields fixed at 160 px in T0
- **Where:** picker overlay, default-profile picker, Profiles list (900/100 and 900/120).
- **What:** the placeholder shows "Rechercher un p", and typed text has little room.
- **Severity:** cosmetic.
- **Cause:** `app/src/lib/screens/picker/ProfilePicker.svelte:438-440` and `app/src/lib/screens/profiles/ProfileList.svelte:308-310`: `.search { width: 160px }` in T0.
- **Fix:** `flex: 1 1 160px; min-width: 140px; max-width: 240px`, or the shorter placeholder "Rechercher".
- **Shots:** `picker-900-100.png`, `picker-900-120.png`, `picker-default-900-120.png`, `profiles-900-120.png`.

### D09 — Picker: header eats the height at 900 × 600 120 %
- **Where:** picker overlay after choosing a file.
- **What:** the following take about 320 of 540 px:
  - the file name on 2 lines plus its path;
  - "Choisir un profil";
  - the search and group controls;
  - the hint line.

  Less than one row of cards is visible: the first card's language pills are cut off.
- **Severity:** ugly.
- **Cause:** `app/src/lib/screens/picker/ProfilePicker.svelte`: the head and top blocks are not reduced for short windows. The only change is the T0 padding (`:425-444`).
- **Fix:**
  - Under `@media (max-height: 720px)`: show the file name on one line with an ellipsis, hide the hint line, and put the search, group switch and language on one row.
  - Reduce the 2-line title in the picker header.
- **Shots:** `picker-900-120.png`, `picker-900-100.png`.

### D10 — Custom select popup clipped by its scroll container
- **Where:** profile editor › Champs › date field › FORMAT select (900/120). The same component is used everywhere.
- **What:** the list opens upward, and its first option is cut by the top of the editor content card. The option labels also wrap to 2 lines ("23 novembre / 2026", "J MMMM / AAAA").
- **Severity:** ugly.
- **Cause:** `app/src/lib/ui/Select.svelte:57-58` decides the direction from `window.innerHeight`, not from the scrolling ancestor. `:206-215`: the list is `position: absolute` inside the editor's `overflow: auto` content (`Editor.svelte` `.content`).
- **Fix:** render the listbox in the top layer (the `popover` attribute), or `position: fixed` from `getBoundingClientRect()`. Or measure the room against the nearest scrolling ancestor. Add `white-space: nowrap` on options, which have `max-width: min(420px, 90vw)`.
- **Shot:** `select-clipped-900-120.png`.

### D11 — Dialog titles are unbounded
- **Where:** all `Modal` dialogs whose title holds a name, at 900/120:
  - preview window: 6-line title;
  - existing-file question: 4 lines (file name + "existe déjà");
  - delete profile: 3 lines;
  - pin dialog: 2 lines.
- **What:** the header grows and the body shrinks. All of them still fit with a body scroll, but they are close to the window edges (16 px margins).
- **Severity:** ugly.
- **Cause:** `app/src/lib/ui/Modal.svelte:147-150`: `h2` has no line limit. The callers put the full name or file name in the title.
- **Fix:** clamp `h2` to 2 lines (`display: -webkit-box; -webkit-line-clamp: 2; overflow: hidden`) with `title`, and move long names to the subtitle or the body. For the preview, see D04.
- **Shots:** `preview-900-120.png`, `existing-900-120.png`, `delete-dialog-900-120.png`, `pindialog-900-120.png`.

### D12 — Profile list card: organization · kind unbounded
- **Where:** Profiles list, at every size.
- **What:** the name is cut to one line ("Rapport trimestriel co…"), while "organization · kind" wraps to 6 lines and makes the card much taller than its neighbours.
- **Severity:** cosmetic.
- **Cause:** `app/src/lib/screens/profiles/ProfileCard.svelte:36` and `:103` (`.details`, no clamp).
- **Fix:** clamp `.details` to 2 lines with `title`.
- **Shot:** `profiles-900-120-b.png`.

### D13 — Settings › Conversion › default-profile row: pills stack
- **Where:** default profile set to the long-named profile, 900/120.
- **What:** the FR / EN / DE pills form a vertical column between the texts and "Revenir au profil intégré", which makes the row taller.
- **Severity:** cosmetic.
- **Cause:** `app/src/lib/screens/settings/DefaultProfile.svelte:48`: `LangPills` sits in a squeezed row cell and wraps one pill per line.
- **Fix:** put the pills under the name line, as in the profile card, or give them `flex: none; flex-wrap: nowrap` and the text cell `min-width: 0`.
- **Shot:** `settings-defaultprofile-900-120.png`.

### D14 — Recent-count select blank for an unknown value
- **Where:** Home › Fichiers récents, and Settings › Accueil, when `settings.json` holds `recent_count: 8` (a hand-edited or imported file). The options are 3, 5, 10 and 20.
- **What:**
  - The select shows nothing.
  - Its popup is then only as wide as the empty trigger (about 50 px), so the options wrap ("3 / derniers").
  - The popup runs past the right edge of the window and adds a horizontal scrollbar to the page.
- **Severity:** cosmetic (needs an off-list value).
- **Cause:**
  - `app/src/lib/screens/home/RecentList.svelte:77-84` and `app/src/lib/screens/settings/HomeSection.svelte:85` pass a value that matches no option.
  - `app/src/lib/ui/Select.svelte:212-213`: the popup has `min-width: 100%`, and nothing flips it when it overflows on the right.
- **Fix:**
  - Snap `recent_count` to the nearest option on load, as `ui_scale` is snapped (`app/src-tauri/src/settings.rs`).
  - In Select, give the popup a sensible min-width and align it right when it would overflow.
- **Shots:** `settings-recentcount-blank-900-120.png`, `home-900-100.png`.

### D15 — Nested scroll areas
- **Where:** at 900/120:
  - PDF failure dialog with "Détail technique" unfolded: a scroll inside the scrolling body;
  - Add-field dialog: the place list shows 3 rows;
  - field editor: the place picker;
  - result card: the warnings list.
- **What:** two scrollbars in one view, and small viewports. The content stays reachable.
- **Severity:** cosmetic.
- **Fix:** under `@media (max-height: 720px)`, drop the inner `max-height` and let only the dialog or page scroll.
- **Shots:** `pdffail-detail-900-120.png`, `addfield-900-120.png`, `field-editor-900-120-b.png`, `result-warnings-900-120.png`.

### D16 — Typography tab: controls not aligned
- **Where:** editor › Typographie, 900/120.
- **What:**
  - Selects start at different x positions and do not reach the right edge.
  - Switches sit mid-row, and their "Défaut de la langue" moves to the top right.
  - The sticky sample takes 2 lines of a short viewport and hides the row under it.
- **Severity:** cosmetic.
- **Cause:** `app/src/lib/screens/profiles/TypographyTab.svelte` row layout.
- **Fix:** a fixed control column aligned right (`grid-template-columns: minmax(0, 1fr) auto`). Keep the "Défaut de la langue" note under the description in every row type.
- **Shots:** `editor-typo-900-120-top.png`, `editor-typo-900-120.png`.

### D17 — Editor preview column keeps 168 px in T0
- **Where:** profile editor at 900/120.
- **What:** the preview column takes about a quarter of the width, so the editing column is about 560 px wide (this also feeds D01 and D02). Its "Ouvrir dans Word" button is cut at the bottom until the column scrolls.
- **Severity:** cosmetic.
- **Cause:** `app/src/lib/screens/profiles/Editor.svelte:279` and `styles/layout.css:42` (`--preview-col: 168px`).
- **Fix:** below about 800 CSS px, collapse the preview column behind a button, or move it under the content.
- **Shots:** `editor-general-900-120.png`, `editor-fields-900-120-top.png`.

### D18 — Preview window: centered pages with horizontal scroll (code risk, not seen)
- **What:** `.pages` has `justify-content: center` with `overflow-x: auto`. When the pages overflow (4 pages, or a narrow window), the left part cannot be scrolled to. Not observed with 3 pages.
- **Cause:** `app/src/lib/screens/profiles/PreviewWindow.svelte:76-85`.
- **Fix:** `justify-content: safe center`, or `margin: auto` on the first and last page.

## Other findings (not layout)

- **N1: false "unsaved changes".**
  - What: opening the editor of the profile whose `status` field has `options` (target `cc:status`) and leaving without any edit asks to save "le champ Statut de validation … (valeurs possibles)" for FR, EN and DE.
  - How it was made: the profile was saved with the CLI `profile save`, and the variants were added with `profile variant add`.
  - Shots: `unsaved-false-1200-100.png` (no edit at all), `unsaved-900-120.png`.
- **N2: delete dialog wording.** The body names the profile by "organization · kind" ("Le profil Globex Internationale … · Note de synthèse … et ses 3 modèles Word…") instead of its name. Shot: `delete-dialog-900-120.png`.
- **N3: file detail wording.** A never-converted file offers "Reconvertir". Shot: `filedetail-900-100.png`.

## Checked, no defect

- **Top bar:**
  - The organization menu with long organization names truncates with an ellipsis.
  - The selected long organization in the top bar truncates ("Globex Interna…").
  - The tabs never wrap.
  - Shots: `orgmenu-900-120.png`, `topbar-globex-900-120.png`, `home-900-100.png`.
- **Home:**
  - The drop zone and the empty recents (D14 aside).
  - The file detail panel at 900/100 (`filedetail-900-100.png`).
  - Home at 1024 and 1200.
- **Work screen:** the PDF failure dialog fits at 900/100 and 900/120 with "Détail technique" unfolded (D15 aside).
- **Editor › Champs:**
  - The field list (labels truncate with an ellipsis), and the field editor.
  - The date-format dialog (`dateformat-900-120.png`) and the add-field dialog fit.
- **Editor › Général:** the language rows wrap correctly at 120 %. The delete dialog fits (D11 aside).
- **Settings:**
  - Apparence, Accueil (D14 aside), Conversion (D13 aside) and Avancé, at 900/120.
  - The rail labels fit, in French and in English ("Appearance").
  - The pin dialog scrolls correctly (D04 aside).
- **Existing-file question:** fits (D11 aside).
- **Toast with action:** wraps inside its 460 px box (`toast-900-120.png`).
- **Keyboard:** arrow keys expand and move in the folder tree. Tab reaches the buttons, with a visible focus ring. Space opens the menus and dialogs.

## Not covered

- **Language, Replace-template and Import dialogs.** Each opens behind a native file panel. That panel could not be driven in the background without showing the user's own folders, so I closed it at once and kept no screenshot. Code check: all three use `Modal`, which has `max-height: calc(100% - 32px)` and a scrolling body, so they cannot exceed the window. Only their titles and lists inherit D11 and D15.
- **Settings › "Supprimer tous les profils…", "Réinitialiser…", "Effacer l'historique…".** Not opened: background clicks on "…" buttons are refused, and keyboard focus on these link buttons could not be confirmed. Code check: they use `Modal`, like the dialogs above.
- **English spot-check.** Only Settings was checked, at 900/100. Then the window was minimized (not by me), so screenshots stopped. The English labels in the squeezed places are the same length as or shorter than the French ones ("Typography" / "Typographie", "Change" / "Changer", "Modify…" / "Modifier…"), so French is the worst case.

## Cleanup

- **Removed:**
  - my instance (PIDs 20175, then 95158 after a restart);
  - the throw-away home `formwork-home.*`;
  - the inputs `formwork-inputs.*`;
  - the wrapper `formwork-wrap.*`;
  - my helper scripts.
- **Kept:** this report and `ui-audit-303-shots/` (61 PNG, 7.2 MB).
- **Not touched:**
  - `/var/folders/…/T/formwork-app` and the `formwork-pdf-*.lock` files, which date from before today;
  - orca's own screenshot cache in `/var/folders/…/T/orca-computer-use/`. It holds one frame of the native file panel showing the user's folder names.
