// docs: manuals and how-tos, the look of online documentation (MkDocs Material,
// Docusaurus). On paper, a coloured top bar on each page with the title, the
// organization and the version; a contents card; dark code blocks; Material alerts.
#import "formwork.typ": *

// The height of the top bar.
#let fw-bar = 1.5cm

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  let bar-right = if doc.header != none { doc.header } else {
    fw-joined(doc.organization, if doc.version != none [v#doc.version])
  }
  set page(
    paper: doc.paper,
    margin: (x: 2.2cm, top: fw-bar + 1.6cm, bottom: 2.2cm),
    background: place(top + left, block(width: 100%, height: fw-bar, fill: doc.accent, inset: (x: 2.2cm), align(left + horizon, {
      set text(font: doc.fonts.headings, size: 0.85em, fill: white)
      grid(
        columns: (auto, 1fr, auto),
        align: horizon,
        column-gutter: if doc.logo != none { 0.6em } else { 0pt },
        fw-logo(doc, height: 0.7cm),
        if doc.title != none { strong(doc.title) },
        if bar-right != none { text(fill: white.transparentize(20%), bar-right) },
      )
    }))),
    footer: {
      set text(size: 0.8em, fill: fw-muted)
      grid(columns: (1fr, auto), if doc.footer != none { doc.footer } else { doc.date }, context counter(page).display())
    },
  )
  set par(leading: 0.7em, spacing: 1.15em)
  show heading: set block(above: 1.7em, below: 0.8em)
  show heading.where(level: 1): set text(size: doc.size * 1.81, weight: "regular")
  show heading.where(level: 2): set text(size: doc.size * 1.28, weight: "semibold")
  show heading.where(level: 3): set text(size: doc.size * 1.05, weight: "semibold")
  show raw.where(block: false): box.with(fill: luma(238), inset: (x: 3pt), outset: (y: 2.5pt), radius: 3pt)
  let code = doc.code-colors
  show raw.where(block: true): it => block(width: 100%, fill: code.background, inset: (x: 14pt, y: 12pt), radius: 5pt, {
    set text(fill: code.text)
    if it.lang != none {
      place(top + right, dx: 6pt, dy: -6pt, text(size: 0.8em, fill: code.label, it.lang))
    }
    it
  })
  show raw.where(block: true): set raw(theme: "code-dark.tmTheme")
  set list(indent: 0.5em)
  set enum(indent: 0.5em)

  if doc.title != none or doc.info.len() > 0 {
    block(width: 100%, below: 1.8em, {
      if doc.logo != none { block(below: 0.9em, fw-logo(doc)) }
      if doc.title != none {
        block(below: 0.6em, text(font: doc.fonts.headings, size: 2.3em, weight: "bold", doc.title))
      }
      if doc.subtitle != none { block(below: 0.9em, text(size: 1.25em, fill: fw-muted, doc.subtitle)) }
      if doc.info.len() > 0 { text(size: 0.85em, fill: fw-muted, fw-meta-line(doc)) }
    })
    if doc.cover { pagebreak() }
  }
  body
}

// The contents: a light card with a small capitals title and links.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(width: 100%, fill: luma(245), inset: (x: 16pt, y: 14pt), radius: 5pt, below: 1.8em, {
    block(below: 0.8em, text(size: 0.78em, weight: "bold", tracking: 0.08em, fill: fw-muted, upper(doc.strings.contents)))
    fw-toc-links(doc.toc-depth, doc.accent)
  })
}

// A Material alert: a coloured left edge and a tinted title bar.
#let fw-alert(kind, body) = context {
  let color = fw-settings.get().alert-colors.at(kind)
  block(width: 100%, stroke: (left: 3pt + color), radius: 3pt, fill: white, breakable: false, {
    block(width: 100%, fill: color.lighten(88%), inset: (x: 12pt, y: 6pt), below: 0pt, text(
      size: 0.9em,
      weight: "semibold",
      fw-string(kind),
    ))
    block(inset: (x: 12pt, y: 8pt), above: 0pt, body)
  })
}

// A quotation: muted, beside a thin rule.
#let fw-quote(body) = block(inset: (left: 12pt, y: 2pt), stroke: (left: 2pt + luma(215)), text(fill: fw-muted, body))

// A table in a light frame, its header on grey.
#let fw-table(columns, header-rows, header, ..cells) = {
  show table.cell: it => if it.y < header-rows { strong(it) } else { it }
  set text(size: 0.92em)
  block(stroke: 0.6pt + luma(220), radius: 4pt, clip: true, table(
    columns: columns,
    stroke: (_, y) => if y > 0 { (top: 0.5pt + luma(225)) },
    fill: (_, y) => if y < header-rows { luma(246) },
    inset: (x: 10pt, y: 7pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
  ))
}

// A figure: the picture with rounded corners and its caption, centred.
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = block(width: 100%, above: 1.2em, below: 1.2em, align(center, {
  fw-image(path, width: width, height: height, alt: alt)
  if alt != none and alt != "" {
    block(above: 0.7em, text(size: 0.85em, fill: fw-muted, alt))
  }
}))
