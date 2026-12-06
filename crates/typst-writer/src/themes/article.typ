// article: the look of a LaTeX article. Computer Modern, justified text with indented
// paragraphs, a centred title block with its abstract, numbered sections, a contents
// list with dot leaders and booktabs tables.
#import "formwork.typ": *

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  set page(
    paper: doc.paper,
    margin: (x: 3.3cm, top: 3cm, bottom: 3.2cm),
    header: if doc.header != none {
      set text(size: 0.85em, style: "italic")
      align(center, doc.header)
    },
    footer: {
      set text(size: 0.9em)
      if doc.footer != none {
        grid(columns: (1fr, auto, 1fr), doc.footer, context counter(page).display(), [])
      } else {
        align(center, context counter(page).display())
      }
    },
  )
  set par(justify: true, leading: 0.55em, spacing: 0.55em, first-line-indent: 1.5em)
  show heading: set text(weight: "bold")
  show heading: set block(above: 1.5em, below: 0.8em)
  show heading.where(level: 1): set text(size: doc.size * 1.29)
  show heading.where(level: 2): set text(size: doc.size * 1.1)
  show heading.where(level: 3): set text(size: doc.size * 1.0)
  show heading: it => {
    if it.numbering == none { return it }
    block(counter(heading).display(it.numbering) + h(1em) + it.body)
  }
  show raw.where(block: true): block.with(inset: (left: 1.5em, y: 0.2em))
  show raw: set raw(theme: none)
  show list: set block(spacing: 0.8em)
  show enum: set block(spacing: 0.8em)
  set list(indent: 1em)
  set enum(indent: 1em)
  show footnote.entry: set text(size: 0.85em)

  let front = if doc.title != none or doc.info.len() > 0 or doc.notice != none {
    v(2.5cm)
    if doc.notice != none { align(center, fw-notice(doc)) }
    align(center, {
      if doc.logo != none { block(below: 1.2em, fw-logo(doc)) }
      if doc.title != none {
        block(below: 0.6em, text(size: 1.65em, doc.title))
      }
      if doc.subtitle != none {
        block(below: 1.4em, text(size: 1.2em, doc.subtitle))
      }
      if doc.authors.len() > 0 {
        block(below: 1.1em, text(size: 1.1em, doc.authors.join(h(2.5em))))
      }
      let others = (..doc, info: doc.info.filter(row => row.at(0) != "author"))
      if others.info.len() > 0 {
        block(below: 1.6em, text(size: 1.1em, fw-meta-line(others)))
      }
    })
    if doc.summary != none {
      align(center, block(width: 80%, {
        block(below: 0.6em, text(size: 0.9em, weight: "bold", doc.strings.abstract))
        set par(first-line-indent: 0pt)
        align(left, text(size: 0.9em, doc.summary))
      }))
    }
    if not doc.cover and doc.cover-note != none {
      align(center, block(width: 80%, above: 1.4em, fw-cover-note(doc)))
    }
    v(1.6em)
  }
  fw-front(doc, front, notice: _ => none, note: _ => none)
  body
}

// The contents, as LaTeX lists them: sections in bold, dot leaders and page numbers.
#let fw-toc() = context {
  let doc = fw-settings.get()
  block(below: 2em, {
    block(below: 0.9em, text(size: 1.2em, weight: "bold", doc.strings.contents))
    set par(first-line-indent: 0pt, justify: false)
    show outline.entry.where(level: 1): it => block(above: 0.7em, strong(it))
    outline(title: none, depth: doc.toc-depth, indent: auto)
  })
}

// An alert: its kind in small capitals, the text indented beside a thin rule.
#let fw-alert(kind, body) = block(width: 100%, inset: (left: 1em, y: 0.2em), stroke: (left: 0.5pt + luma(60)), {
  set par(first-line-indent: 0pt)
  block(below: 0.5em, smallcaps(text(weight: "bold", fw-string(kind))))
  body
})

// A quotation: indented on both sides.
#let fw-quote(body) = pad(x: 2em, {
  set par(first-line-indent: 0pt)
  body
})

// A booktabs table: rules above and below, a thinner one under the header, no fill.
#let fw-table(columns, header-rows, header, ..cells) = align(center, table(
  columns: columns,
  stroke: none,
  inset: (x: 6pt, y: 4pt),
  table.hline(y: 0, stroke: 1pt),
  ..if header.len() > 0 { (table.header(..header),) },
  table.hline(y: header-rows, stroke: 0.5pt),
  ..cells,
  table.hline(stroke: 1pt),
))

// A figure: the picture, then its alt text as a numbered caption.
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = block(width: 100%, above: 1.2em, below: 1.2em, align(center, {
  fw-image(path, width: width, height: height, alt: alt)
  if alt != none and alt != "" {
    block(above: 0.7em, text(size: 0.9em, fw-numbered-caption(alt, separator: [: ])))
  }
}))
