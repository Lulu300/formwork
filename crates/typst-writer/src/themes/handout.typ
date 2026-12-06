// handout: handouts, briefs and essays with notes, in the spirit of Tufte. A narrow text
// column beside a wide margin that holds the footnotes as numbered sidenotes, the
// contents and the captions; Libertinus, italic headings, no bold in the headings, full-
// width diagrams.
#import "formwork.typ": *

// The page margins, and the column in the right margin that the notes use.
#let fw-left = 2.4cm
#let fw-right = 7.4cm
#let fw-gap = 0.8cm
#let fw-note-width = fw-right - fw-gap - 1cm

// The left edge of the notes column, from the left of the page.
#let fw-notes-x(paper) = (if paper == "us-letter" { 21.59cm } else { 21cm }) - fw-right + fw-gap

// The top and bottom page margins, and the page height.
#let fw-top = 2.6cm
#let fw-bottom = 2.6cm
#let fw-page-height(paper) = if paper == "us-letter" { 27.94cm } else { 29.7cm }

// The room between two items of the margin.
#let fw-margin-gap = 8pt

// `body` in the notes column, level with where it is called: a sidenote with its
// `number`, a caption or the contents. It takes no room in the text: it leaves a marker,
// and each page's background lays out the markers of the page in one pass.
#let fw-margin(body, number: none) = [#metadata((number: number, body: body))<fw-margin-item>]

// One item of the margin as it shows, `width` wide.
#let fw-margin-block(doc, item, width: fw-note-width) = block(width: width, {
  set text(size: doc.size * 0.8, fill: fw-muted)
  set par(justify: false, leading: 0.5em, first-line-indent: 0pt)
  if item.number != none [#super(str(item.number)) ]
  item.body
})

// The margin up to page `last`, in one pass over the pages: on each page the items go
// below one another, from where they are called; an item that no longer fits goes to the
// top of the next page, and every item after it too, so that they keep their order. An
// item taller than a whole column fits on no page. Gives the items page `last` shows,
// with their top, and the items left over: still waiting, or fitting nowhere.
#let fw-margin-plan(doc, last) = {
  let items = query(<fw-margin-item>)
  let bottom = fw-page-height(doc.paper) - fw-bottom
  let carried = ()
  let nowhere = ()
  let placed = ()
  for page in range(1, last + 1) {
    let anchored = items
      .filter(marker => marker.location().page() == page)
      .map(marker => (y: marker.location().position().y, item: marker.value))
    let queue = carried + anchored
    carried = ()
    placed = ()
    let cursor = fw-top
    for entry in queue {
      let height = measure(fw-margin-block(doc, entry.item)).height
      let y = calc.max(cursor, entry.y)
      if height > bottom - fw-top {
        nowhere.push(entry.item)
      } else if carried.len() == 0 and y + height <= bottom {
        placed.push((y: y, item: entry.item))
        cursor = y + height + fw-margin-gap
      } else {
        carried.push((y: fw-top, item: entry.item))
      }
    }
  }
  (placed: placed, left: nowhere + carried.map(entry => entry.item))
}

// The page of the end of the body: the last page whose margin holds items.
#let fw-margin-last() = query(<fw-margin-end>).first().location().page()

// The margin of the current page.
#let fw-margin-page(doc) = context {
  let page = here().page()
  if page <= fw-margin-last() {
    for entry in fw-margin-plan(doc, page).placed {
      place(top + left, dx: fw-notes-x(doc.paper), dy: entry.y, fw-margin-block(doc, entry.item))
    }
  }
}

// The items the margin could not hold, after the body, with a warning (SMP-13): a note
// is never lost nor drawn over another.
#let fw-margin-rest(doc) = context {
  let rest = fw-margin-plan(doc, fw-margin-last()).left
  if rest.len() > 0 {
    [#metadata("sidenotes-at-end")<fw-warning>]
    block(above: 2em, width: 100%, {
      line(length: 30%, stroke: 0.5pt + fw-muted)
      for item in rest {
        fw-margin-block(doc, item, width: 100%)
      }
    })
  }
}

#let fw-document(doc, body) = {
  show: fw-setup.with(doc)
  set page(
    paper: doc.paper,
    margin: (left: fw-left, right: fw-right, top: fw-top, bottom: fw-bottom),
    background: fw-margin-page(doc),
    header: context if counter(page).get().first() > 1 {
      set text(size: 0.8em, tracking: 0.04em)
      box(width: 100% + fw-right - 1cm, align(right, {
        if doc.logo != none { box(baseline: 20%, fw-logo(doc, height: 0.45cm)) + h(0.8em) }
        smallcaps(lower(if doc.header != none { doc.header } else { doc.title }))
        h(1em)
        counter(page).display()
      }))
    },
    footer: if doc.footer != none {
      set text(size: 0.8em, fill: fw-muted)
      doc.footer
    },
  )
  set par(leading: 0.62em, spacing: 1em)
  show heading: set text(weight: "regular", style: "italic")
  show heading: set block(above: 1.6em, below: 0.7em)
  show heading.where(level: 1): set text(size: doc.size * 1.55)
  show heading.where(level: 2): set text(size: doc.size * 1.23)
  show heading.where(level: 3): set text(size: doc.size * 1.05)
  show raw.where(block: true): block.with(inset: (left: 1.2em, y: 0.2em))
  show raw: set raw(theme: none)
  set list(indent: 0.4em)
  set enum(indent: 0.4em)

  // Without a cover, the cover note sits in the margin beside the title.
  let note = if not doc.cover and doc.cover-note != none { fw-margin(emph(doc.cover-note)) }
  fw-front(doc, note: _ => none, if doc.title != none or doc.info.len() > 0 or note != none {
    block(below: 1.6em, {
      note
      if doc.logo != none { block(below: 0.9em, fw-logo(doc)) }
      if doc.title != none { block(below: 0.35em, text(size: 2.3em, doc.title)) }
      if doc.subtitle != none { block(below: 1em, text(size: 1.4em, style: "italic", doc.subtitle)) }
      if doc.info.len() > 0 { text(size: 1.05em, style: "italic", fw-meta-line(doc)) }
    })
    if doc.summary != none { block(below: 1.6em, emph(doc.summary)) }
  })
  body
  [#metadata(none)<fw-margin-end>]
  fw-margin-rest(doc)
}

// A footnote as a numbered sidenote.
#let fw-note(body) = {
  counter("fw-note").step()
  context {
    let number = counter("fw-note").get().first()
    super(str(number))
    fw-margin(body, number: number)
  }
}

// The contents, in the margin.
#let fw-toc() = context {
  let doc = fw-settings.get()
  fw-margin({
    block(below: 0.6em, align(right, smallcaps(lower(doc.strings.contents))))
    outline(title: none, depth: doc.toc-depth, indent: auto)
  })
}

// An alert: its kind in small capitals before the text, beside a thin rule.
#let fw-alert(kind, body) = block(width: 100%, inset: (left: 0.9em, y: 0.1em), stroke: (left: 0.5pt + luma(30)), {
  smallcaps(lower(fw-string(kind)))
  [. ]
  body
})

// A quotation: italic, indented.
#let fw-quote(body) = pad(left: 1.5em, emph(body))

// A booktabs table with italic headers.
#let fw-table(columns, header-rows, header, ..cells) = {
  show table.cell: it => if it.y < header-rows { emph(it) } else { it }
  table(
    columns: columns,
    stroke: none,
    inset: (x: 6pt, y: 4pt),
    table.hline(y: 0, stroke: 1pt),
    ..if header.len() > 0 { (table.header(..header),) },
    table.hline(y: header-rows, stroke: 0.5pt),
    ..cells,
    table.hline(stroke: 1pt),
  )
}

// A figure: the picture in the text column, its caption in the margin.
#let fw-figure(path, width: 1pt, height: 1pt, alt: none) = block(width: 100%, above: 1.2em, below: 1.2em, {
  if alt != none and alt != "" { fw-margin(emph(alt)) }
  fw-image(path, width: width, height: height, alt: alt)
})

// A diagram: across the text column and the margin.
#let fw-diagram(path, width: 1pt, height: 1pt, alt: none) = block(
  width: 100% + fw-right - 1cm,
  above: 1.2em,
  below: 1.2em,
  align(center, fw-image(path, width: width, height: height, alt: alt)),
)
