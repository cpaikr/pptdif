# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

The report's readers are the user and their colleagues: auditors and
valuers who check what changed between two saved revisions of a
PowerPoint deck (valuation reports, board packs, client presentations)
before review or sign-off. They open the report on a desktop browser
with a keyboard and mouse. Agents read pptdif's JSON instead; the HTML
report is for people.

## Product Purpose

`pptdif compare A B --format html -o report.html` writes one
self-contained file that shows every slide pair side by side, with what
changed marked, so a reviewer can confirm each change without opening
PowerPoint or redoing the comparison by eye. Success is that a reviewer
finds every changed figure, word, and shape, reads both values, and is
sure nothing was missed.

## Positioning

Slides are paired by content, not by position, so an inserted or
reordered slide is one change rather than every slide after it; shapes
and table cells pair within each slide. The report draws exactly the
pairing and changes the JSON reports; it never pairs anything again.

## Operating Context

- Revisions of client and audit decks, often Korean, often dense with
  tables of figures (units such as 백만원), footnotes, and section
  headers.
- The report is opened locally from disk (`file://`) in a desktop
  browser, used internally, and not sent to clients.
- PowerPoint renders changed slides as images by default; with
  `--no-images` or without PowerPoint, slides are drawn schematically from
  shape geometry and text.

## Capabilities and Constraints

- One HTML file with inline styles, script, and images; it fetches
  nothing and must work offline.
- Report labels are in Korean; slide content is shown as written.
- The JSON process contract is unchanged by report work.
- The report reads only what the comparison produced: slides, shapes,
  text paragraphs, table cells, pictures, charts, notes, comments,
  geometry, formatting, and layout, master, and theme changes.
- Real decks are confidential: never committed, quoted, or uploaded.

## Evidence on Hand

- Synthetic decks from `crates/pptdif-fixtures` and the invented
  PowerPoint-saved deck in `fixtures/powerpoint/`.
- Local real revision pairs for manual checks only.

## Product Principles

1. Every difference is findable: none is hidden behind a scroll,
   collapse, or truncation without a way to reach it.
2. Both values side by side, in place: a change reads where it sits on
   the slide.
3. Faithful, not decorative: the report shows what the comparison found
   and nothing it did not.
4. Keyboard first for review: stepping through changes is fast and
   always shows where you are.

## Accessibility & Inclusion

Desktop-first; keyboard navigation and visible focus are required.
Changes must not be conveyed by colour alone.
