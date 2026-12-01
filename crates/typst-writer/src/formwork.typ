// Formwork's built-in look for the theme PDF: the `fw-*` functions the writer calls
// (theme API 1, draft). The themes redefine these functions and the show rules of
// `fw-document`; the writer's markup stays the same for every theme.

// The strings the look shows, in the document's language.
#let fw-strings = (
  en: (
    note: "Note",
    tip: "Tip",
    important: "Important",
    warning: "Warning",
    caution: "Caution",
    contents: "Contents",
  ),
  fr: (
    note: "Remarque",
    tip: "Astuce",
    important: "Important",
    warning: "Avertissement",
    caution: "Attention",
    contents: "Table des matières",
  ),
)

// The string `key` in the language of the text.
#let fw-string(key) = context fw-strings.at(text.lang, default: fw-strings.en).at(key)

// The settings `fw-document` received, for the functions that need them.
#let fw-settings = state("fw-settings", (accent: rgb("#115DF2"), toc-depth: 3))

// The colour of each kind of GitHub alert.
#let fw-alert-colors = (
  note: rgb("#115DF2"),
  tip: rgb("#1a7f37"),
  important: rgb("#8250df"),
  warning: rgb("#9a6700"),
  caution: rgb("#cf222e"),
)

// The whole document: page, fonts, show rules and the title block, alone on its page
// with `cover`.
#let fw-document(
  lang: "en",
  title: none,
  subtitle: none,
  info: (),
  author: (),
  accent: rgb("#115DF2"),
  paper: "a4",
  numbering: false,
  toc-depth: 3,
  header: none,
  footer: none,
  cover: false,
  fonts: (:),
  body,
) = {
  let fonts = (
    text: ("Inter",),
    headings: ("Inter",),
    code: ("IBM Plex Mono",),
    math: ("Libertinus Math",),
  ) + fonts
  let muted = luma(90)
  set document(title: title, author: author)
  set page(
    paper: paper,
    margin: (x: 2.2cm, top: 2.4cm, bottom: 2.6cm),
    header: if header != none {
      set text(size: 8.5pt, fill: muted)
      header
    },
    footer: context {
      set text(size: 8.5pt, fill: muted)
      grid(
        columns: (1fr, auto),
        if footer != none { footer },
        counter(page).display("1 / 1", both: true),
      )
    },
  )
  set text(font: fonts.text, size: 10.5pt, lang: lang, fill: luma(20))
  set par(leading: 0.68em, spacing: 1.15em)
  // Quotes are as the typography rules of the profile left them.
  set smartquote(enabled: false)
  set heading(numbering: if numbering { "1.1.1" })
  show heading: set text(font: fonts.headings, weight: "semibold")
  show heading: set block(above: 1.6em, below: 0.8em)
  show heading.where(level: 1): set text(size: 1.55em)
  show heading.where(level: 2): set text(size: 1.3em)
  show heading.where(level: 3): set text(size: 1.12em)
  show heading.where(level: 1): it => {
    it
    v(-0.5em)
    line(length: 100%, stroke: 0.6pt + luma(215))
  }
  show raw: set text(font: fonts.code, size: 0.9em)
  show raw.where(block: false): box.with(
    fill: luma(242),
    inset: (x: 2.5pt),
    outset: (y: 2.5pt),
    radius: 2pt,
  )
  show raw.where(block: true): block.with(
    width: 100%,
    fill: luma(246),
    inset: 9pt,
    radius: 4pt,
  )
  show math.equation: set text(font: fonts.math)
  show link: set text(fill: accent)
  show quote.where(block: true): it => block(
    inset: (left: 10pt, y: 2pt),
    stroke: (left: 2.5pt + luma(208)),
    text(fill: luma(70), it.body),
  )
  set list(indent: 0.4em)
  set enum(indent: 0.4em)
  fw-settings.update((accent: accent, toc-depth: toc-depth))

  if title != none or info.len() > 0 {
    block(width: 100%, below: 1.8em, {
      if title != none {
        block(below: 0.5em, text(font: fonts.headings, size: 2.1em, weight: "bold", title))
      }
      if subtitle != none {
        block(below: 0.8em, text(size: 1.25em, fill: muted, subtitle))
      }
      if info.len() > 0 {
        grid(
          columns: (auto, 1fr),
          column-gutter: 1.2em,
          row-gutter: 0.5em,
          ..info.map(((label, value)) => (text(fill: muted, label), value)).flatten()
        )
      }
      v(0.4em)
      line(length: 100%, stroke: 0.6pt + luma(200))
    })
    if cover {
      pagebreak()
    }
  }
  body
}

// The table of contents, as deep as the document settings say.
#let fw-toc() = context block(width: 100%, fill: luma(247), inset: 12pt, radius: 4pt, {
  show heading: set text(size: 1.1em)
  show heading: set block(above: 0em, below: 1em)
  outline(title: fw-string("contents"), depth: fw-settings.get().toc-depth)
})

// A GitHub alert: `note`, `tip`, `important`, `warning` or `caution`.
#let fw-alert(kind, body) = block(
  width: 100%,
  inset: (left: 10pt, right: 6pt, y: 6pt),
  stroke: (left: 2.5pt + fw-alert-colors.at(kind)),
  {
    block(below: 0.6em, text(weight: "semibold", fill: fw-alert-colors.at(kind), fw-string(kind)))
    body
  },
)

// A block quote.
#let fw-quote(body) = quote(block: true, body)

// A code block, highlighted when its language is known.
#let fw-code(lang, code) = raw(code, lang: lang, block: true)

// A horizontal rule.
#let fw-rule() = block(above: 1em, below: 1em, line(length: 100%, stroke: 0.6pt + luma(200)))

// The box of a task list item: done or not.
#let fw-task(done) = box(
  width: 0.8em,
  height: 0.8em,
  baseline: 0.1em,
  stroke: 0.7pt + luma(110),
  radius: 1.5pt,
  if done {
    curve(
      stroke: 1pt + luma(30),
      curve.move((0.17em, 0.42em)),
      curve.line((0.34em, 0.6em)),
      curve.line((0.64em, 0.18em)),
    )
  },
)

// A task list: each item starts with its box, without a bullet.
#let fw-tasks(..items) = list(marker: [], ..items)

// A picture at `width` × `height` (its native size), scaled down to fit the space.
#let fw-image(path, width: 1pt, height: 1pt, alt: none) = box(layout(size => {
  let scale = calc.min(1.0, size.width / width)
  if size.height.pt() < 1e9 {
    scale = calc.min(scale, size.height / height)
  }
  image(path, width: width * scale, alt: alt)
}))

// A diagram: a picture of its own, centred.
#let fw-diagram(path, width: 1pt, height: 1pt, alt: none) = block(
  width: 100%,
  align(center, fw-image(path, width: width, height: height, alt: alt)),
)

// A table of `columns` columns whose first `header-rows` rows are its header.
#let fw-table(columns, header-rows, header, ..cells) = {
  show table.cell: it => if it.y < header-rows { strong(it) } else { it }
  table(
    columns: columns,
    stroke: (_, y) => (bottom: if y < header-rows { 0.8pt + luma(150) } else { 0.5pt + luma(215) }),
    fill: (_, y) => if y < header-rows { luma(244) },
    inset: (x: 6pt, y: 5pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
  )
}
