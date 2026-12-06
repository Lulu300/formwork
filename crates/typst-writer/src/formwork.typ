// Formwork's theme base for the PDF (theme API 1, draft): the `fw-*` functions the
// writer's markup calls, in the look of the default theme, `paper` (GitHub). Each theme
// file imports this one and redefines `fw-document` and the functions it styles its own
// way; the writer's markup is the same for every theme.
//
// `fw-document` receives one dictionary, `doc`, from the writer: `lang`, `title`,
// `subtitle`, `organization`, `kind`, `info` (key, label and value rows), `authors`,
// `date`, `version`, `status`, `summary` (the abstract, its paragraphs), `history`
// (version, date, author and changes rows), `draft`, `accent`, `paper`, `size`,
// `numbering`, `cover`, `toc-depth`, `header` and `footer` (the theme part's own, or
// none), `notice` and `cover-note` (the theme text slots, or none), `logo` (the path and alt text of the profile's logo, or none), `code-colors` (background, text and label of dark code blocks, or none),
// `fonts` (a family list per role: text, headings, code, math), `strings` (every word, in
// the document's language) and `alert-colors`. A theme reads what it shows and leaves the
// rest.

// The dictionary `fw-document` received, for the functions that need it.
#let fw-settings = state("fw-settings", (:))

// The word `key` in the document's language: an alert kind, `contents`, `page`…
#let fw-string(key) = context fw-settings.get().strings.at(key)

// A grey for secondary text.
#let fw-muted = luma(95)

// The settings every theme starts from: the document's metadata and language, the
// fonts of each role, links in the accent colour, headings numbered when asked.
#let fw-setup(doc, body) = {
  set document(title: doc.title, author: doc.authors)
  set text(font: doc.fonts.text, size: doc.size, lang: doc.lang, fill: luma(20))
  // Quotes are as the typography rules of the profile left them.
  set smartquote(enabled: false)
  set heading(numbering: if doc.numbering { "1.1.1" })
  show heading: set text(font: doc.fonts.headings)
  show raw: set text(font: doc.fonts.code, size: 1.12em)
  show math.equation: set text(font: doc.fonts.math)
  show link: set text(fill: doc.accent)
  fw-settings.update(doc)
  body
}

// The profile's logo, `height` tall; nothing without one.
#let fw-logo(doc, height: 1.1cm) = if doc.logo != none {
  image(doc.logo.path, height: height, alt: doc.logo.alt)
}

// "Page 3 of 4", in the document's language.
#let fw-page-of() = context [#fw-string("page") #counter(page).display() #fw-string("of") #counter(page).final().first()]

// "3 / 4".
#let fw-page-slash() = context counter(page).display("1 / 1", both: true)

// The items that are not none, separated by dots.
#let fw-joined(..items) = {
  let shown = items.pos().filter(item => item != none)
  if shown.len() > 0 { shown.join([ · ]) }
}

// The values of the title block on one line, separated by dots; the version keeps its
// label ("Version 1.2").
#let fw-meta-line(doc) = {
  let shown = doc.info.map(row => if row.at(0) == "version" { row.at(1) + [ ] + row.at(2) } else { row.at(2) })
  shown.join([ #h(0.35em)·#h(0.35em) ])
}

// The title block rows (key, label, value) as a grid of muted labels and values.
#let fw-info-grid(doc, gutter: 1.6em, label-fill: fw-muted) = grid(
  columns: (auto, 1fr),
  column-gutter: gutter,
  row-gutter: 0.55em,
  ..doc.info.map(((_, label, value)) => (text(fill: label-fill, label), value)).flatten(),
)

// The revision history as a table: the header row, then one row per version.
#let fw-history-table(doc, header-fill: luma(240), header-text: luma(20), stroke: none, zebra: none) = {
  let words = doc.strings
  table(
    columns: (auto, auto, auto, 1fr),
    stroke: stroke,
    fill: (_, y) => if y == 0 { header-fill } else if zebra != none and calc.even(y) { zebra },
    inset: (x: 7pt, y: 5pt),
    table.header(..(words.version, words.date, words.author, words.changes).map(word => text(
      fill: header-text,
      weight: "semibold",
      word,
    ))),
    ..doc.history.flatten(),
  )
}

// A heading with a thin rule under it.
#let fw-ruled(it) = block(
  width: 100%,
  above: 1.6em,
  below: 0.9em,
  inset: (bottom: 0.3em),
  stroke: (bottom: 0.5pt + luma(215)),
  it,
)

// The notice: one line in small capitals above the title, or at the top of the cover;
// nothing without one.
#let fw-notice(doc, fill: fw-muted, below: 1.2em) = if doc.notice != none {
  block(below: below, text(size: 0.78em, weight: "semibold", tracking: 0.12em, fill: fill, upper(doc.notice)))
}

// The cover note under the title block; nothing without one.
#let fw-cover-note(doc, fill: fw-muted) = if doc.cover-note != none {
  block(above: 0pt, below: 1.6em, text(size: 0.9em, fill: fill, doc.cover-note))
}

// The cover note at the foot of a cover page, above a rule; nothing without one. It
// follows a `v(1fr)` that takes the rest of the page.
#let fw-cover-foot(doc, fill: fw-muted, rule: luma(200)) = if doc.cover-note != none {
  block(width: 100%, inset: (top: 0.8em), stroke: (top: 0.6pt + rule), text(size: 0.85em, fill: fill, doc.cover-note))
}

// The title block `front` of a theme with no cover of its own (`none` when the document
// has none), the notice above it and the cover note under it. With `cover`, they are
// alone on the first page, the cover note at its foot. `notice` and `note` place the
// notice and, without a cover, the cover note: a theme that places them inside `front`
// passes `_ => none`.
#let fw-front(doc, front, notice: fw-notice, note: fw-cover-note) = {
  if front == none and doc.notice == none and doc.cover-note == none { return }
  notice(doc)
  front
  if doc.cover {
    v(1fr)
    fw-cover-foot(doc)
    pagebreak()
  } else {
    note(doc)
  }
}

// The closing text after the body, before the footnotes: a short rule, then the text.
#let fw-closing(body) = block(above: 2.2em, width: 100%, {
  line(length: 22%, stroke: 0.6pt + luma(190))
  block(above: 0.9em, text(size: 0.92em, body))
})

// The title block of `paper`: title, subtitle and the values on one line.
#let fw-title-block(doc) = {
  if doc.title == none and doc.info.len() == 0 and doc.logo == none { return }
  block(width: 100%, below: 1.6em, {
    if doc.logo != none { block(below: 0.9em, fw-logo(doc)) }
    if doc.title != none {
      block(below: 0.35em, text(font: doc.fonts.headings, size: 2.1em, weight: "bold", doc.title))
    }
    if doc.subtitle != none {
      block(below: 0.9em, text(size: 1.3em, fill: fw-muted, doc.subtitle))
    }
    if doc.info.len() > 0 {
      text(size: 0.88em, fill: fw-muted, fw-meta-line(doc))
    }
  })
}

// The whole document in the look of `paper`. With `cover`, the title block is alone on
// its page.
#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  set page(
    paper: doc.paper,
    margin: (x: 2.2cm, top: 2.3cm, bottom: 2.4cm),
    header: if doc.header != none {
      set text(size: 0.8em, fill: fw-muted)
      doc.header
    },
    footer: {
      set text(size: 0.8em, fill: fw-muted)
      if doc.footer != none {
        grid(columns: (1fr, auto), doc.footer, fw-page-slash())
      } else {
        align(center, context counter(page).display())
      }
    },
  )
  set par(leading: 0.68em, spacing: 1.15em)
  show heading: set text(weight: "semibold")
  show heading: set block(above: 1.6em, below: 0.75em)
  // Absolute sizes: an em size would fold with Typst's own heading scale.
  show heading.where(level: 1): set text(size: doc.size * 2.13)
  show heading.where(level: 2): set text(size: doc.size * 1.49)
  show heading.where(level: 3): set text(size: doc.size * 1.12)
  show heading.where(level: 1): it => fw-ruled(it)
  show heading.where(level: 2): it => fw-ruled(it)
  show raw.where(block: false): box.with(fill: luma(240), inset: (x: 2.5pt), outset: (y: 2.5pt), radius: 2pt)
  show raw.where(block: true): block.with(width: 100%, fill: luma(246), inset: 10pt, radius: 4pt)
  set list(indent: 0.5em)
  set enum(indent: 0.5em)
  fw-front(doc, fw-title-block(doc))
  body
}

// The entries of a table of contents as links, in the accent colour, without page
// numbers: the look of an online contents box.
#let fw-toc-links(depth, fill) = {
  show outline.entry: it => block(above: 0.45em, below: 0pt, link(
    it.element.location(),
    it.indented(it.prefix(), text(fill: fill, it.body())),
  ))
  outline(title: none, depth: depth)
}

// The table of contents, as deep as the settings say.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(width: 100%, stroke: 0.6pt + luma(215), inset: (x: 12pt, y: 11pt), radius: 5pt, below: 1.6em, {
    block(below: 0.7em, text(weight: "semibold", doc.strings.contents))
    fw-toc-links(doc.toc-depth, doc.accent)
  })
}

// A GitHub alert: `note`, `tip`, `important`, `warning` or `caution`.
#let fw-alert(kind, body) = context {
  let color = fw-settings.get().alert-colors.at(kind)
  block(width: 100%, inset: (left: 10pt, right: 6pt, y: 6pt), stroke: (left: 2.5pt + color), {
    block(below: 0.6em, text(weight: "semibold", fill: color, fw-string(kind)))
    body
  })
}

// A block quote.
#let fw-quote(body) = block(
  inset: (left: 10pt, y: 2pt),
  stroke: (left: 2.5pt + luma(208)),
  text(fill: luma(80), body),
)

// A code block, highlighted when its language is known.
#let fw-code(lang, code) = raw(code, lang: lang, block: true)

// A horizontal rule.
#let fw-rule() = block(above: 1em, below: 1em, line(length: 100%, stroke: 0.6pt + luma(200)))

// The box of a task list item: done or not, in `color`.
#let fw-task(done, color: luma(30), filled: false) = box(
  width: 0.8em,
  height: 0.8em,
  baseline: 0.1em,
  stroke: 0.7pt + if filled { color } else { luma(110) },
  fill: if filled and done { color },
  radius: 1.5pt,
  if done {
    curve(
      stroke: 1pt + if filled { white } else { color },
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

// A picture alone in its paragraph: centred, its alt text as its caption when a theme
// shows captions (`caption`); `paper` shows none.
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = block(
  width: 100%,
  above: 1.2em,
  below: 1.2em,
  align(center, fw-image(path, width: width, height: height, alt: alt)),
)

// A numbered caption under a picture: "Figure 1", then `separator` and the text.
#let fw-numbered-caption(text-body, separator: [ — ]) = {
  counter("fw-figure").step()
  context {
    strong[#fw-string("figure") #counter("fw-figure").display()]
    separator
    text-body
  }
}

// A diagram: a picture of its own, centred.
#let fw-diagram(path, width: 1pt, height: 1pt, alt: none) = block(
  width: 100%,
  above: 1.2em,
  below: 1.2em,
  align(center, fw-image(path, width: width, height: height, alt: alt)),
)

// A footnote: at the foot of the page.
#let fw-note(body) = footnote(body)

// A table of `columns` columns whose first `header-rows` rows are its header.
#let fw-table(columns, header-rows, header, ..cells) = {
  show table.cell: it => if it.y < header-rows { strong(it) } else { it }
  table(
    columns: columns,
    stroke: (_, y) => (bottom: if y < header-rows { 0.8pt + luma(150) } else { 0.5pt + luma(215) }),
    fill: (_, y) => if y < header-rows { luma(244) } else if calc.even(y - header-rows) { none } else { luma(249) },
    inset: (x: 7pt, y: 5pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
  )
}
