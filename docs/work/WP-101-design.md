# WP-101 design: Settings "CLI et IA" and "Champs" layout

The layout the user approved on 2026-12-07, from the WP-99 mock-ups. Mock-ups (static HTML
that links the app's own CSS, PNGs at 2x, today next to proposed): `<scratchpad>/wp99/mockups/index.html`, and
`wide.html` there for 1920 px. The scratchpad may be cleared: this file is the reference,
the pictures are a help.

## 1. Diagnosis

### CLI et IA (today)

- **Alignment.** "Commandes de base" is an auto-fill grid of 300 px cells: three columns at
  1280. Each cell is a hint over a code box, and the hints run from one to three lines, so the
  code boxes of one row start at different heights and the rows look ragged.
- **Wrapping.** The code box uses `pre-wrap` + `overflow-wrap: break-word` in a ~350 px cell.
  `formwork convert rapport.docx --to md` breaks after the hyphens (`--` / `to md`), and
  `--profile <id>` splits the same way. A command split inside an option misreads.
- **Copy button.** It is a flex item beside the `pre`, so in a narrow cell it takes 70 px of
  the ~330 px available and pushes the command to two lines.
- **Density.** The two top cards share a grid row and stretch to the same height: "Formwork
  hors de l'app" holds four paragraphs, "Sur cet ordinateur" one line and a path, so the
  right card is mostly empty. In the warning state the banner fills it a little, but the two
  cards still differ.
- **Agents.** The same three-column grid: Claude Code (one line), Claude Desktop (eight
  lines of JSON) and Codex (three lines of TOML) sit side by side at different heights, and the
  JSON wraps inside its 300 px cell.
- **Reading order** is right (what, where, commands, agents), but the eye has to zig-zag
  through the grids.

### Champs (today)

- **Density.** Row 1 pairs "Qu'est-ce qu'un champ" (2 paragraphs) with "Ce que Formwork fait
  de lui-même" (6 paragraphs): the left card is stretched to three times its content, with a
  large blank block. Row 3 pairs "LibreOffice" (6 items) with "Bon à savoir" (2 topics):
  same problem, smaller.
- **Alignment.** The Word steps are a two-column grid read row by row (1 2 / 3 4). Steps 2
  and 3 are long, so step 3 starts well below step 1's end and step 4 floats beside step 3's
  copy box; the rows look ragged.
- **Copy boxes** have three widths: a half-card box in step 3, a full half-card box in
  LibreOffice, a full half-card box in "Bon à savoir"; Copy buttons land at three x positions.
- **Hierarchy.** "Bon à savoir" uses sub-headings, the other cards do not; the intro of the
  Word card is muted 12 px, while the same kind of text elsewhere is 13 px ink.
- Below 1100 px everything is already one column and reads well: the problems are at 1100 px
  and up.

## 2. Proposal

Both sections: **one card per row at every width** (no card stretched beside a taller
one), and inside each card **one two-column grid** that stacks below 1100 px. Every
component is an existing one; only CopyBlock gains a variant.

### CopyBlock (shared)

- The Copy button keeps its place (top right inside the box) and gets a fixed width (64 px,
  fits "Copier", "Copié", "Copy", "Copied"), so every button has the same size.
- **Commands** (basic commands, the Claude Code command) stay on one line. When the box is
  too narrow they wrap only **between arguments**, never inside one: an option keeps its
  value (`--profile <id>`, `--to md`, `-- /path`), and the next line is indented by two
  characters (hanging indent). Seen at 1280 in the warning state, where the Claude Code
  command holds the long app path.
- **Paths and settings blocks** (the CLI path, JSON, TOML) never wrap: `white-space: pre`
  and the box scrolls horizontally when needed. This only happens at 900 px with the
  interface at 120 % and the long app path (`cli-proposed-missing-900-120-full.png`).
- Copying is unchanged: the button copies the original text.

### CLI et IA

One grid for the whole section: **2/5 text | 3/5 code** (`minmax(0, 2fr) minmax(0, 3fr)`,
24 px gap), with rule-separated rows like `SettingRow`, the text's first line on the
code's first baseline. All cards have one width, so every code box starts at the same x and
every Copy button sits at the same x, from the top card to the last.

1. **Formwork hors de l'app**: the same four paragraphs on that grid: what Formwork does
   outside the app on the left; the two definitions (terminal, MCP) and the "stays on this
   computer" note on the right, which starts where the code boxes start.
2. **Sur cet ordinateur**: one row: the path hint on the left, the path to copy on the
   right; the version badge (or "Ne répond pas") in the card header as today. The warning
   banner (CLI missing, or link missing) moves under the row, full width.
3. **Commandes de base** · "Dans un terminal": one row per command, the description on the
   left (13 px ink), the command on the right on one line. Same six commands, same order.
4. **Connecter un agent IA** · note: the primary "Copier les instructions pour mon agent IA"
   with its hint stays first (the easiest path), then one row per agent: the name (13.5 px
   semibold) and its hint on the left, the setup on the right. The JSON and TOML get the
   3/5 column instead of a 300 px cell, so they no longer wrap. "Toutes les commandes…"
   stays at the foot under a rule.

Below 1100 px (900 px, and 1280 px at 120 %) each row stacks: text, then the code box at
full width. Cost: the section is about 290 px taller at 1280 (1 489 vs 1 201 px), because six
commands take six rows instead of two. In return every row reads on its own and nothing
wraps.

### Champs

Same rule, help-article style: one card per row, the content of each card in **two equal
columns** (36 px gap) from 1100 px up, one column below. Text stays 13 px ink at about 80
characters a line. The anchors stay on the same cards (`#auto`, `#mark-word`,
`#mark-libreoffice`).

1. **Qu'est-ce qu'un champ**: the two paragraphs side by side.
2. **Ce que Formwork fait de lui-même** (`#auto`): the six paragraphs in two balanced text
   columns (CSS `columns: 2`, no paragraph split); the "older profile" note stays last and
   muted.
3. **Marquer un champ dans Word** (`#mark-word`): the intro in 13 px ink (it is the lead,
   not a hint), then the steps **down then across** (1 2 | 3 4) with CSS columns, so no row
   has to line up with its neighbour; the tag to copy under step 3. The "Formwork lit la
   balise…" note at the foot, under a rule.
4. **Marquer un champ dans LibreOffice** (`#mark-libreoffice`): left, the text method
   (intro, `{{formwork:version}}` to copy, the example, saving as .docx); right, the content
   control and the note on controls. Two methods, two columns, nearly equal height.
5. **Bon à savoir**: "Où commence le corps" (with `{{body}}`) and "Comment s'écrivent les
   clés" side by side; stacked, a rule between them as today.

Every example to copy is one width, `min(100%, 320px)`, so its Copy button falls at the same
offset in every column. The section is 60 px taller at 1280 (1 381 vs 1 321 px) and has no
blank block.

### Widths and interface sizes

- **1100–1799 px** (1280 at 90–110 %, 1440): two-column grids as in the 1280 mock-ups.
- **< 1100 px** (900 at any size, 1280 at 120 %): one column; checked at 900 and at 900 /
  120 % (750 CSS px).
- **≥ 1800 px**: other sections put `.full` cards side by side there. These two sections
  keep one card per row (decision 3).

### What moves, what stays

Nothing is removed. Moves: the CLI intro is split into what/definitions; the warning banner
goes full width under the path; the commands and agents leave their auto-fill grids for rows;
the LibreOffice "save as .docx" paragraph joins the text method's column; the Word intro
becomes 13 px ink. Same strings, same anchors, same actions, no new i18n key.

## 3. Decisions (approved by the user)

1. **Long commands** wrap only between arguments, the next line indented by two characters.
   Paths, JSON and TOML never wrap: their box scrolls horizontally.
2. **Commandes de base**: one row per command.
3. **Windows of 1800 px and more**: one card per row in both sections, full width, as the
   other sections (the grid's `--settings-max`), not paired like the other sections. The
   user compared both at 1920 px: pairing works for "CLI et IA" but leaves large blanks in
   "Champs".
