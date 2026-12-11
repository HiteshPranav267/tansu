// Tansu export template: two print styles on light paper.
//   blueprint  drawing frame, blue ink, title block like an engineering sheet
//   clean      minimal print, black ink, a thin red rule
// main.typ (written by the app) does:
//   #import "tansu.typ": *
//   #show: tansu.with(title: "...", style: "clean", ...)

#let red = rgb("#BC002D")
#let green = rgb("#3E7D5A")
#let amber = rgb("#B7791F")
#let muted = rgb("#6E6862")
#let hair = rgb("#D9D2C9")
#let blue = rgb("#1F3A5F")
#let soft = rgb("#F6F3EE")

#let sans = ("IBM Plex Sans", "Segoe UI", "Arial", "Libertinus Serif")
#let mono = ("JetBrains Mono", "Cascadia Mono", "Consolas", "DejaVu Sans Mono")

#let tansu-style = state("tansu-style", "clean")

#let label-text(body, fill: muted) = text(font: mono, size: 6.5pt, fill: fill, tracking: 0.1em, upper(body))

// `> [!def] Title` callouts, with the designator tab (DEF-1, TRAP-2, ...).
#let callout(kind, tag, title, body) = context {
  let ink = if tansu-style.get() == "blueprint" { blue } else { black }
  let col = if kind == "trap" { red } else if kind == "result" { green } else if kind == "todo" { amber } else { ink }
  block(
    width: 100%,
    breakable: true,
    stroke: (left: 1.5pt + col, rest: 0.5pt + hair),
    inset: (x: 10pt, y: 8pt),
    above: 1em,
    below: 1em,
  )[
    #text(font: mono, size: 7pt, fill: col, tracking: 0.08em, weight: "bold", tag)
    #if title != none { h(6pt); strong(title) }
    #v(0.2em)
    #body
  ]
}

// Code cells: the source, then its outputs.
#let code-cell(lang, body) = block(width: 100%, above: 1em, below: 0.6em)[
  #if lang != "" { place(top + right, dx: -4pt, dy: 3pt, label-text(lang)) }
  #body
]
#let cell-output(body) = block(
  width: 100%,
  stroke: (left: 0.5pt + hair),
  inset: (left: 8pt, y: 2pt),
  above: 0.4em,
  below: 1em,
  body,
)

// Q / A flashcards written inline.
#let flashcard(q, a) = block(width: 100%, stroke: 0.5pt + hair, inset: 8pt, breakable: false)[
  #grid(columns: (auto, 1fr), column-gutter: 8pt, row-gutter: 6pt,
    label-text("Q", fill: red), q,
    label-text("A"), a)
]

#let notebook-break(title, workspace) = {
  pagebreak(weak: true)
  label-text(workspace)
  v(-0.4em)
  heading(level: 1, outlined: true, title)
}

// The drawing frame of the Blueprint style, drawn behind each page.
#let frame = {
  place(top + left, dx: 10mm, dy: 10mm,
    rect(width: 100% - 20mm, height: 100% - 20mm, stroke: 0.8pt + blue))
  place(top + left, dx: 12mm, dy: 12mm,
    rect(width: 100% - 24mm, height: 100% - 24mm, stroke: 0.3pt + blue.lighten(40%)))
}

// The title block: what an engineering drawing has in its corner.
#let title-block(title, subtitle, workspace, date, revision, kind, style) = {
  let ink = if style == "blueprint" { blue } else { black }
  let cell(name, value) = [#label-text(name) \ #text(size: 9pt, fill: ink, value)]
  block(width: 100%, below: 1.6em)[
    #text(font: mono, size: 7pt, fill: red, tracking: 0.12em)[TANSU · #upper(kind)]
    #v(0.1em)
    #text(size: 22pt, weight: "semibold", fill: ink, title)
    #if subtitle != none { v(-0.6em); text(size: 11pt, fill: muted, subtitle) }
    #v(0.4em)
    #table(
      columns: (2fr, 1.4fr, 1fr, 0.6fr),
      stroke: 0.5pt + (if style == "blueprint" { blue } else { hair }),
      inset: 6pt,
      cell("Workspace", workspace),
      cell("Date", date),
      cell("Revision", revision),
      cell("Sheets", context counter(page).final().first()),
    )
    #if style == "clean" { line(length: 100%, stroke: 1pt + red) }
  ]
}

#let tansu(
  title: "",
  subtitle: none,
  workspace: "",
  date: "",
  revision: "",
  kind: "notebook",
  style: "clean",
  body,
) = {
  tansu-style.update(style)
  let blueprint = style == "blueprint"
  let ink = if blueprint { blue } else { rgb("#1C1C1C") }

  set document(title: title)
  set page(
    paper: "a4",
    margin: if blueprint { (x: 22mm, top: 22mm, bottom: 24mm) } else { (x: 24mm, top: 22mm, bottom: 22mm) },
    background: if blueprint { frame } else { none },
    footer: context {
      set text(font: mono, size: 6.5pt, fill: muted, tracking: 0.1em)
      upper(title)
      h(1fr)
      [SHEET #counter(page).display() / #counter(page).final().first()]
    },
  )
  set text(font: sans, size: 10pt, fill: ink, lang: "en")
  set par(leading: 0.7em, spacing: 1.1em)
  set list(indent: 0.6em)
  set enum(indent: 0.6em)

  show heading: set text(fill: ink, weight: "semibold")
  show heading.where(level: 1): set text(size: 15pt)
  show heading.where(level: 2): set text(size: 12.5pt)
  show heading.where(level: 3): set text(size: 11pt)
  show heading: set block(above: 1.4em, below: 0.7em)

  set math.equation(numbering: "(1)")
  show math.equation: set text(fill: ink)

  set figure(supplement: [FIG])
  set figure.caption(separator: [ — ])
  show figure.caption: set text(font: mono, size: 7.5pt, fill: muted, tracking: 0.06em)
  show figure: set block(above: 1.2em, below: 1.2em)

  show raw: set text(font: mono, size: 8.5pt)
  show raw.where(block: true): it => block(
    width: 100%,
    fill: soft,
    stroke: 0.5pt + hair,
    inset: 8pt,
    radius: 1pt,
    it,
  )

  show link: set text(fill: red)
  show ref: set text(fill: red)

  title-block(title, subtitle, workspace, date, revision, kind, style)

  // Tables in the notes (after the title block, which is a table too).
  set table(stroke: 0.5pt + hair, inset: 5pt)
  show table.cell.where(y: 0): set text(weight: "semibold")
  body
}
