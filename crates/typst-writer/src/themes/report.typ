// report: business and technical reports, in the spirit of Eisvogel. A cover with an
// accent band, the abstract and an info grid; the revision history and the contents on
// the next page; serif text, sans headings in the accent colour, a header with the title
// and version, and "Page x of y" in the footer, counted from after the cover.
#import "formwork.typ": *
#import "formwork.typ": fw-task as fw-base-task

// A lighter shade of the accent, for zebra rows and code.
#let fw-light(accent) = accent.lighten(92%)

// The cover: the band with the notice, organization, title and subtitle, then the
// abstract and the info grid, and the cover note at the foot; the footer names the
// organization and status.
#let fw-cover-page(doc) = page(margin: (x: 0pt, top: 0pt, bottom: 2.4cm), header: none, footer: pad(
  x: 2.4cm,
  text(size: 0.8em, fill: fw-muted, doc.footer),
))[
  #stack(block(width: 100%, height: 10.5cm, fill: doc.accent, inset: (x: 2.4cm, top: 2.2cm, bottom: 1.4cm), {
    set text(fill: white, font: doc.fonts.headings)
    place(top + right, fw-logo(doc, height: 1.4cm))
    fw-notice(doc, fill: white.transparentize(15%), below: 1em)
    if doc.organization != none {
      text(size: 0.85em, weight: "bold", tracking: 0.14em, upper(doc.organization))
    }
    v(1fr)
    if doc.title != none {
      block(below: 0.9em, text(size: 2.5em, weight: "bold", doc.title))
    }
    if doc.subtitle != none {
      text(size: 1.35em, fill: white.transparentize(10%), doc.subtitle)
    }
  }), block(width: 100%, height: 0.25cm, fill: doc.accent.lighten(50%)))
  #pad(x: 2.4cm, top: 1.4cm, {
    if doc.summary != none {
      block(below: 2.2em, { set par(justify: true); doc.summary })
    }
    set text(font: doc.fonts.headings, size: 0.9em)
    fw-info-grid(doc, gutter: 3em)
  })
  #if doc.cover-note != none {
    v(1fr)
    pad(x: 2.4cm, bottom: 0.6cm, fw-cover-foot(doc))
  }
]

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  let footer-left = if doc.footer != none { doc.footer } else {
    fw-joined(doc.organization, doc.status)
  }
  set page(
    paper: doc.paper,
    margin: (x: 2.4cm, top: 2.6cm, bottom: 2.4cm),
    header: context {
      set text(size: 0.8em, fill: fw-muted, font: doc.fonts.headings)
      let version-text = if doc.version != none [#doc.strings.version #doc.version]
      block(width: 100%, inset: (bottom: 0.4em), stroke: (bottom: 0.6pt + doc.accent.lighten(40%)), grid(
        columns: (auto, 1fr, auto),
        align: horizon,
        column-gutter: if doc.logo != none { 0.6em } else { 0pt },
        fw-logo(doc, height: 0.5cm),
        if doc.header != none { doc.header } else { doc.title },
        version-text,
      ))
    },
    footer: {
      set text(size: 0.8em, fill: fw-muted, font: doc.fonts.headings)
      grid(columns: (1fr, auto), footer-left, fw-page-of())
    },
  )
  set par(justify: true, leading: 0.65em, spacing: 1.1em)
  show heading: set text(fill: doc.accent, weight: "bold")
  show heading: set block(above: 1.7em, below: 0.8em)
  show heading.where(level: 1): set text(size: doc.size * 1.62)
  show heading.where(level: 2): set text(size: doc.size * 1.23, weight: "semibold")
  show heading.where(level: 3): set text(size: doc.size * 1.05, fill: luma(30))
  show heading: it => {
    if it.numbering == none { return it }
    block(counter(heading).display(it.numbering) + h(0.5em) + it.body)
  }
  show raw.where(block: false): box.with(fill: fw-light(doc.accent), inset: (x: 2.5pt), outset: (y: 2.5pt), radius: 2pt)
  show raw.where(block: true): block.with(
    width: 100%,
    fill: luma(245),
    inset: (x: 12pt, y: 10pt),
    stroke: (left: 2.5pt + doc.accent),
  )
  set list(indent: 0.5em)
  set enum(indent: 0.5em)

  if doc.cover {
    fw-cover-page((..doc, footer: footer-left))
    counter(page).update(1)
  } else {
    fw-notice(doc)
    if doc.title != none or doc.info.len() > 0 {
      block(width: 100%, below: 1.8em, inset: (bottom: 1em), stroke: (bottom: 1.5pt + doc.accent), {
        set text(font: doc.fonts.headings)
        place(top + right, fw-logo(doc))
        if doc.organization != none {
          block(below: 0.8em, text(size: 0.8em, weight: "bold", tracking: 0.14em, fill: doc.accent, upper(doc.organization)))
        }
        if doc.title != none { block(below: 0.4em, text(size: 2.1em, weight: "bold", fill: doc.accent, doc.title)) }
        if doc.subtitle != none { block(below: 0.9em, text(size: 1.2em, fill: fw-muted, doc.subtitle)) }
        text(size: 0.85em, fw-info-grid(doc))
      })
    }
    fw-cover-note(doc)
    if doc.summary != none { block(below: 1.6em, emph(doc.summary)) }
  }
  if doc.history.len() > 0 {
    block(below: 1.4em, text(font: doc.fonts.headings, size: 1.3em, weight: "bold", fill: doc.accent, doc.strings.history))
    block(below: 2em, {
      set text(font: doc.fonts.headings, size: 0.85em)
      set par(justify: false)
      fw-history-table(
        doc,
        header-fill: doc.accent,
        header-text: white,
        zebra: fw-light(doc.accent),
        stroke: (_, y) => if y > 0 { (bottom: 0.5pt + luma(225)) },
      )
    })
  }
  body
}

// The contents: titled in the accent colour, chapters in bold, dot leaders; after a
// cover, the body starts on the next page.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(below: 1.4em, text(font: doc.fonts.headings, size: 1.3em, weight: "bold", fill: doc.accent, doc.strings.contents))
  {
    set text(font: doc.fonts.headings, size: 0.95em)
    set par(justify: false)
    show outline.entry.where(level: 1): it => block(above: 0.8em, strong(it))
    outline(title: none, depth: doc.toc-depth, indent: auto)
  }
  if doc.cover { pagebreak(weak: true) } else { v(1.5em) }
}

// An alert: a tinted box with its kind in small capitals.
#let fw-alert(kind, body) = context {
  let doc = fw-settings.get()
  let color = doc.alert-colors.at(kind)
  block(width: 100%, fill: color.lighten(92%), inset: (x: 12pt, y: 9pt), radius: 3pt, {
    block(below: 0.6em, text(font: doc.fonts.headings, size: 0.8em, weight: "bold", tracking: 0.06em, fill: color, upper(fw-string(kind))))
    body
  })
}

// A quotation: italic, muted, beside a thin rule.
#let fw-quote(body) = block(inset: (left: 12pt, y: 2pt), stroke: (left: 0.8pt + fw-muted), text(style: "italic", fill: fw-muted, body))

// A table: the header on the accent colour, zebra rows, an accent rule under it.
#let fw-table(columns, header-rows, header, ..cells) = context {
  let doc = fw-settings.get()
  set text(font: doc.fonts.headings, size: 0.88em)
  set par(justify: false)
  show table.cell: it => if it.y < header-rows { text(fill: white, weight: "semibold", it) } else { it }
  table(
    columns: columns,
    stroke: none,
    fill: (_, y) => if y < header-rows { doc.accent } else if calc.odd(y - header-rows) { fw-light(doc.accent) },
    inset: (x: 8pt, y: 6pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
    table.hline(stroke: 1pt + doc.accent),
  )
}

// A figure with its numbered caption: "Figure 1 — …".
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = context {
  let doc = fw-settings.get()
  block(width: 100%, above: 1.2em, below: 1.2em, align(center, {
    fw-image(path, width: width, height: height, alt: alt)
    if alt != none and alt != "" {
      block(above: 0.8em, text(font: doc.fonts.headings, size: 0.8em, fill: fw-muted, fw-numbered-caption(alt)))
    }
  }))
}

// A task box, filled with the accent colour when done.
#let fw-task(done) = context fw-base-task(done, color: fw-settings.get().accent, filled: true)
