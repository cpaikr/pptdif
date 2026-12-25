# Architecture

`pptdif` is one Rust implementation of PowerPoint presentation reading and
comparison, shipped as a standalone executable. [README.md](README.md) owns
commands and building; [PLAN.md](PLAN.md) owns the design decisions and
milestones. This file describes what exists now and the boundaries new code
must respect.

## Boundaries

```text
skills/pptdif ──(pptdif …; JSON on stdout)──► crates/pptdif-cli ──► crates/pptdif ──► dif-core
  routing, judgment                             commands, PowerPoint deck rules        package, XML, alignment
                                                       │
                                                       └──► dif-cli
                                                            process contract, release check, upgrade
```

- `dif-core` and `dif-cli` are what pptdif shares with `xldif` and `docdif`.
  They live in [xldif's repository](https://github.com/cpaikr/xldif/tree/main/crates)
  and are taken at the commit [Cargo.toml](Cargo.toml) names. They know no
  presentation: pptdif gives them the words for messages (`package::Format`,
  `App`). `dif-core` holds:
  - `package`: the bounded ZIP archive, member lookup, content types, and
    relationships;
  - `xml`: a pull parser with local names, resolved references, and a depth
    cap, for parts with the one root element the reader asks for;
  - `align`: sequence alignment (anchors on unique content, similarity in
    the gaps, and items that moved, whether or not their content changed),
    here for slides, paragraphs, and table rows and columns;
  - `textdiff`: which words of two texts differ;
  - `error`: stable error categories.

  `dif-cli` holds what a command line does around its commands:
  - `main`: runs a tool's command line (`Tool`) to one document and an exit
    status, also when it panics;
  - `Output` and `Failure`: the JSON envelope, written straight from the
    result's own types;
  - `release_check`: whether a newer release is published, and its cache;
  - `upgrade`: replaces a release archive's executable with the latest
    release's.
- [`crates/pptdif`](crates/pptdif/src/lib.rs) owns every presentation rule
  and has no process I/O:
  - [reader.rs](crates/pptdif/src/reader.rs): `presentation.xml`, masters,
    layouts, and each slide's shape tree, notes, and comments, into the
    model. [reader/chart.rs](crates/pptdif/src/reader/chart.rs) reads a chart
    of the older or the newer kind (`c:chartSpace`, `cx:chartSpace`): its
    kinds, title, and series, and everything else by path, on the chart, the plot,
    or the series, apart by whether it changes what one reads off the chart or only
    its looks.
    [reader/diagram.rs](crates/pptdif/src/reader/diagram.rs) reads a SmartArt
    (`dgm:dataModel`): its boxes, in the order of its connections, as the
    paragraphs of the shape, each with the box it is in and what is said of it;
  - [node.rs](crates/pptdif/src/node.rs): an element read whole, the one
    function that files what the reader has no field for by its path and
    value, the list of what in it doesn't count, and what attributes say
    where they are left out;
  - [animation.rs](crates/pptdif/src/animation.rs): a slide's timeline as a
    list of effects, each with the shape it is on;
  - [model.rs](crates/pptdif/src/model.rs): the immutable presentation
    model;
  - [views.rs](crates/pptdif/src/views.rs): the `inspect` and `text`
    results;
  - [html.rs](crates/pptdif/src/html.rs): the self-contained HTML report,
    drawn from a comparison and the two decks, with optional slide images;
    its stylesheet and script are [html/report.css](crates/pptdif/src/html/report.css)
    and [html/report.js](crates/pptdif/src/html/report.js), inlined at
    build time, and [html/number.rs](crates/pptdif/src/html/number.rs)
    gives the difference between two texts that are each one number;
  - [inherit.rs](crates/pptdif/src/inherit.rs): each slide shape's
    effective geometry, fill, line, text box, and text formatting, through
    the layout placeholder, the master placeholder and text styles, the
    default style, theme fonts, and last what holds where none of them says
    anything;
  - [diff.rs](crates/pptdif/src/diff.rs): the comparison: slide pairing
    (alignment, order-free pairing, then a bounded pass for rewrites in
    [diff/rewrite.rs](crates/pptdif/src/diff/rewrite.rs)), shape pairing,
    rebuilt table signatures in [diff/grid.rs](crates/pptdif/src/diff/grid.rs),
    conservative row and column matching for inferred slides or tables in
    [diff/axes.rs](crates/pptdif/src/diff/axes.rs),
    paragraph changes, ids, and the `compare` listing, over
    [diff/objects.rs](crates/pptdif/src/diff/objects.rs) (geometry, looks,
    pictures, tables, z-order and groups, comments),
    [diff/charts.rs](crates/pptdif/src/diff/charts.rs) (the plots and series of two
    charts paired, and what another kind of chart can't have left out),
    [diff/text.rs](crates/pptdif/src/diff/text.rs) (links on text, and the
    formatting of what two paragraphs both say and of words that gave way to
    others),
    [diff/deck.rs](crates/pptdif/src/diff/deck.rs) (the deck's settings,
    sections, layouts, masters, themes), and
    [diff/values.rs](crates/pptdif/src/diff/values.rs) (two sets of
    properties, and what a value that names a slide or a shape means).
- The [`pptdif` skill](skills/pptdif/SKILL.md) never reads decks itself:
  it chooses commands, reads envelopes, and owns what to report.
- [`crates/pptdif-cli`](crates/pptdif-cli/src/main.rs) declares the command
  line (clap), runs one command, and gives its result to `dif-cli`, which
  writes the one stdout document. pptdif starts another program in two places
  only: PowerPoint, and in `upgrade` a downloaded executable, to confirm its
  version before it replaces this one.

  PowerPoint ([powerpoint.rs](crates/pptdif-cli/src/powerpoint.rs)) draws the
  HTML report's slides (unless `--no-images`): hidden and with macros off, it
  opens a copy of each deck read-only in one session and exports the changed
  slides as PNG into a scratch folder removed before the command returns. The
  time it gets grows with the number of slides. One pptdif at a time does this,
  since PowerPoint is one for all of them.

  What is left to undo in PowerPoint (the user's setting for macros, open copies,
  a PowerPoint to quit) stands in the scratch folder for as long as it is. What
  the script didn't get to, because its time ran out or a dialog held PowerPoint,
  a second script undoes by that, and where it can't either, or both were ended
  with pptdif, the next report does. It also ends a script that is still at work
  after its pptdif was ended; one that notices first clears up by itself. A
  warning names the scratch folder where a copy of a deck stays. PowerPoint is
  quit only where a script started it and it has no window and nothing open. A
  slide without an image is drawn schematically and named in a warning; the others
  keep theirs. After each export PowerPoint
  measures top-level tables in EMU. The HTML renderer matches these
  measurements by deck, slide and shape id and uses them only when the grid
  dimensions agree. The comparison and schematic views always use the saved
  presentation. PowerPoint draws; it never reads a deck for the comparison.

  pptdif reaches the network only through `dif-cli`, for GitHub release
  files: the cached, advisory update check, and the explicit self-replacement,
  which only a release archive build performs (PLAN.md, "Update checks" and
  "Upgrade"). The library never touches the network.
- [`crates/pptdif-fixtures`](crates/pptdif-fixtures/src/lib.rs) assembles
  synthetic decks from hand-written XML parts (and image and chart parts)
  for tests. No shipped crate depends on it.
- `cargo run -p pptdif --example dump -- DECK` prints the model, for
  checking the reader by eye.

## Invariants

- **No writes to inputs.** pptdif only reads presentations. A report
  written with `-o` never replaces a compared deck, even with `--force`. That
  it can't be written is said before a deck is read, where that can be told by
  then. A new report is written beside its place first, so a write that fails
  leaves no half of it. An old one is written over, not replaced, so it keeps its
  owner, its rights, and the links to it, and a write that fails puts back what was
  there. Only a run that is ended in the milliseconds of writing leaves a mixture
  of the two ([output.rs](crates/pptdif-cli/src/output.rs)).
- **One pairing.** The HTML report draws the slide pairs and changes the
  comparison made; it never pairs anything again, so it cannot disagree
  with the JSON. A table the comparison marks `replaced` is drawn as one
  difference standing for its row, column, and cell changes. It fetches nothing: styles, script, and slide images are
  inline.
- **Bounds.** File size, member count (before the list of members is read
  whole), each member's decompressed size (measured while reading), total
  decompressed size, relationships, XML depth, and the number of slides,
  shapes, and comments are capped (`Limits` in
  [reader.rs](crates/pptdif/src/reader.rs), which holds those of
  `dif-core`). Hostile input fails with `invalid_archive` instead of
  exhausting memory or the stack. Reading, comparing, and drawing a deck go
  one call deeper for each group in a group, so a command runs on a thread of
  its own with a stack that holds the deepest one
  ([main.rs](crates/pptdif-cli/src/main.rs)): Windows gives the main thread
  1 MB.
- **A damaged part is an error.** Each part is asked for its root element
  first. One that is empty, holds another kind of part, or goes on after
  its root fails with `invalid_xml`, and so do two relationships of one id;
  two members of one name that differ fail with `invalid_archive`. Read as
  far as it goes, such a deck would compare as one with less in it.
- **No difference goes unsaid.** What the reader has no field for it files by
  path and value (`node::rest`), and the comparison lists each path whose
  values differ. What may differ without a word is in two lists, by reason,
  and comparing.md gives users both in their words: `node::UNCOUNTED` for what
  is inside the parts the reader opens, and `UNREAD` in reader.rs for parts it
  doesn't open, by the kind of the relationship that leads to them. A kind that
  is neither there nor in `FOLLOWED`, the kinds the reader does know, compares as
  a file, whether the deck, a page, a chart, the drawing on one, or a SmartArt
  leads to it. Apart from these the reader skips only the five things that
  `UNCOUNTED`'s comment names, such as the rest of a markup-compatibility
  block, and what the package names beside the deck (document properties, a
  thumbnail).
  Nothing in the comparison drops a difference except what is on neither side
  to see: a line drawn on neither, blank text's formatting, a table style not
  in use. Files inside a deck (pictures, media, embedded objects) compare by a
  hash. `inspect` and `text` name in one `not_compared` warning what they don't
  show, and `compare` a file it could not read.
- **No property says the same on both sides.** Where two values that differ
  would read alike, the property says more, down to a hash.
- **References follow the pairing.** A link to a slide or a custom show, a zoom,
  a custom show's slides, and an effect on a shape hold what they name, not its
  number or id, so they are the same where the two are a pair.
- **Being there is filed apart from any value.** An element that says something
  by being there gets a mark that XML can't hold, so it never reads like one
  whose value is `1`.
- **A default written out is no difference.** An attribute that nothing else in
  the deck could give is dropped where it says what the standard says of leaving
  it out (`node::DEFAULTS`). One that a layout, a list style, or the theme may
  give gets its default last, after inheritance (inherit.rs), so that it counts
  where it overrides something. Lines compare as they are drawn, with what the
  theme's line gives in the colour of the shape's style, and one without a fill
  is no line. Defaults that neither
  the deck nor the standard gives, such as an outline's own adjustments, are
  listed.
- **A part that is named and missing is an error** where the reader would
  open it, like a damaged one. A missing picture, video, or embedded file is a
  difference: PowerPoint opens such a deck. What the reader doesn't open, such as
  the drawing of a SmartArt, is never asked for.
- **Equal properties are held once.** Runs, paragraphs, and shapes that say
  the same share one set (`Arc`, through a table kept while reading), so a run
  costs about 200 bytes.
- **A part is read once.** A few bytes are enough to name a part again, so what
  is worked out from one (a file's hash, a chart, SmartArt, a theme override, how
  a slide that links lead to is described) is kept for the next that names it,
  and what a run inherits for the next one that asks the same.
- **One shape per element.** A markup-compatibility block contributes its first
  choice that doesn't ask for VML or the Mac's own drawing (`v`, `ma`), or else
  its fallback. The rest, which repeats the content for other readers, is
  skipped. A shape element inside a non-group shape (an OLE frame's
  preview picture) is part of that shape.
- **No slide text in `inspect`.** Text appears only in commands that ask
  for it.
- **Swapped files mirror.** Slides, and each slide pair, are compared in a
  fixed orientation (by a content hash) and the result turned round when
  that is not the order given, so `A B` reports what `B A` does with the
  sides exchanged. Which of two crossing slide pairs counts as moved is
  settled in that orientation too.
- **Stable ids.** A change id is built from its slide pair and both sides'
  shape ids and paragraph numbers, never from list order, and no two
  changes share one.
- **Fields are not edits.** A field compares by its kind, not the text
  PowerPoint saved for it.
- **Inherited once.** Formatting and geometry compare as they take effect, but
  a slide reports them only where what the slide itself writes (its runs,
  paragraphs, list styles, fill, line, text box, and `xfrm`) differs; what
  changed in a layout, master, or theme is one change there, not one per slide.
  In a paragraph whose text changed, formatting compares over the characters
  its marks call the same, and between words that gave way to others, where
  each side's agree among themselves. A table's style is one change on the
  table, never one per cell: what the style gives each cell is not resolved.
- **Pictures by content.** An image compares by a hash of its bytes, so
  the same picture under another part name is no change.

## Process contract

Contract version 1 (`metadata.contract`), the same shape as `dsd` and
`xldif`:

- stdout carries exactly one newline-terminated document: the JSON envelope
  `{ok, command, result, warnings, error, metadata}`, or plain text for
  help, `--version`, and successful `--format text` views. Failures are
  always JSON. stderr stays empty.
- A success may carry `advisories`, a list of `{code, message, check}`
  notices about pptdif itself, apart from `result` and `warnings`. The key is
  omitted when there are none, and an advisory never changes `ok`, the
  result, or the exit status. The only one is `update_available`: a newer
  release is known. What went wrong with a check shows only in
  `pptdif version --check`, under `releaseCheck.problems`.
- A warning is `{code, message}`, with `deck` (`base` or `other`) where it is
  about one of two decks. The library says what happened as data;
  [warnings.rs](crates/pptdif-cli/src/warnings.rs) words it here, and the HTML
  report words it for its own readers. An error met while one of two decks is
  read names the deck.
- Exit 0 means `ok: true`; 1 is an execution failure with a stable
  `error.code` (`file_not_found`, `invalid_archive`, `unsupported_format`,
  `invalid_xml`, `invalid_argument`, `output_exists`, `io_error`, and
  `internal_error` for a panic, which is a bug; `upgrade` adds
  `unmanaged_installation`, `release_unavailable`, `release_invalid`,
  `release_incomplete`, `verification_failed`, `version_uncomparable`,
  `upgrade_in_progress`, `upgrade_failed`, and
  `upgrade_recovery_required`); 2 is an invalid invocation
  (`invalid_invocation`).
- Bare `pptdif` prints exactly `pptdif --help`.
- `metadata` is `{tool: "pptdif", version, contract}`.

## Verification

- [`crates/pptdif-cli/tests/cli.rs`](crates/pptdif-cli/tests/cli.rs) runs
  the executable as an external process and checks the process contract,
  with update checks off.
- [`powerpoint/tests.rs`](crates/pptdif-cli/src/powerpoint/tests.rs) draws
  reports with the real scripts, started and ended as for the user, against a
  stand-in for PowerPoint ([`fake.ps1`](crates/pptdif-cli/src/powerpoint/fake.ps1))
  that is busy, belongs to the user, fails at one slide, or is held by a dialog,
  while pptdif or its script is ended. That takes PowerShell, which Windows has,
  in CI too. Elsewhere these tests pass without a look unless `PPTDIF_POWERSHELL`
  names one.
- [`release_check.rs`](crates/pptdif-cli/tests/release_check.rs) and
  [`upgrade.rs`](crates/pptdif-cli/tests/upgrade.rs) beside it check what
  pptdif tells `dif-cli`: which commands look for a release, under which
  names and addresses, and that the files the release workflow packs are what
  released versions accept, with a local server in GitHub's place. Only debug
  builds take that server's address, or pose as another version or as an
  archive's executable (`PPTDIF_RELEASE_ORIGIN`, `PPTDIF_FIXTURE_…`).
  How checks and upgrades behave is tested in `dif-cli` itself.
- [`crates/pptdif/tests/reader.rs`](crates/pptdif/tests/reader.rs) reads
  synthetic decks, including shapes writer libraries never produce
  (markup-compatibility blocks, OLE previews, nested groups).
- [`crates/pptdif/tests/unsaid.rs`](crates/pptdif/tests/unsaid.rs) changes
  every distinct attribute, text, and element of the two decks PowerPoint
  saved and of those that hold what they lack
  ([`everything.rs`](crates/pptdif-fixtures/src/everything.rs),
  [`charts.rs`](crates/pptdif-fixtures/src/charts.rs),
  [`smartart.rs`](crates/pptdif-fixtures/src/smartart.rs)), about 9,500 edits, each
  on its own, and expects a change both ways round. Its list of what may go
  unsaid is written apart from the reader's, with a reason for each entry, and
  an entry that excuses nothing fails.
- [`crates/pptdif/tests/defaults.rs`](crates/pptdif/tests/defaults.rs) writes
  every default of its own table
  ([`defaults.txt`](crates/pptdif/tests/defaults.txt)) out in the same decks,
  then leaves out each that they write, and expects no change. It checks that one
  that turns something off is a change.
- [`crates/pptdif/tests/charts.rs`](crates/pptdif/tests/charts.rs) has what is
  said of each kind of edit to a chart, what doesn't count in one, and how series
  pair across the plots of a combined chart.
- [`crates/pptdif/tests/smartart.rs`](crates/pptdif/tests/smartart.rs) has the same
  for a SmartArt, the order in which its boxes are read, and that no box is lost or
  read twice where the connections make no tree.
- [`crates/pptdif/tests/embedded.rs`](crates/pptdif/tests/embedded.rs) covers
  embedded objects and controls as PowerPoint 2010 and 2007 write them, what is
  named by a number of its own (zooms, sections, custom shows), and that a part
  named many times is read once.
- [`crates/pptdif/tests/common/mod.rs`](crates/pptdif/tests/common/mod.rs)
  is where the other test files compare decks. It checks each time that no
  property says the same on both sides.
- [`crates/pptdif/tests/damaged.rs`](crates/pptdif/tests/damaged.rs)
  empties, swaps, and doubles every part the reader opens and expects an
  error each time, and does the same with members and relationships that
  contradict each other.
- [`crates/pptdif/tests/powerpoint_saved.rs`](crates/pptdif/tests/powerpoint_saved.rs)
  reads `fixtures/powerpoint/`: one invented deck that PowerPoint built and
  saved ([`scripts/powerpoint_fixture.py`](scripts/powerpoint_fixture.py)).
  Its assertions are the file-format facts observed in PowerPoint's own
  output.
- [`crates/pptdif/tests/compare.rs`](crates/pptdif/tests/compare.rs)
  covers inserted, deleted, moved, and moved-and-edited slides, bullets
  edited, added, and moved, renumbered fields, shape pairing, notes,
  visibility, the listing, and three properties: a random deck against
  itself shows nothing, swapping two random decks mirrors the result, and
  so it does the marked words of two random texts.
- [`crates/pptdif/tests/objects.rs`](crates/pptdif/tests/objects.rs)
  covers geometry and its tolerance, formatting of one word, paragraph
  alignment and fills, replaced and renamed images, table cells, rows, and
  columns, chart series, z-order and grouping, comments, sections, and
  their mirroring.
- [`crates/pptdif/tests/inherit.rs`](crates/pptdif/tests/inherit.rs)
  covers placeholders inheriting geometry, size, and theme fonts; text
  boxes taking the default style; layout, master, and theme changes
  reported once; and slide overrides.
- [`crates/pptdif/tests/report.rs`](crates/pptdif/tests/report.rs) checks
  the report is one self-contained document holding every pair and change,
  escaped, with changes marked on both slides (shapes, changed words,
  table cells) and images under the tints, slides in the later deck's order, and what was not compared or not drawn, in Korean; the
  CLI tests cover `-o`, `--force`, and never replacing a deck. The report
  was checked in a browser on the demo pair
  (`cargo run -p pptdif-fixtures --example write_demo -- DIR`) and on an
  edited copy of the PowerPoint fixture with slide images, including at
  phone width.
- [`scripts/format_parity.py`](scripts/format_parity.py) compares the
  resolved geometry and font size, bold, name, and alignment with
  PowerPoint's own (COM) on the PowerPoint-saved fixture and the private
  corpus; `scripts/check.py` runs it where PowerPoint is installed.
- [`scripts/parity.py`](scripts/parity.py) compares each slide's id,
  layout, visibility, notes, and shape counts with python-pptx, an
  independent reader.
- [`scripts/notices.py`](scripts/notices.py) gathers the licence notices of
  what `pptdif.exe` links, for the release archive's `LICENSE.md`, and fails
  when a dependency has none.
- [`scripts/check.py`](scripts/check.py) runs fmt, clippy, tests, a CLI
  smoke run, the notices, and parity over the public fixtures and, when
  present, the private corpus, plus a compare smoke run there:
  self-compares and swapped pairs (counts only).
