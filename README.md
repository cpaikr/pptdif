# pptdif

`pptdif` compares two PowerPoint presentations (`.pptx`, `.pptm`) and
reports what changed: slides, text, shapes, and formatting. Slides are
matched by content, so an inserted or reordered slide is one change, not
every slide after it. Agents read its JSON; people will read its
side-by-side HTML report. It needs no PowerPoint.

**Status:** milestones M0 to M5 are done; v0.0.18 is the latest release.
`inspect`, `text`, and `compare` (JSON, text, and a self-contained HTML
report) cover slides, shapes, text, notes, geometry, formatting (inherited
through layouts, masters, and themes, and checked against PowerPoint),
tables, pictures, charts, comments, sections, layouts, masters, and themes.
The [`pptdif` agent skill](skills/pptdif/SKILL.md) teaches agents to drive
the CLI. See [PLAN.md](PLAN.md).

## Commands

- `pptdif inspect DECK` shows the slide size, each slide's id, visibility,
  layout, and section, and counts of shapes, groups, placeholders,
  pictures, tables, charts, notes, and comments, plus sections and the
  masters with their layouts. It prints no slide text.
- `pptdif text DECK [--slide N]` lists every shape's paragraphs (with
  outline level) and the speaker notes, and says which slides are hidden. In
  JSON, a table also has `table`
  (`rows` of cells, each with its `text`, `paragraphs`, `span` as
  `[columns, rows]`, and whether it is `merged` into a neighbour) and a
  chart `chart` (its `title` and each series' `name`, `formatCode`, and
  `points` of `category` and `value`, with `hidden` on a series that is
  filtered out). `formatCode` is the number format
  saved with the values, on a point only where it has its own; an axis or
  data label may show another.
- `pptdif compare BASE OTHER [--slide N] [--kind KIND,...] [--limit N]
  [--all] [--tolerance PT] [--align content|position]` reports what
  changed.
  Slides pair by title and text. A further pass checks unmatched
  slides for distinctive phrases, table labels and numbered dividers.
  Review these inferred pairs in context, especially when a slide split
  or merged. JSON marks them with `inferred: true`, the text listing with
  `inferred slide pair` and HTML with `[추정 매칭]`. They count as paired
  slides. Use `--align position` to bypass content alignment.
  On related slides, `related` lists nearby pair ids to review for
  possible merges or splits. These links never consume a slide.
  Each `tablePairs` entry identifies both shapes, whether the table link
  was inferred, and the number of cell positions compared. `comparedCells`
  includes headers, blanks and unchanged cells. `interiorCells` excludes
  the first row and first column on either side. Neither count measures
  changed numbers. HTML shows coverage separately from changes.
  `replaced: true` (`(replaced)` in text) marks a table none of whose data
  cells correspond while each side has rows or columns the other lacks. HTML
  shows it as one difference (전체 교체); JSON and text still list its rows
  and columns.
  Shapes pair by
  placeholder, id, name, and content (a replaced table by its labels);
  paragraphs align, so a new bullet is one change. Each change has a stable id and both sides' slide, shape,
  paragraph, and text. Fields (slide numbers, dates) compare by kind, so
  renumbered footers are not changes. Beyond text it reports geometry
  (beyond a tolerance, half a point by default), formatting (of the text both
  sides say, and a shape's outline, fill, line, effects, shape style, and
  text box), links, alternative text, z-order and grouping, tables (columns
  and rows aligned, then cells; a cell's fill, borders, and margins and the
  formatting of its text are `format` changes located at the cell; a table's
  style, style options, and background are one change on the table), pictures
  by image content, charts (series and figures as last drawn, axes, labels,
  legend, looks, and whether the workbook behind them is the same), comments with their authors and
  replies, a slide's background, transition, and animations, and the deck's
  size, sections, and custom shows. A SmartArt compares as the text of its
  boxes, its layout, style, and colours, and what was done to a box by hand.
  Embedded objects, media, ink, and macros are compared by their content and
  listed as different, not by what differs in them. Whatever else differs is
  listed under the file format's own name for it;
  [comparing.md](skills/pptdif/references/comparing.md#what-doesnt-count)
  says what doesn't count. Formatting and
  geometry show the values in effect, inherited through the layout,
  master, theme, and default style; a slide reports them only where it
  writes something different, and a changed layout, master, or theme is
  one change under `objects`. A slide that moves to another layout reports
  what it now inherits as well. What a table style gives each cell is not
  resolved (see [TODO.md](TODO.md)).
  `--format html -o FILE` writes a self-contained report: each slide pair
  side by side with every difference drawn on both slides (shapes, changed
  words, table cells), `j` and `k` to step through them (with Shift, from
  changed slide to changed slide), the old and new values on hover (a
  long text once, with its changes in place), kept open by a click for
  selecting or copying them (`c` copies them all, with the slide's number),
  and a search (`/`) of both
  decks' text. It opens on the changed slides alone (all slides when none
  changed); the 변경된 슬라이드만 switch (`o`) lists the unchanged ones too.
  Formatting, position, and size changes start hidden unless they are all
  that changed; the 서식 변경 표시 switch (`f`) shows them. A slide's layout
  or a shape's name, changed alone, counts as formatting here. The 변경 표시 switch
  (`h`) takes every mark off the slides, and stepping and copying with them, without
  changing which slides are listed. PowerPoint (Windows) renders the
  changed slides, which takes about a minute. Table highlights use the
  positions and row and column sizes PowerPoint reports after rendering.
  Grouped tables and tables without matching measurements use the saved
  layout. With `--no-images`, or without PowerPoint, slides are drawn
  schematically, and so is a single slide that PowerPoint gives no image of. The
  report never replaces a compared deck, and another file only with `--force`. That
  file stays as it was where the report can't be written, unless pptdif is ended
  in the very moment of writing. The folder has to exist.

- `pptdif version [--check]` prints the version, release target, and how
  pptdif was installed; with `--check`, how it compares with the latest
  published release.
- `pptdif upgrade [--check]` replaces a release archive's `pptdif.exe` with
  the latest release; `--check` only reports what it would do.

`inspect`, `text`, and `compare` accept `--format text`. Run
`pptdif <command> --help` for details.

| Path | Purpose |
|---|---|
| [crates/pptdif](crates/pptdif/) | The library: reader, model, alignment, and comparison |
| [crates/pptdif-cli](crates/pptdif-cli/) | The `pptdif` executable |
| [crates/pptdif-fixtures](crates/pptdif-fixtures/) | Synthetic test decks |
| [fixtures/powerpoint](fixtures/powerpoint/) | Decks PowerPoint saved, with invented content |
| [skills/pptdif](skills/pptdif/SKILL.md) | The agent skill: routing, [comparing](skills/pptdif/references/comparing.md), [installation](skills/pptdif/references/installation.md) |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Boundaries, invariants, and the process contract |
| [PLAN.md](PLAN.md) | Design decisions and milestones |
| [TODO.md](TODO.md) | Open items and facts still to verify |
| `fixtures/private/` | Git-ignored real decks for local checks only |

## Installing

Download the Windows archive from the
[releases](https://github.com/cpaikr/pptdif/releases), or build from
source on any platform; see
[installation](skills/pptdif/references/installation.md).

### Update checks

A successful `compare` that prints JSON asks GitHub for the latest release
when its cached answer is a day old (a failed request is retried after an
hour) and, when a newer one is known, adds an `advisories` list with an
`update_available` notice to the envelope; the result and exit status never
change. The request goes to `github.com` and its release asset host, says
nothing about the decks, and takes at most 1.5 seconds. The answer is cached
under the user cache directory (`%LOCALAPPDATA%\pptdif\cache` on Windows;
`PPTDIF_CACHE_DIR` overrides it). `pptdif version --check` asks directly and
says why when it cannot tell. Set `PPTDIF_NO_UPDATE_CHECK=1` to turn checks
off. Checks never install anything.

### Upgrading

`pptdif upgrade` installs the latest release over an executable extracted
from a release archive: it downloads this platform's archive, checks it
against the SHA-256 in the release manifest, runs the new executable to
confirm its version, and swaps it in. The replaced executable stays beside
it as `.pptdif-old-<pid>.exe` until the next upgrade removes it.
`pptdif upgrade --check` reports what an upgrade would do without
downloading the archive. A build from source fails with
`unmanaged_installation`; update it with cargo. See
[installation](skills/pptdif/references/installation.md#updating).

## Building

```bash
cargo build --release
```

The executable is `target/release/pptdif` (`pptdif.exe` on Windows).

## Output

Every command prints one JSON object to stdout,
`{ok, command, result, warnings, error, metadata}` (plus `advisories` when
a newer release is known), and exits 0 on success, 1 on failure, and 2 on an
invalid invocation. Help, `--version`, and `--format text` views are plain
text.

## Checks

```bash
python scripts/check.py
```

The reader parity check needs `python-pptx` (`pip install python-pptx`).
