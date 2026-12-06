#import "theme.typ": *

#show: fw-document.with((
  lang: "en",
  title: [Orbis Telemetry],
  subtitle: [Rollout plan],
  organization: [Acme],
  kind: [Memo],
  info: ((none, [To], [Platform group]), (none, [From], [Jane Doe]), (none, [Date], [20 November 2026 · Version 1\.2]), (none, [Subject], [Orbis Telemetry — Rollout plan]),),
  authors: ("Jane Doe",),
  date: [20 November 2026],
  version: [1\.2],
  summary: none,
  status: none,
  history: (),
  draft: false,
  accent: rgb("#b4441c"),
  paper: "a4",
  size: 10.00pt,
  numbering: false,
  cover: false,
  toc-depth: 2,
  header: none,
  footer: none,
  notice: [Internal use only],
  cover-note: [Prepared by #strong[Acme] for #emph[Orbis Telemetry]\.

See #link(<fw-h1>)[the scope]\.],
  strings: ("note": "Note", "tip": "Tip", "important": "Important", "warning": "Warning", "caution": "Caution", "contents": "Contents", "on-this-page": "On this page", "footnotes": "Footnotes", "back-to-text": "Back to the text", "abstract": "Abstract", "history": "Revision history", "version": "Version", "date": "Date", "author": "Author", "authors": "Authors", "status": "Status", "changes": "Changes", "memo": "Memo", "to": "To", "from": "From", "subject": "Subject", "specification": "Specification", "draft": "Draft", "figure": "Figure", "page": "Page", "of": "of", ),
  alert-colors: (note: rgb("#115DF2"), tip: rgb("#1a7f37"), important: rgb("#8250df"), warning: rgb("#9a6700"), caution: rgb("#cf222e"), ),
  code-colors: none,
  logo: none,
  fonts: (text: ("IBM Plex Sans",), headings: ("IBM Plex Sans",), code: ("IBM Plex Mono",), math: ("Libertinus Math",), ),
))

#heading(level: 1)[Scope]<fw-h1>

The pipeline stores device events\.#fw-note[A footnote\.]

#fw-closing[Questions\? #link("mailto:support@acme.example")[Ask us] or #raw("ops")\.]
