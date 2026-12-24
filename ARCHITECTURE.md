# Architecture

`pptdif` is one Rust implementation of PowerPoint presentation reading and
comparison, shipped as a standalone executable. [README.md](README.md) owns
commands and building; [PLAN.md](PLAN.md) owns the design decisions and
milestones. This file describes what exists now and the boundaries new code
must respect.

## Boundaries

```text
skills/pptdif ──(pptdif …; JSON on stdout)──► crates/pptdif-cli ──► crates/pptdif ──► dif-core
  routing, judgment                             process contract     deck rules        package, XML, alignment
```

- `dif-core` is what pptdif shares with `xldif` and `docdif`. It lives in
  [xldif's repository](https://github.com/cpaikr/xldif/tree/main/crates/dif-core)
  and is taken at the commit [Cargo.toml](Cargo.toml) names. It knows no
  presentation: pptdif gives it the words for messages (`package::Format`).
  It holds:
  - `package`: the bounded ZIP archive, member lookup, content types, and
    relationships;
  - `xml`: a pull parser with local names, resolved references, and a depth
    cap, for parts with the one root element the reader asks for;
  - `align`: sequence alignment (anchors on unique content, similarity in
    the gaps, and items that moved, whether or not their content changed),
    here for slides, paragraphs, and table rows and columns;
  - `textdiff`: which words of two texts differ;
  - `error`: stable error categories.
- [`crates/pptdif`](crates/pptdif/src/lib.rs) owns every presentation rule
  and has no process I/O:
  - [reader.rs](crates/pptdif/src/reader.rs): `presentation.xml`, masters,
    layouts, and each slide's shape tree, notes, and comments, into the
    model;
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
    effective geometry, fill, line, and text formatting, through the layout placeholder,
    the master placeholder and text styles, the default style, and theme
    fonts;
  - [chart.rs](crates/pptdif/src/chart.rs): a chart part's cached data
    (kinds, title, series names, categories, values);
  - [diff.rs](crates/pptdif/src/diff.rs): the comparison: slide pairing
    (alignment, order-free pairing, then a bounded pass for rewrites in
    [diff/rewrite.rs](crates/pptdif/src/diff/rewrite.rs)), shape pairing,
    rebuilt table signatures in [diff/grid.rs](crates/pptdif/src/diff/grid.rs),
    conservative row and column matching for inferred slides or tables in
    [diff/axes.rs](crates/pptdif/src/diff/axes.rs),
    paragraph changes, ids, and the `compare` listing, over
    [diff/objects.rs](crates/pptdif/src/diff/objects.rs) (geometry,
    formatting of unchanged text, pictures, tables, charts, z-order and
    groups, comments, sections).
- The [`pptdif` skill](skills/pptdif/SKILL.md) never reads decks itself:
  it chooses commands, reads envelopes, and owns what to report.
- [`crates/pptdif-cli`](crates/pptdif-cli/src/main.rs) parses arguments
  (clap), runs one command, and writes one stdout document
  ([envelope.rs](crates/pptdif-cli/src/envelope.rs)). It also owns the one
  place pptdif starts another program
  ([powerpoint.rs](crates/pptdif-cli/src/powerpoint.rs)): for the HTML report
  (unless `--no-images`), a hidden PowerPoint opens both decks read-only in one session and exports
  the changed slides as PNG into a scratch folder removed before the
  command returns. After each export it measures top-level tables in EMU.
  The HTML renderer matches these measurements by deck, slide and shape id
  and uses them only when the grid dimensions agree. The comparison and
  schematic views always use the saved presentation. PowerPoint draws; it never reads a deck for the
  comparison. pptdif reaches the network only through
  [http.rs](crates/pptdif-cli/src/http.rs), for GitHub release files: the
  cached, advisory update check in
  [release_check.rs](crates/pptdif-cli/src/release_check.rs), and the
  explicit self-replacement in [upgrade.rs](crates/pptdif-cli/src/upgrade.rs),
  which only a release archive build performs (PLAN.md, "Update checks" and
  "Upgrade"). The library never touches the network.
- [`crates/pptdif-fixtures`](crates/pptdif-fixtures/src/lib.rs) assembles
  synthetic decks from hand-written XML parts (and image and chart parts)
  for tests. No shipped crate depends on it.
- `cargo run -p pptdif --example dump -- DECK` prints the model, for
  checking the reader by eye.

## Invariants

- **No writes to inputs.** pptdif only reads presentations. A report
  written with `-o` never replaces a compared deck, even with `--force`.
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
  exhausting memory or the stack.
- **A damaged part is an error.** Each part is asked for its root element
  first. One that is empty, holds another kind of part, or goes on after
  its root fails with `invalid_xml`, and so do two relationships of one id;
  two members of one name that differ fail with `invalid_archive`. Read as
  far as it goes, such a deck would compare as one with less in it.
- **Say what is not read.** Content pptdif does not compare (SmartArt, OLE
  objects, video and audio, ink, other graphic frames, animations, custom
  shows, VBA) is counted while reading and named in one `not_compared`
  warning per deck.
- **One shape per element.** A markup-compatibility block contributes its
  first choice; its fallback, which repeats the content for older readers,
  is skipped. A shape element inside a non-group shape (an OLE frame's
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
- **Inherited once.** Formatting and geometry compare as they take
  effect, but a slide reports them only where what the slide itself writes
  (its runs, paragraphs, list styles, fill, line, and `xfrm`) differs; what changed in
  a layout, master, or theme is one change there, not one per slide.
  Formatting compares only on paragraphs whose text did not change. A
  table's style is one change on the table, never one per cell: what the
  style gives each cell is not resolved.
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
  notices about pptdif itself (an update, or a problem checking for one),
  apart from `result` and `warnings`. The key is omitted when there are
  none, and an advisory never changes `ok`, the result, or the exit status.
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
  with update checks off;
  [`crates/pptdif-cli/tests/release_check.rs`](crates/pptdif-cli/tests/release_check.rs)
  covers the update check against a local release origin
  (`PPTDIF_RELEASE_ORIGIN`, honored by debug builds only), and
  [`crates/pptdif-cli/tests/upgrade.rs`](crates/pptdif-cli/tests/upgrade.rs)
  has a copied test executable, posing as an older release archive build,
  upgrade itself from one (`PPTDIF_FIXTURE_ARCHIVE_TARGET` and
  `PPTDIF_FIXTURE_VERSION`, also debug only).
- [`crates/pptdif/tests/reader.rs`](crates/pptdif/tests/reader.rs) reads
  synthetic decks, including shapes writer libraries never produce
  (markup-compatibility blocks, OLE previews, nested groups).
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
  table cells) and images under the tints, slides in the later deck's order, and warnings in Korean; the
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
- [`scripts/check.py`](scripts/check.py) runs fmt, clippy, tests, a CLI
  smoke run, and parity over the public fixtures and, when present, the
  private corpus, plus a compare smoke run there: self-compares and
  swapped pairs (counts only).
