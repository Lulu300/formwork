// spec: specifications, procedures and standards. A document control table, the
// revision history and the contents on the first page; headings numbered to 1.1.1 with
// the number in the margin, gridded tables, line-numbered code, a DRAFT watermark while
// `status` says so, and the version in the header.
#import "formwork.typ": *

// The grey of label cells and table headers.
#let fw-spec-fill = luma(234)
#let fw-spec-rule = 0.5pt + luma(195)

// The document control table: two label and value pairs per row.
#let fw-control(doc) = {
  // The version and the status stand out, as in a document control block.
  let cells = doc.info.map(((key, label, value)) => (
    table.cell(fill: fw-spec-fill, text(weight: "bold", label)),
    if key in ("version", "status") { strong(value) } else { value },
  ))
  let rows = calc.ceil(cells.len() / 2)
  let flat = cells.flatten()
  if calc.odd(cells.len()) { flat += ([], []) }
  table(columns: (auto, 1fr, auto, 1fr), stroke: fw-spec-rule, inset: (x: 8pt, y: 5pt), ..flat)
}

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  set page(
    paper: doc.paper,
    margin: (left: 3cm, right: 2.2cm, top: 2.5cm, bottom: 2.4cm),
    background: if doc.draft {
      rotate(-45deg, text(font: doc.fonts.headings, size: 120pt, weight: "bold", fill: luma(244), upper(doc.strings.draft)))
    },
    header: context if counter(page).get().first() > 1 {
      set text(font: doc.fonts.headings, size: 0.8em, fill: fw-muted)
      let version-text = fw-joined(if doc.version != none [#doc.strings.version #doc.version], doc.status)
      block(width: 100%, inset: (bottom: 0.4em), stroke: (bottom: fw-spec-rule), grid(
        columns: (auto, 1fr, auto),
        align: horizon,
        column-gutter: if doc.logo != none { 0.6em } else { 0pt },
        fw-logo(doc, height: 0.5cm),
        if doc.header != none { doc.header } else { doc.title },
        version-text,
      ))
    },
    footer: {
      set text(font: doc.fonts.headings, size: 0.8em, fill: fw-muted)
      block(width: 100%, inset: (top: 0.4em), stroke: (top: fw-spec-rule), grid(
        columns: (1fr, auto),
        if doc.footer != none { doc.footer } else { doc.organization },
        fw-page-slash(),
      ))
    },
  )
  set par(justify: true, leading: 0.62em, spacing: 1em)
  show heading: set text(fill: doc.accent, weight: "bold")
  show heading: set block(above: 1.5em, below: 0.7em)
  show heading.where(level: 1): set text(size: doc.size * 1.4)
  show heading.where(level: 2): set text(size: doc.size * 1.15)
  show heading.where(level: 3): set text(size: doc.size * 1.0)
  // The number hangs in the left margin.
  show heading: it => {
    if it.numbering == none { return it }
    let number = counter(heading).display(it.numbering)
    block(context {
      let width = measure(number).width + 0.6em
      h(-width) + box(width: width, number) + it.body
    })
  }
  show raw.where(block: true): it => block(width: 100%, stroke: fw-spec-rule, fill: luma(250), inset: (x: 10pt, y: 8pt), {
    show raw.line: line => box(width: 2em, align(right, text(fill: luma(160), str(line.number)))) + h(0.9em) + line.body
    it
  })
  set list(indent: 0.5em)
  set enum(indent: 0.5em)

  fw-notice(doc)
  block(width: 100%, below: 1.4em, inset: (bottom: 0.7em), stroke: (bottom: 1.5pt + doc.accent), {
    set text(font: doc.fonts.headings)
    place(top + right, fw-logo(doc))
    let kicker = fw-joined(doc.organization, doc.kind)
    if kicker != none {
      block(below: 0.7em, text(size: 0.8em, weight: "bold", tracking: 0.12em, fill: fw-muted, upper(kicker)))
    }
    if doc.title != none { block(below: 0.6em, text(size: 2em, weight: "bold", fill: doc.accent, doc.title)) }
    if doc.subtitle != none { text(size: 1.2em, fill: fw-muted, doc.subtitle) }
  })
  if doc.info.len() > 0 {
    block(below: 1.6em, {
      set text(font: doc.fonts.headings, size: 0.88em)
      set par(justify: false)
      fw-control(doc)
    })
  }
  // The cover note comes before the revision history, or at the foot of the cover.
  if not doc.cover { fw-cover-note(doc) }
  if doc.history.len() > 0 {
    block(below: 0.8em, text(font: doc.fonts.headings, weight: "bold", fill: doc.accent, doc.strings.history))
    block(below: 1.6em, {
      set text(font: doc.fonts.headings, size: 0.88em)
      set par(justify: false)
      fw-history-table(doc, header-fill: fw-spec-fill, stroke: fw-spec-rule)
    })
  }
  if doc.cover {
    v(1fr)
    fw-cover-foot(doc)
    pagebreak()
  }
  body
}

// The contents: every level with dot leaders; the body starts on the next page.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(below: 0.8em, text(font: doc.fonts.headings, weight: "bold", fill: doc.accent, doc.strings.contents))
  {
    set text(font: doc.fonts.headings, size: 0.9em)
    set par(justify: false)
    outline(title: none, depth: doc.toc-depth, indent: auto)
  }
  pagebreak(weak: true)
}

// An alert: a bar of its colour with its kind in capitals, over a framed box.
#let fw-alert(kind, body) = context {
  let doc = fw-settings.get()
  let color = doc.alert-colors.at(kind)
  block(width: 100%, stroke: 0.6pt + color, breakable: false, {
    block(width: 100%, fill: color, inset: (x: 10pt, y: 4pt), below: 0pt, text(
      font: doc.fonts.headings,
      size: 0.8em,
      weight: "bold",
      tracking: 0.1em,
      fill: white,
      upper(fw-string(kind)),
    ))
    block(inset: (x: 10pt, y: 7pt), above: 0pt, body)
  })
}

// A quotation: indented, muted.
#let fw-quote(body) = pad(left: 1.5em, text(fill: fw-muted, body))

// A table gridded all over, its header on grey.
#let fw-table(columns, header-rows, header, ..cells) = context {
  let doc = fw-settings.get()
  set text(font: doc.fonts.headings, size: 0.88em)
  set par(justify: false)
  show table.cell: it => if it.y < header-rows { strong(it) } else { it }
  table(
    columns: columns,
    stroke: fw-spec-rule,
    fill: (_, y) => if y < header-rows { fw-spec-fill },
    inset: (x: 8pt, y: 5pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
  )
}

// A figure with its numbered caption: "Figure 1. …".
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = context {
  let doc = fw-settings.get()
  block(width: 100%, above: 1.2em, below: 1.2em, align(center, {
    fw-image(path, width: width, height: height, alt: alt)
    if alt != none and alt != "" {
      block(above: 0.8em, text(font: doc.fonts.headings, size: 0.82em, fw-numbered-caption(alt, separator: [. ])))
    }
  }))
}
