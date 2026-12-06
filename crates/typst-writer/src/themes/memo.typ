// memo: short internal notes and decisions. A MEMO header with To, From, Date and
// Subject (front matter `to` and `from`), compact IBM Plex text, headings in the accent
// colour, no numbers and no contents unless asked.
#import "formwork.typ": *

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  // "Acme — memo · Draft".
  let sender = if doc.organization != none and doc.kind != none [#doc.organization — #lower(doc.kind)] else { doc.organization }
  let footer-left = if doc.footer != none { doc.footer } else { fw-joined(sender, doc.status) }
  set page(
    paper: doc.paper,
    margin: (x: 2.2cm, top: 2cm, bottom: 2.2cm),
    header: if doc.header != none {
      set text(size: 0.8em, fill: fw-muted)
      doc.header
    },
    footer: {
      set text(size: 0.8em, fill: fw-muted)
      grid(columns: (1fr, auto), footer-left, fw-page-slash())
    },
  )
  set par(leading: 0.6em, spacing: 0.95em)
  show heading: set text(weight: "bold")
  show heading: set block(above: 1.3em, below: 0.6em)
  show heading.where(level: 1): set text(size: doc.size * 1.25, fill: doc.accent)
  show heading.where(level: 2): set text(size: doc.size * 1.05)
  show heading.where(level: 3): set text(size: doc.size * 1.0, weight: "regular", style: "italic")
  show raw.where(block: true): block.with(width: 100%, fill: luma(246), inset: 9pt, radius: 2pt)
  set list(indent: 0.2em, marker: [–])
  set enum(indent: 0.2em)

  fw-front(doc, {
    block(width: 100%, below: 0.9em, inset: (bottom: 0.5em), stroke: (bottom: 1.4pt + doc.accent), grid(
      columns: (1fr, auto),
      align: (left + bottom, right + bottom),
      if doc.kind != none { text(size: 2.6em, weight: "bold", fill: doc.accent, upper(doc.kind)) },
      stack(spacing: 0.6em, ..(
        if doc.logo != none { align(right, fw-logo(doc, height: 1cm)) },
        if doc.organization != none {
          text(size: 0.85em, weight: "bold", tracking: 0.14em, fill: fw-muted, upper(doc.organization))
        },
      ).filter(item => item != none)),
    ))
    if doc.info.len() > 0 {
      block(width: 100%, below: 1.6em, inset: (y: 0.4em, bottom: 1em), stroke: (bottom: 0.6pt + luma(190)), {
        // The subject, the last row, stands out.
        show grid.cell: it => if it.x == 1 and it.y == doc.info.len() - 1 { strong(it) } else { it }
        fw-info-grid(doc, gutter: 3.2em)
      })
    }
  })
  body
}

// The contents, when asked for: a plain list with page numbers.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(below: 1.4em, {
    block(below: 0.6em, text(weight: "bold", doc.strings.contents))
    outline(title: none, depth: doc.toc-depth, indent: auto)
  })
}

// A table: a rule under the header and thin rules between rows, no fill.
#let fw-table(columns, header-rows, header, ..cells) = {
  show table.cell: it => if it.y < header-rows { strong(it) } else { it }
  table(
    columns: columns,
    stroke: (_, y) => (bottom: if y < header-rows { 0.9pt + luma(40) } else { 0.4pt + luma(215) }),
    inset: (x: 7pt, y: 5pt),
    ..if header.len() > 0 { (table.header(..header),) },
    ..cells,
  )
}
