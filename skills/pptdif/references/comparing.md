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
   (`<base>-vs-<other>.html`) beside them unless the user says otherwise,
   in a folder that exists;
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
   `--no-images` for a quick schematic report. It gives up by itself after four
   minutes and five seconds for each slide, and a second report waits for the
   first, so give it that time rather than end it. Without PowerPoint the report
   is schematic and carries an `images_unavailable` warning, which says why, and
   names the slides where PowerPoint drew only some. Where it says that PowerPoint
   was busy, have the user close the dialog that is open there and run the command
   again. `copy_left_behind` names a folder with copies of both decks that could
   not be removed: the next report with images does that, or have the user close
   PowerPoint and delete it.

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
| `slide` | a slide added, removed, or moved, or its visibility, layout, `background`, `transition`, `animations`, `colorMap`, `masterShapes` (whether the master's logo and the like show), or ActiveX controls (state, picture, place, and name) changed |
| `shape` | a shape added or removed, or its kind, name, visibility, z-order, group, `altText`, `link`, or `hoverLink` changed, or what it embeds: an `object` (a workbook, with the picture it shows as `object.preview`), `media`, or `ink`; which layout a SmartArt has (`diagram.layout`); also where a zoom leads |
| `text` | a paragraph of a shape's text changed, added, removed, or moved, or a `link` on it, in the boxes of a SmartArt too; `fields` where a number or date that was typed is now filled in by PowerPoint, or the other way round |
| `notes` | a paragraph of the speaker notes |
| `geometry` | position, size (points), rotation, or flip changed beyond `--tolerance`; on a table, its `columnWidths` and `rowHeights` |
| `format` | formatting of text that both sides say, and of words that gave way to others (bold, size, font, colour, alignment, bullets, spacing), in a table cell too; a shape's `outline`, `adjustments`, `fill`, `line`, `effects`, 3-D (`scene3d`, `sp3d`), and `textBox` (margins, anchoring, columns, direction); a table cell's fill, borders, margins, and anchoring (a change in a cell carries its `row` and `column`); another style from the shape gallery shows as `lineStyle`, `fillStyle`, `effectStyle`, and `fontStyle`; how a chart looks: its colours, lines, fonts, layout, gridlines, and markers, on the chart or on the series that the change names; a SmartArt's `diagram.style`, `diagram.colors`, and direction (`diagram.dir`), and what was done to one box by hand (`box.…`), on a text in that box |
| `table` | a table's row or column added, removed, or moved, a cell's text, merge state, or `span` (how many columns and rows it covers); on the table itself, its style (by name), style options (`firstRow`, `bandRow`, ...), or background `fill` |
| `picture` | a picture's `image` (compared by content), crop, recolouring, or transparency |
| `chart` | what one reads off a chart as it was last drawn: its `kinds`, `title`, axes (`valueAxis.max`, `categoryAxis.title`), stacking (`grouping`), `direction`, `legend`, data `labels`, and number formats, the `workbook` behind it, and shapes drawn on it (`drawing[1].text`). A series, which the change names as its text, is added, removed, renamed, or reordered, or differs in `values`, `secondaryAxis`, `hidden` (filtered out), `labels`, `trendline`, or `errorBars`. One that only one side has carries its `values`, and what else sets it apart from the others (`kind`, `categories`, `secondaryAxis`). `categories` are one change where all series share them. `point[3]` is the third of the figures, and `plot[2]` the second plot of a combined chart |
| `comment` | a comment added, removed, or edited, or its author, replies, or `resolved` |

Deck-level changes are under `objects`, not slides: `deck` (`slideSize`,
`firstSlideNumber`, `direction`, `embeddedFonts`, `customShows`, `macros`,
`passwordToModify`, and the `tableStyles` in use), `section` (renamed, added,
removed, or holding other slides), `layout` and `master` (their background and
other settings, an entry `placeholder` or `shape` for each shape that differs,
text styles, and the `defaultTextStyle`), and `theme` (fonts, also by script as
in `majorFont.Hang` for Korean, colours, and the line, fill, and effect styles).

A property pptdif has a plain name for carries it. The rest keep the names of
the file format as a path, such as `scene3d.camera.prst`; describe those to the
user in their words. `null` means that this side says nothing of the kind. A
file inside the deck reads as its kind or name, its size unless it is XML, and
the start of a hash (`xlsx, 12,288 bytes, 5f3a90c1`): it tells that the content
differs, not what in it does. To find that out, have the user save the two files from
PowerPoint and compare them.

## What doesn't count

`compare` lists whatever differs, except this. When the user asks about one of
these, say that pptdif does not report it.

- **Ids and notes PowerPoint keeps for itself**: ids of shapes, slides, layouts,
  and comments, and how it saved the file.
- **Language and proofing**: the language text is marked with, and spelling marks.
- **Blank text**: a blank line added or removed, and how blank text and the end
  of a paragraph are formatted, apart from underline, strikethrough, and
  highlight. A blank line that has one of these, to sign on for example, counts
  like a line with text.
- **The formatting of words that only one side has**: there is nothing to compare
  it with. Where words gave way to others, a property compares if each side's
  words agree on it among themselves.
- **What PowerPoint works out**: how far it shrank text to fit its box, and the
  number or date a field shows.
- **What matters only while editing**: locks on shapes, guides, tags of add-ins,
  and what a fill, line, or effect that is off would look like.
- **What nothing uses yet**: a list level without text, settings for shapes
  drawn later, and a table style that no table of both decks uses.
- **How a font is described** beyond its name, the data of an embedded font, and
  the names of colour, font, and effect schemes, whose content compares.
- **When and where a comment was made**: its date and the place of its marker,
  and any formatting in it.
- **What a chart keeps for itself**: the numbers its axes and series go by, which
  cells of its workbook the figures come from, the language it was made in, how it
  prints, and the style and colour files that the chart gallery put beside it. What
  these gave the chart is written in the chart, and compares.
- **What another kind of chart doesn't have**: where bars became a line, `kinds`
  says so, and nothing says that there are no gaps between bars any more. What both
  kinds can have compares: a title, the highest value of an axis.
- **What a SmartArt keeps for itself**: the numbers its boxes go by, the "[Text]"
  that an empty one shows while editing, and the drawing PowerPoint made of it. Its
  layout, style, and colours compare by their names. Where somebody made a layout of
  their own and changed it under the same name, pptdif doesn't notice.
- **What isn't on a slide**: how speaker notes are formatted, pictures and shapes
  on a notes page, how notes pages and handouts look otherwise, document
  properties, how the show runs, view and print settings, how a shape prints in
  black and white, the record of who edited what, where a slide library has a
  slide's original, and data that add-ins and other programs stored in the file.
- **What the file holds twice**: a simpler version of newer content, kept for
  older versions of PowerPoint, and the drawings PowerPoint 2007 used for it. The
  picture that an embedded object or a control shows compares (image, crop, fill,
  and outline), and where only PowerPoint 2007's drawing has it, its image does.
- **The same value written another way**: a default, or what the layout gives
  anyway, written down on one side. This holds for the defaults that the deck or
  the standard for the file format gives. PowerPoint's own are listed where one
  side writes them down, though nothing looks different: how round a rounded
  rectangle starts out (`adjustments: null => "adj=16667"`), the width of a line
  that names none (`w=9525`), and a gradient's `flip=none`, for example.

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
- Chart values are what the chart last drew. `workbook` says that the workbook
  behind the chart is another file. That follows from any edit in it, of cells
  the chart doesn't show too, and from a program writing the deck again. When
  its figures matter, the user can compare the two workbooks with xldif.
- `labels.shows` lists what data labels show (`value, percent`), or `nothing`.
  `labels.unset` lists what the file leaves open, which programs read
  differently.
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
- A SmartArt reads like its text pane: its boxes in order, and one below another a
  `level` deeper. An empty box is a paragraph with the text `""`. Moving, resizing, or
  colouring a box by hand shows (`box.node.custScaleX`, `box.fill`), once for each box
  and on the first text in it that both sides have. `box.fromParent` is the connector
  that leads into the box, and `box.toNext` the one to the next. `box.withPrevious`
  says that a text shares its box with the one before it: `null => "1"` where two boxes
  became one, `"1" => null` where one was split. What follows from another layout,
  style, or number of boxes isn't listed.
- Embedded objects, media, ink, and macros are listed as different
  without what differs in them; say so when it matters. A `not_compared`
  warning on a comparison names a file inside a deck that could not be read,
  so it may differ without a change being listed.
- Versions up to 0.0.18 list much less: no background, transition, link,
  alternative text, effect, or column width, and nothing of what their
  `not_compared` warning names. With one of these, don't tell the user that
  nothing else changed.
