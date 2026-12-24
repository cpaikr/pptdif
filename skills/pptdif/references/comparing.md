# Comparing presentations

## Run the comparison

Start broad, then narrow:

1. `pptdif compare BASE OTHER --format text` for an overview: the header
   line counts changed, removed, added, and moved slides, then each change
   is one line with its id, kind, status, where it is in each deck, and the
   wording or properties on each side; deck-level changes, an `omitted`
   line when `--limit` cut something, and `warning` lines come last. Slide
   titles are in the JSON (`slides[].base.title`, `slides[].other.title`).
2. `pptdif compare BASE OTHER --slide N --kind text,notes` (JSON) to work
   with one slide's wording. `--limit 0` lists everything; the default lists
   500 changes and `omitted` counts the rest by slide pair and kind.
3. `pptdif text OTHER --slide M --format text` to read a slide's full
   text, including table rows (`cell | cell`) and chart series
   (`name: category value, ...`), for the context of a change. `--slide`
   on `compare` keeps a pair when either side is slide N, so take M from
   the pair's `other.index` (and use `base.index` with `text BASE`).
4. `pptdif compare BASE OTHER --format html -o REPORT.html` when a person
   will review the result. Name it after the decks
   (`<base>-vs-<other>.html`) beside them unless the user says otherwise;
   if that file exists, pick a new name rather than `--force` unless the
   user wants it replaced. The report shows what `--slide` and `--kind`
   select, every such change whatever `--limit` says, and never replaces a
   compared deck. It opens on the changed slides alone; the
   변경된 슬라이드만 switch (O) shows the unchanged ones, and formatting,
   position, and size changes start hidden, unless they are all that
   changed, until 서식 변경 표시 (F) is on. There a slide's layout or a
   shape's name, changed alone, counts as formatting, though its `kind` in
   the JSON stays `slide` or `shape`. Turning 변경 표시 (H) off shows
   the same slides without any marks. Clicking a difference keeps its
   description open, to select from or copy (C copies all of it, with the
   slide's number).
   On Windows with PowerPoint installed it draws the changed
   slides as PowerPoint renders them, which takes about a minute; add
   `--no-images` for a quick schematic report. Without PowerPoint the report
   is schematic and carries an `images_unavailable` warning.

`--tolerance PT` (default 0.5) ignores smaller nudges of position and size.
`--align position` pairs slide n with slide n when the user explicitly wants
that instead of matching by content.

## Read a change

Each slide pair has an `id` (`p3`), a `status` (`same`, `changed`,
`onlyBase`, `onlyOther`, `moved`; a moved slide may also carry edits), and
the slide's index, id, and title on each side. `moved` marks the fewest
slides that, taken out, leave the rest in order: when one slide moves up,
the slides it passed shift by one position but are not marked moved. Say a
slide's position in each deck when it differs, whether or not it is marked
moved. Each change has a stable
`id` (`p3:text:s3.2:s3.2` = pair 3, shape id 3 paragraph 2 on both sides), a
`kind`, a `status`, `base` and `other` sides naming the slide, shape (`id`,
`name`, `placeholder`), paragraph or table cell, and text, and often
`properties` (each with `base` and `other`). A paragraph whose text changed
may carry `marks`: the changed parts of each side's text as UTF-16 ranges.
One that moved may have changed too, so read both texts.

| kind | meaning |
|---|---|
| `slide` | a slide added, removed, or moved, or its visibility or layout changed |
| `shape` | a shape added or removed, or its kind, name, visibility, z-order, or group changed |
| `text` | a paragraph of a shape's text changed, added, removed, or moved |
| `notes` | a paragraph of the speaker notes |
| `geometry` | position, size (points), rotation, or flip changed beyond `--tolerance` |
| `format` | formatting of unchanged text (bold, size, font, colour, alignment, bullets, spacing), in a table cell too, or a shape's outline, fill, or line, or a table cell's own fill (a change in a cell carries its `row` and `column`); another style from the shape gallery shows as `lineStyle`, `fillStyle`, `effectStyle`, and `fontStyle` |
| `table` | a table's row or column added, removed, or moved, a cell's text or merge state; on the table itself, its style (by name), style options (`firstRow`, `bandRow`, ...), or background `fill` |
| `picture` | a picture's image (compared by content) or crop |
| `chart` | a chart's kinds or title, or a series added, removed, reordered, or its categories or values (as the chart last drew them) |
| `comment` | a comment added, removed, or edited, or its author or replies |

Deck-level changes are under `objects`, not slides: `section` (renamed,
added, removed, or holding other slides), `layout` and `master`
(placeholders, text styles, decorations such as a logo, and the
`defaultTextStyle`), and `theme` (fonts, colours).

## Judge a change

- Formatting and geometry show the values in effect, but a slide reports
  them only where what the slide itself writes differs. A change to a
  layout, master, or theme is reported once under `objects`, not on every
  slide; tell the user it affects the slides using that layout or master
  that do not set the changed property themselves.
- A slide moved to a layout of another name reports what it now inherits
  (positions, sizes) as well as the layout change.
- Slide numbers and dates in fields compare by kind, so renumbered footers
  are not changes.
- Chart values are what the chart last drew; the chart's own workbook is not
  compared. When the figures behind a chart matter, the user can compare
  that workbook with xldif.
- Pairing is by content: two slides that share a title and most text pair
  even when one was rewritten. When a pairing looks wrong, compare with
  `--align position` or read both slides with `pptdif text`.
- Versions after 0.0.12 flag extra rewrite pairs as `inferred: true`
  (`inferred slide pair` in text and `[추정 매칭]` in HTML). Check the
  content on both sides before treating them as direct replacements.
  A slide can cover parts of several earlier slides. Similar scores for
  competing candidates can leave a removal and an addition separate.
- A table deleted and pasted again with new figures still pairs, and its
  cells are compared, when its row names and first-row headings mostly
  match. Versions after 0.0.12 can also recover tables by overlapping
  row names and stable identifiers. A table left separate is listed as
  a removed or added shape.
- Where present, `related` gives pair ids for possible split or merged
  content. Look up those pairs in the full listing. Treat these as
  suggestions only.
- Check `tablePairs` for coverage before reporting cell differences.
  On inferred slides or inferred tables the tool compares only intersections
  of unambiguous rows and columns. `comparedCells` counts cell positions,
  including unchanged cells and headings. `interiorCells` excludes either
  side's first row and column. A zero can mean only labels were aligned.
  Versions after 0.0.13 set `replaced: true` when no data cells
  correspond and each side has rows or columns the other lacks. Describe
  such a table as replaced, reading both versions, rather than listing its
  rows as edits; the HTML report shows it as one difference.
  Inspect unmatched rows and columns with `text`. Keep original units and
  reporting periods when quoting changes.
- `not_compared` content (SmartArt, embedded objects, media, ink,
  animations) can change without a change being listed; say so when it is
  present and matters.
