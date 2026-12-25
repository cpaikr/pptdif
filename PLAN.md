# pptdif build plan

`pptdif` compares two PowerPoint presentations and reports what changed:
slides, text, tables, pictures, charts, notes, comments, layout, and
formatting. Slides are matched by content, so an inserted or reordered
slide is one change, not every slide after it. It ships as a standalone
CLI with two outputs: JSON for agents, and a self-contained side-by-side
HTML report for people. An agent skill teaches agents to drive it.

It is a sibling of `../xldif` (Excel workbooks): the same process
contract, report style, and repository conventions, and xldif's
container reader and alignment engine as its starting point. What is new
is the presentation model, shape pairing, text-style inheritance, and a
report that shows slides rather than grids.

Status:
- The plan was drafted on 2026-11-26 from a reading of xldif at `8b272fd`.
- M0 is done: the survey (below), the workspace, the fixture builder, the
  PowerPoint-saved fixture and its script, python-pptx parity,
  `scripts/check.py`, and CI.
- M1 is done: the reader takes slide order, sections, masters and layouts,
  each slide's shape tree, text bodies (paragraphs, levels, runs, breaks,
  fields), notes, and comments; `inspect`, `text`, and `compare` (slides,
  shapes, text, notes) report them. Self-compare and swap symmetry hold as
  properties over random decks. A further conservative
  pass pairs rewritten slides, checked on synthetic and local version pairs.
- M2 is done: geometry with a tolerance, formatting as written (runs and
  paragraphs of unchanged text; a shape's outline, fill, and line),
  z-order and grouping, tables, pictures by content hash, charts' cached
  series, comments with authors and replies, and sections, each observed
  in the PowerPoint-saved fixture where PowerPoint writes it.
- M3 is done: inheritance through layout and master placeholders, the
  master's text styles, the default style, and theme fonts, checked
  against PowerPoint on the fixture (124 properties agree); layouts,
  masters, and themes compare once, and slides report inherited values
  only where they write something different.
- M4 is done: `compare --format html -o FILE` writes the self-contained
  report (slide pairs side by side with every difference drawn on the
  slides, word marks, keyboard stepping, hover values, "changes only",
  phone layout); by default PowerPoint renders the changed slides
  (`--no-images` skips it) (one PowerPoint session for both
  decks: about 50 seconds, most of it PowerPoint starting). The HTML
  overlay now follows the rendered bounds and grid of top-level tables
  when PowerPoint reflows them during export.
- M5 is done: the `pptdif` agent skill (`skills/pptdif`, with evals on the
  invented demo pair) and a release workflow that builds the Windows x64
  archive, with the C runtime linked in, when a `v*` tag is pushed. v0.0.1
  to v0.0.18 are released.
- Update checks (2026-12-06; see "Update checks") first ship in v0.0.2
  (released 2026-12-07). v0.0.1 has neither the check nor a release
  manifest, so its users are never notified. The published v0.0.2
  archive reports `comparison: equal` and `distribution: complete` from
  `pptdif version --check` once evidence cached before publication is
  gone (a day old, or `release-check-v1.json` removed), and
  `upgrade --check` reports `up_to_date` (2026-12-07). Once v0.0.3
  was published, v0.0.2 reported it as `newer` (2026-12-14).
- `pptdif upgrade` (2026-12-07; see "Upgrade") also first ships in
  v0.0.2, whose archive has the layout it expects. Its first real
  replacement, v0.0.2 to v0.0.3 on Windows, succeeded (2026-12-14).

## Unattended run, 2026-12-24

An audit of the whole project. All of it was read, and what was found is in
[TODO.md](TODO.md#audit-2026-12-24). The owner ended the run on the morning of
2026-12-25, in the middle of items 2, 3, and 5, to go on from another computer.
This section is the handover. Main has item 1. Items 2, 3, and 5 are on branches
that aren't ready for main yet. Of 2b only the first point is done, and items 4 and 6
are not begun.

**On main:**

- What xldif, pptdif, and docdif had copied from one another comes from xldif's
  repository now, at one commit ("Relation to xldif" below). A part that is
  empty, foreign, or goes on after its end is an error: before, an empty
  `presentation.xml` read as a deck of no slides. A paragraph that moved and was
  edited is one change with its words marked. `inspect` and `text` print what
  they did for the fixtures, the examples, and 500 random pairs, and no slide
  pairs differently in them. The release workflow links in the C runtime,
  checks the tag and the executable, and packs the notices of the 74 crates in
  it, which `check.py` tests with every commit.

- No difference goes unsaid (item 1 of the list below as it was). The reader
  files whatever it has no field for by path and value, and one list says what
  doesn't count. Of about 6,000 single edits to three decks, each is listed or
  stands on that list, which `tests/unsaid.rs` holds against a list of its own.
  Both PowerPoint-saved decks read the same after python-pptx has saved them
  again, and the demo pair lists what it did. 1,000,000 formatted runs compare in
  430 MB instead of 3.9 GB, and 500 slides in 0.32 s instead of 0.37 s.
  Of the 719 test decks of Apache POI and LibreOffice, 17 are broken archives and
  two lack a part they name. The other 700 equal themselves, and 686 of the 687
  that python-pptx can save again equal the copy (it drops links from the last).
  8,669 places of theirs that our fixtures lack were changed one at a time:
  nothing crashed, and what went unsaid is on the list or doesn't show.
  A review before the push found what those edits had not: differences that went
  unsaid (the picture of an embedded object, the formatting of replaced words,
  what a merged cell spans, where a zoom leads), defaults that were listed where
  one side wrote them out, and small files that took minutes because they named
  one part many times. Of 1,190 defaults written out in 40 of the public decks,
  442 were listed before, and none is now. ActiveX controls say when they were
  moved, resized, or renamed. 692 pairs of different public decks compare with
  the same changes both ways round and no id twice, and 469 decks damaged at
  random are refused or compared without a crash. What the public decks show of
  the file format is in [TODO.md](TODO.md#verification).

**On branches,** without pull requests. The two that hold code begin at
`1e58af6` and share their first eleven commits, up to `cc64b71`.

| Branch | Holds | State on 2026-12-25 | Open |
| --- | --- | --- | --- |
| `handoff/charts-and-powerpoint` (`2505f94`) | Items 2 and 5, and point 1 of 2b | `scripts/check.py` with 360 tests, and Rust 1.89, pass on macOS | Seven findings on charts and SmartArt, a review of the newest code, Windows |
| `handoff/pairing` (`700087a`) | Item 3, broken off | `scripts/check.py` with 363 tests, and Rust 1.89, pass on macOS | Blank cells, comments, the documents, a review, Windows |
| `handoff/briefs-and-tools` (`54089b5`) | A brief for each item that is left, two reviews word for word, and the scripts that measured pptdif on public decks | For reading, not for main | Can go when the audit is finished |

### `handoff/charts-and-powerpoint`

- **Charts and SmartArt by the same rule** (3, 12, 26). What differs in a chart is
  said by name, on the chart or on the series: before, it was a hash, shown only
  where the figures were the same. Waterfall, funnel, and the other newer charts
  read like the older ones. A SmartArt's boxes are text, which `text` shows, the
  report draws, and slides pair by. `tests/unsaid.rs` makes about 9,500 edits. In
  the public decks 1,786 more places of charts and SmartArt were changed: nothing
  crashed, and what went unsaid is on the list or doesn't show.
- **The command line and PowerPoint** (34, 38 to 41, 47 to 50). A deck with 248
  groups in one another no longer ends the program on Windows. Where a report goes
  is checked before a deck is read, a new one gets its name once it is complete,
  and one that `--force` replaces stays the same file, put back where writing
  fails. Each warning and error says which deck it is about. PowerPoint draws
  slide by slide with macros off, for one run at a time. What has to be undone in
  it is on record in the scratch folder, so that a second script or the next run
  undoes it if the first was ended.
- **What it took from a first review:** an axis that changed along with the chart's
  kind, two boxes merged into one, numbers that another program writes with more
  digits, and files of 70 KB that took 450 MB or 19 s. A second review found nine
  faults in the command line and the scripts, all fixed since (`52a57d2`,
  `64e2622`), and seven in charts and SmartArt, which are open:

1. A line that moved to another box of a SmartArt is described falsely.
   `box.withPrevious`, which no release has had, becomes `box.with` and names the
   line that the moved one is now beside.
2. What a new or removed plot of a combined chart says goes unsaid: whether it is
   stacked, and its labels.
3. `plot[2]` can name the wrong plot. Plots go by their kind instead
   (`barChart.gapWidth`).
4. A line chart turned into a scatter or radar chart says that its markers went.
5. Merged and split boxes are hidden when the report opens, as formatting is.
6. A title that is added or removed is said twice, and `autoTitleDeleted`,
   `automatic`, and `blank` have no Korean word in the report.
7. A category axis turned into a date axis loses its units without a word. Also a
   label of 100 KB over 3,000 points still takes 670 MB.

The decided design of each, with its places in the code, is in
[charts-and-smartart.md](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/charts-and-smartart.md).
Nobody but their author has looked at `output.rs` and the PowerPoint part since
those nine fixes, and no script has met PowerPoint. The branch has taken the findings
it settles out of its TODO.md.

### `handoff/pairing`

Findings 20 to 23, 28, 31, 32, and 55 are built, each with a test. Shapes pair by
PowerPoint's creation id, then by what they hold, then by id and name, and those
without text by place, look, and overlap. Groups pair by their members. Slides
pair by whole paragraphs, then by creation id, by the words they share, and by
their neighbours, before the pass for rewrites, which has a warning of its own
when it is left out (`rewrites_unchecked`). Masters and layouts pair by id, name,
content, and the slides on them, and a section that lost its name by its slides.

On 541 pairs of consecutive revisions of public decks, held against PowerPoint's
own ids, 21 of 4,877 slides pair wrongly and 8 are missed (before: 23 and 32).
With the ids taken out of the files it is 23 and 20.

Open:

- blank cells still count as something that two table rows share (24, `grid.rs` and
  `axes.rs`);
- comments of one text pair in quadratic time (35, `comment_changes` in
  `diff/objects.rs`), and so may other loops: `ordered_pairs`,
  `arrangement_properties`;
- no document says any of it yet: comparing.md, SKILL.md (the new warning),
  ARCHITECTURE.md, "Alignment" below, TODO.md;
- the review. 694 pairs of the public test decks compared without a fault: no id
  twice, and the same changes both ways round;
- a slide with nothing on it doesn't pair once its layout is renamed, unless the
  layouts have ids. That is rare and may stay.

The decisions behind it are in
[3-pairing.md](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/3-pairing.md).

### Next steps, in this order

1. **Land `handoff/charts-and-powerpoint`.** Fix the seven findings, break the new
   code on purpose in one place at a time and add a test wherever none notices, and
   have somebody who didn't write it review `output.rs` and the PowerPoint part for
   what could lose a file or disturb a PowerPoint that the user works in. Merge main
   into the branch rather than rebase it: only its last state agrees with this
   section. Then run the full check and Rust 1.89, push it to main as a fast-forward,
   and look at the run on Windows, where the scripts meet Windows PowerShell 5.1 for
   the first time. Don't put `[skip ci]` into the last commit of a push with code.
2. **Finish and land `handoff/pairing`:** `git rebase --onto main cc64b71
   handoff/pairing`, and skip its commit `85726a6`, which only put this section back.
   Tried on the first branch as it is now, only `crates/pptdif-cli/tests/cli.rs`
   conflicted: keep `the_listing_names_a_moved_slide` from the one side and the new
   `a_rewritten_slide_is_marked_for_review_in_all_formats` from the other. It built,
   and all tests passed but three in `tests/charts.rs`, which expect the entries of a
   slide in the old order: pairing gives them one order, whichever deck comes first.
   Then what is open above.
3. **Item 2b, what takes effect**
   ([brief](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/2b-what-takes-effect.md),
   point 1 is done). A shape's style gives its text a font and a colour, and the
   presentation's default style gives a table's cells their size: both show as
   values before and after. `--tolerance` covers every length. Four kinds of small
   files no longer take seconds or 150 MB. What programs write and nobody can see
   goes: a transition without an effect, the colour of a bullet that isn't there, a
   font for letters that the paragraph lacks.
4. **Item 4, the report** (36, 37, 42 to 46, 51;
   [brief](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/4-report.md)).
   Fills, lines, spacing, and text styles in Korean words with plain values, as
   xldif's `html/words.rs` does for Excel, and only the parts that differ. A chart
   shows its title, kind, and figures. xldif has the rest to follow: a policy that
   lets only the report's own script run, a bound on its size that says what was
   left out, and `scripts/report_check.py`, which runs it in a browser. Tags are
   placed over a grid of taken places, not against each other.
5. **Item 6, tests that would pass while the feature is broken, and docs** (53;
   [brief](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/6-tests-and-docs.md)).
   Match each sentence of comparing.md and each invariant of ARCHITECTURE.md with a
   test, and sample `cargo-mutants`, as xldif did. Of a first sample of 144 breaks
   38 went unnoticed, and the brief lists them.
6. Take what is settled out of TODO.md, and say here that the audit is finished.

What is said here and in the briefs on how to fix things is decided, but only
tried where it says so.

### Checking it on another computer

- `rustup` with stable (1.92.0 was used) and 1.89.0 with clippy, for
  `cargo +1.89.0 clippy --workspace --all-targets --locked -- -D warnings`. Cargo
  fetches `dif-core` and `dif-cli` from xldif's public repository.
- Python 3.9 or later with python-pptx 1.0.2 in a virtual environment, for
  `python scripts/check.py`.
- The tests of the PowerPoint scripts take PowerShell. On Windows they find it.
  Elsewhere they pass without a look unless `PPTDIF_POWERSHELL` names a `pwsh`
  (7.7.1 was used, unpacked from its release archive).
- A Chrome or Edge that can run without a window, to look at reports (item 4).
- `PPTDIF_NO_UPDATE_CHECK=1` for measurements and scripts that call pptdif.
- The private corpus (`fixtures/private/`) was not there during the run, so
  `check.py` read only the public fixtures. Run it once where the corpus is.
- The public decks and how to get them again are described in the
  [README of the tools](https://github.com/cpaikr/pptdif/blob/handoff/briefs-and-tools/handoff/README.md).

### Assumed for the owner

Tell the next run to change any of these:

- Where two slides, shapes, or columns changed places, either one may be called
  moved, by the rule xldif and docdif use. Alternative: always the one that
  moved up.
- The archive of a release keeps its three files, with all notices in
  `LICENSE.md`, because v0.0.2 to v0.0.18 upgrade to nothing else. Alternative: a
  file of its own, once nobody runs those versions.
- A deck that names a part and doesn't hold it, such as a chart's or a layout's,
  is refused with the part's name. Before, it compared as if the chart weren't
  there. A missing picture, video, or embedded file is a difference. Of the 719
  public decks two are refused for it, both cut down by hand, and one of them
  lacks only SmartArt's drawings, which `handoff/charts-and-powerpoint` no longer
  asks for. Alternative: a warning, and the rest compares.
- pptdif turns the date serials of a chart into dates itself
  (`handoff/charts-and-powerpoint`). Alternative: xldif's number formats move to
  `dif-core`. An earlier session of this run tried that and undid it, as xldif is
  not this run's to change. The patch is on `handoff/briefs-and-tools`, for xldif at
  `9e3e267`, the commit that `Cargo.toml` names.
- When the run ended, nothing of items 2, 3, and 5 went to main, though all tests
  passed, because a review had shown false statements that aren't fixed yet.
  Alternative: land item 5 by itself, which takes picking its commits out from between
  those of item 2.

### Waiting for Windows

- The release after v0.0.18 and an upgrade to it and from it
  ([TODO.md](TODO.md#verification)). Nothing is tagged: the owner pushes the
  tag.
- That slide export through COM renders hidden slides and honours the slide size.
- PowerPoint drawing a report's slides, once `handoff/charts-and-powerpoint` has
  landed. Its scripts have run only against a stand-in for PowerPoint, on
  PowerShell 7. What to try with `compare A B --format html -o FILE`, and what
  should come of it:
  - two ordinary decks: every changed slide has its image, PowerPoint is gone
    afterwards, and `%TEMP%` holds no `pptdif-images-` folder. The same from
    PowerShell 7, and for the last of three reports made one after another;
  - a `.pptm`, a `.potx`, and a `.ppsx`: the same, and no macro ran. With a
    PowerPoint that stays open, `$app.AutomationSecurity` is afterwards what it was
    (`$app = New-Object -ComObject PowerPoint.Application` in PowerShell);
  - another presentation open in PowerPoint meanwhile, and one of the two decks
    itself: both stay open, unsaved work included. The same with only the start
    screen open, and with a presentation in Protected View;
  - a dialog opened in PowerPoint for some seconds while it draws (File > Options):
    no image is missing;
  - two reports at once: the second starts to draw when the first is done;
  - a report ended with Ctrl+C, and one whose window is closed, while PowerPoint
    draws: some seconds later the copies are closed, PowerPoint is gone, and so is
    the folder. If `powershell.exe` was ended with it (in the Task Manager), the
    next report does all of that before it draws;
  - a deck that PowerPoint offers to repair: `images_unavailable` names its
    slides, and the other deck keeps its images;
  - a dialog left open in PowerPoint: the command ends after about 40 seconds, or
    at its limit where a call doesn't come back, and says that a dialog may be
    open. Either the copies are closed and the folder is gone, or
    `copy_left_behind` names it, and the next report removes it;
  - decks saved from an e-mail or from the web, which PowerPoint opens protected;
  - more than 100 changed slides, for the time it takes.

## Decisions

| Decision | Choice | Why |
|---|---|---|
| Build or reuse | Build. Study sugatoray/pptxdiff (Apache-2.0) as prior art for slide similarity and coverage | The survey (2026-11-26) found no tool that pairs slides by content and gives agents a change list without Office or a browser. sugatoray/pptxdiff comes closest: content-aligned slides, word marks, formatting and geometry, but it is an early single-author browser app whose headless mode drives the page through Playwright and whose JSON is shaped for its UI. Aspose.Slides answers only equal or not; GroupDocs, Draftable, and Litera produce redlines; PowerPoint's own Compare is interactive and being retired; the git-oriented tools compare text or rendered images only |
| Relation to xldif | Take what the three tools share from xldif's repository, as Git dependencies pinned to one commit (2026-12-24): `crates/dif-core` (`package`, `xml`, `error`, `align`, `textdiff`) and `crates/dif-cli` (one document per run, the JSON envelope, the release check, `upgrade`). A fix to them is made there and arrives with a new `rev`. How many records a deck may hold stays pptdif's own limit, and so does which commands look for a release | With a copy in each of three tools, docdif's audit fixed seven faults that the other two still had. A pinned commit keeps CI and releases independent, which a `../xldif` path would not. A repository for the crates alone was the alternative; for three tools it would be one more to keep |
| Language and layout | Rust workspace: `crates/pptdif` (library, no process I/O), `crates/pptdif-cli` (clap, process contract), `crates/pptdif-fixtures` (test decks) | Same boundaries, lints (clippy pedantic, `unsafe_code = "forbid"`), and release profile as xldif |
| Presentation reader | Own read-only OOXML reader on `zip` + `quick-xml` | A diff needs exact control over placeholder and style inheritance and over hostile-input bounds; no Rust library offers both |
| File types | `.pptx` and `.pptm` (macros not diffed), read as saved. `.ppt` and password-protected decks through a copy PowerPoint saves as `.pptx`, where PowerPoint is installed; elsewhere `unsupported_format` | xldif's rule: the converter's format knowledge is not duplicated, and the copy goes through the same reader |
| PowerPoint's role | A converter for inputs the reader rejects, the renderer of slide images for the HTML report, and a test oracle. Never the reader | JSON results must not depend on PowerPoint being installed or on how it renders. The report degrades to a schematic without it |
| Scope | Two-file comparison. A `series` command (which saved versions to keep), as in xldif, waits until compare is proven | Merging and three-way comparison are out of v1 |
| Text first | v1 compares text, structure, and formatting written on the text itself. Effective (inherited) formatting comes in M3 | Most deck edits are wording. The inheritance chain is the largest correctness risk and should not block a useful tool |
| Computed content | Field text (slide numbers, dates), autofit's `fontScale` and `lnSpcReduction`, and other values PowerPoint recomputes are not reported as edits; they are counted apart, as xldif counts recalculated values | Inserting one slide renumbers every later footer; that is noise, not an edit |
| JSON style | camelCase fields and the shared status words (`same`, `changed`, `onlyBase`, `onlyOther`, plus `moved`) | One vocabulary across the user's tools |
| Fixtures | Synthetic decks assembled from hand-written XML parts, plus PowerPoint-saved decks with invented content made by a COM script | Hand-written parts give exact control over what the reader sees, including shapes no writer produces. `ppt-rs` (Apache-2.0) is the closest Rust writer; revisit it if fixture XML grows unwieldy. Inheritance, modern comments, and autofit values only come from PowerPoint. The COM script needs a document window: charts and SmartArt fail without one |
| Confidentiality | Same rule as xldif: real decks only under git-ignored `fixtures/private/`. Their contents, file names, and derived values never appear in tests, docs, or commits | Real inputs are client and audit material |

## Architecture

```text
skills/pptdif ──(pptdif …; JSON on stdout)──► crates/pptdif-cli ──► crates/pptdif ──► dif-core
  routing, judgment                             commands, PowerPoint deck rules        package, XML, alignment
                                                       │
                                                       └──► dif-cli
                                                            process contract, release check, upgrade
```

`dif-core`, shared with xldif and docdif as `dif-cli` is:

- **`package`, `xml`, `error`:** the bounded ZIP archive, relationships,
  content types, and a pull parser with a depth cap.
- **`align`:** sequence alignment, here for slides, paragraphs, and table
  rows and columns.
- **`textdiff`:** word-level change marks, where a number with its
  separators is one word.

`crates/pptdif`:

- **`reader`:** `presentation.xml` (slide order from `sldIdLst`, slide size,
  sections, default text style), each slide and its notes and comments,
  layouts, masters, and the theme, into the model. Content with no field in
  the model is kept by path and value (`node`), but for one list of what
  doesn't count.
- **`model`:** an immutable `Presentation` → `Slide` → shape tree.
- **`inherit`** (M3): placeholder and text-style inheritance, resolved into
  comparable properties.
- **`pair`:** shape pairing within a slide pair (a set, not a sequence).
- **`diff`** and the modules under it: the comparison's result types, slide
  and shape changes, the deck's settings, layouts, masters, theme, and the
  `compare` listing.
- **`html`:** the self-contained report.
- **`views`:** `inspect` and `text` results.

The CLI owns argument parsing, text listings, refusing to overwrite files,
and starting PowerPoint (`powerpoint.rs` with its PowerPoint script):
converting a rejected input and exporting slide images. The envelope and the
exit codes are `dif-cli`'s.

## Model

- **Presentation:** slide size (EMU), slide order, sections (name and the
  slides in each), the default text style, the list of masters and layouts,
  and a theme fingerprint.
- **Slide:** its `sldId` and part name, layout (by layout name), hidden flag
  (`show="0"`), section, notes text, comments, background, transition, colour
  map, animations as a list of effects, and the shape tree.
- **Shape:** kind (`sp`, `grpSp`, `pic`, `graphicFrame` holding a table,
  chart, diagram, or OLE object, `cxnSp`), `cNvPr` id, name, alt text,
  hidden flag, placeholder type and index, geometry (offset, extent,
  rotation, flips; inherited from the layout placeholder when the slide
  writes none), preset geometry, and the content below.
- **Text body:** paragraphs (level, bullet, alignment, spacing) of runs
  (text, line breaks, tabs, fields by type, and the run's own properties).
- **Table:** a grid of cells, each with a text body, spans, and the table
  style id.
- **Picture:** the image part's content hash, crop, and the picture's
  geometry. Same bytes under another part name is the same picture.
- **Chart:** chart type, series names, and the cached categories and
  values (`c:strCache`, `c:numCache`) with their number formats, which
  `text` shows and `compare` ignores. The embedded workbook is not read;
  the skill may hand it to xldif.
- **By content only:** SmartArt (`dgm`), OLE objects, media, ink, other
  graphic frames, and VBA hold a size and a hash.
- **Everything else** an element says is kept under its path in the file.
  Extension lists are read like the rest: what PowerPoint writes in them by
  itself is on the list of what doesn't count.

## Alignment

1. **Slides.** Each slide becomes an `align::Item`:
   - key: the normalized text of its title or centered-title placeholder
     (whitespace removed and case folded);
   - tokens: hashes of each normalized paragraph, table cell text, picture
     hash, chart title and series names. Running header, footer, date and
     slide number placeholders do not contribute to slide identity;
   - shape: a hash of the layout name.

   Decks are reordered far more often than sheets are, and reordered slides
   are often edited too. `align` finds a moved slide by a title or content
   found once in each deck, or by distinctive content alike in at least half.
   What it leaves unpaired on both sides is then paired by similarity alone,
   regardless of order (at least `MIN_SIMILARITY`, best pair first, ties by
   index), and reported as moved and changed. Duplicated template slides
   share a key; `align` already keeps a shared label from pairing ahead of
   content.

   Before classifying moves, the rewrite pass compares distinctive
   character fragments and table labels, giving less weight to recurring
   text. Section names and paired neighbours can support a match. Both
   slides must prefer each other with a margin over competitors. Repeated
   numbered divider patterns need context from neighbouring matches
   and matching layout. Numbered blocks also help disambiguate repeated
   tables. Mark these extra pairs as inferred. Local table overlaps with
   an unmatched slide can add navigation hints without changing alignment. If the pass exceeds its
   budget, keep the primary alignment and report `alignment_fallback`.
2. **Shapes within a slide pair.** Shapes are a set, so pairing is in
   steps, each over what is still unpaired:
   1. placeholders with the same type and index;
   2. the same `cNvPr` id and the same name (stable within one file's save
      history, not across decks assembled by copy-and-paste);
   3. content similarity (text tokens, picture hash, table content) with
      geometry as a tie-break, best pair first, ties by index;
   4. for tables, their labels (each row's first cell holding a word, or
      the whole row when none does, and the first row; the less alike of
      the two at least `MIN_SIMILARITY`), content deciding among tables
      with the same labels.
   5. for remaining tables, require a distinct best candidate on both
      sides using row labels, headers and identifiers. Shared periods
      or dimensions alone cannot identify a table.

   The rest are `onlyBase` or `onlyOther`. Group shapes pair first, then
   their children. A changed z-order is a property of the shape.
3. **Inside a shape.** Paragraphs align as a sequence (tokens: words), so a
   new bullet is one change. Table columns then rows align as xldif aligns
   a sheet. Inferred slides and recovered tables instead use unique
   axis keys and common periods. Keep conflicting identifiers separate,
   retain raw values and report the coverage of each comparison.
4. **Determinism and symmetry.** As in xldif: fixed hashes (FNV-1a), ties by
   index, each pair aligned in a fixed order and turned round when needed,
   so swapping the files mirrors the result. Property tests hold this and
   "a deck against itself shows nothing".
5. **`--align position`** pairs slides by index and shapes by id.

## Comparison

- **What is listed:** every difference, unless it stands on the one list of
  what doesn't count: ids, proofing marks, what PowerPoint computes, editing
  aids, and what nothing on a slide uses
  ([comparing.md](skills/pptdif/references/comparing.md) has it in full). A list
  of what doesn't count can be tested against the files and fails loudly when
  PowerPoint adds something; a list of what is read, which it replaced, failed
  silently.
- **Kinds:** `deck`, `slide`, `shape`, `text`, `table`, `picture`, `chart`,
  `notes`, `comment`, `geometry`, `format`, `layout`, `master`, `theme`,
  `section`. One vocabulary for `--kind` and the output. A transition, a
  background, and animations are properties of a `slide` change.
- **Names:** what readers meet often has a plain name (`altText`,
  `background`, `borderLeft`). The rest keeps the file's own names as a path
  (`scene3d.camera.prst`), a repeated sibling with its position (`path[2]`) or
  its key (`majorFont.Hang`). An element one side lacks is one property.
- **Text:** compared exactly after paragraph alignment; a changed paragraph
  carries both texts and word marks. Fields compare by type, not by their
  cached text. A link is part of what the text says, so another target is a
  `text` change. Blank lines don't count.
- **Geometry:** offset, extent, rotation, and flips in EMU, with a tolerance
  (default to be tuned in M2; 1 pt is 12,700 EMU) so a nudge is not noise.
  Reported in points.
- **Formatting:** run and paragraph properties (font, size, bold, italic,
  underline, strike, colour kept symbolic, highlight; alignment, level,
  bullet, spacing) and a shape's fill, line, effects, adjustments, and text
  box. In a paragraph whose words changed, over the words both sides share.
  Inside a table, a cell's own fill and the formatting of its text are
  `format` changes that carry the cell's row and column, so the report's
  formatting toggle hides them with the rest.
  Values are the effective ones, resolved through the chain: run, paragraph, the
  shape's list styles, the layout placeholder, the master placeholder, the
  master's text styles, the presentation's default text style, and theme
  fonts and colours.
- **Layouts, masters, theme:** each slide's layout is a property of the
  slide. A changed layout or master is one change, not one per slide using
  it; any theme change is one `theme` change.
- **Ids:** built from location (slide pair, kind, base and other shape),
  never from list order; slide titles never go inside an id.
- **Limits:** `--limit` caps listed changes; `omitted` counts what was cut
  per slide and kind.

### JSON result shape (sketch)

```jsonc
{
  "base": {"file": "a.pptx", "slides": 24},
  "other": {"file": "b.pptx", "slides": 25},
  "summary": {"slidesChanged": 4, "onlyOther": 1, "moved": 2, "text": 11,
              "geometry": 3, "picture": 1, "computed": 25, "listed": 19},
  "slides": [{
    "id": "p7",
    "status": "changed",
    "base": {"index": 7, "title": "Revenue bridge"},
    "other": {"index": 9, "title": "Revenue bridge"},
    "moved": true,
    "changes": [
      {"id": "p7:text:sp4:sp4:2", "kind": "text", "status": "changed",
       "shape": {"name": "Content Placeholder 2", "placeholder": "body"},
       "base": {"paragraph": 2, "text": "Growth of 12% driven by pricing"},
       "other": {"paragraph": 2, "text": "Growth of 14% driven by volume"}},
      {"id": "p7:geometry:pic5:pic6", "kind": "geometry", "status": "changed",
       "properties": [{"name": "x", "base": 72, "other": 96, "unit": "pt"}]}
    ]
  }],
  "objects": [{"id": "layout:Title and Content", "kind": "layout",
               "status": "changed"}]
}
```

## Commands

- `pptdif inspect DECK`: slide count, hidden slides, sections, layout and
  master names, and per slide the counts of shapes, pictures, tables,
  charts, notes, and comments, plus reader warnings. It prints no slide
  text.
- `pptdif text DECK [--slide N]`: each shape's text with its slide, name,
  and placeholder, as xldif's `cells` lists cells, plus a table's cells and
  a chart's series as structured data in JSON.
- `pptdif compare BASE OTHER [--format json|text|html] [-o FILE]
  [--slide N] [--kind KIND,...] [--limit N] [--all] [--tolerance PT]
  [--align content|position] [--force]`. HTML requires `-o`; it never
  overwrites an input.
- `pptdif version [--check]` and `pptdif upgrade [--check]`: see "Update
  checks" and "Upgrade".

## Process contract

xldif's contract version 1: one newline-terminated stdout document (the
envelope `{ok, command, result, warnings, error, metadata}`, or plain text
for help, `--version`, and `--format text`), stderr empty, exit 0/1/2, and
the same error codes, with `powerpoint_failed` in place of `excel_failed`.
`metadata` is `{tool: "pptdif", version, contract}`.

## Update checks

pptdif follows the mytech CLI version checking practice as darty applies
it (`cpaikr/darty`, `plans/cli-version-checking.md`, v0.6.3). Checks never
install anything; `pptdif upgrade` (below) does, on request.

- **Where.** `dif-cli`'s `release_check`; the library has no network access.
  The only request is a GET of
  `https://github.com/cpaikr/pptdif/releases/latest/download/release-manifest.json`
  (github.com and its asset host, not the rate-limited REST API). It carries
  the version in the user agent and nothing about decks. A 404 means the
  latest published release has no manifest; it is cached as
  `no_stable_release` for a day and stays quiet, so every release must
  carry one (the workflow writes it).
- **Which commands.** Only a successful `compare` that prints a JSON
  envelope (stdout JSON, or the summary envelope of `-o`) checks. Help,
  `--version`, `version`, invalid invocations, and failures stay local.
  `inspect` and `text` stay local too: agents run them in bulk while
  reading a deck, and the comparison is the step that ends a task.
  `--format text` without `-o` prints plain text with no place for a
  notice, and stderr stays empty, so it does not check.
- **Output.** An optional top-level `advisories` array of
  `{code, message, check}`, omitted when empty, so output is byte-identical
  without one; contract 1 is unchanged. The only code is
  `update_available`. A known update is all that is said unasked: pptdif
  runs beside PowerPoint, often on networks that block GitHub, where a
  notice on every comparison that it could not look would be noise.
  `pptdif version --check` asks whatever the cache holds and reports the full
  check as `result.releaseCheck`; problems are part of it, exit 0.
- **Distribution.** Archives are named by Rust target triple; this build's
  is `x86_64-pc-windows-msvc` on Windows x64, and other platforms build
  from source, which every tagged release supports. A newer release
  without this build's archive is `incomplete_distribution`. The notice
  names the update path for this build: `pptdif upgrade` for a release
  archive build, `cargo install ... --tag` for a source build.
- **Cache and budget.** `release-check-v2.json` under the user cache
  directory (`PPTDIF_CACHE_DIR` overrides it), replaced atomically. Refresh
  after 24 hours; after a failure, retry after 1 hour. The attempt is saved
  before any request, and an incidental check refreshes only when that
  save succeeds, so a broken cache cannot make every comparison a request.
  One 1.5 second budget covers connecting, the redirect, and the body
  (at most 64 KiB); a fetch past it is abandoned on its thread. The cache is
  read only when it is a regular file, and a comparison that reads or writes
  the cache file itself does not check.
- **Opt-out and tests.** `PPTDIF_NO_UPDATE_CHECK` (non-empty, not `0`)
  skips all inspection, cache, and network work, and makes
  `version --check` report the opt-out. Debug builds look unasked only when
  `PPTDIF_RELEASE_ORIGIN` names a server to ask in github.com's place, so
  tests and trial runs stay offline; release builds ignore it and require
  HTTPS. TLS is rustls with the operating system's trust store, and requests
  go through the Windows system proxy.
- **Release.** The release workflow writes `release-manifest.json`
  (version, tag, source revision, one `{target, archive, sha256}` per
  archive) and creates the release with every asset at once, which `gh`
  publishes only when all are attached. It takes a tag only when it is a
  plain version on `main`, as a prerelease here would break every check.

## Upgrade

`pptdif upgrade` follows darty's upgrade (`cpaikr/darty`,
`plans/cli-upgrade.md`, v0.7.0), asked for by the owner on 2026-12-07,
without its installers and receipts. It is `dif-cli`'s `upgrade`. Every
release upgrades by the rules it shipped with, so what is looser here helps
only the releases after v0.0.18.

- **Ownership.** pptdif has no installer, so the build records its origin:
  the release workflow sets `PPTDIF_ARCHIVE_TARGET` when it builds the
  archive, and only an executable built with it replaces itself. A source
  build (`cargo install`, a checkout) fails with `unmanaged_installation`
  before any request, so `upgrade` never fights cargo over an executable.
  `pptdif version` reports `installation: release_archive | source`. Unlike
  darty's receipt, this does not pin the executable's path or digest: an
  archive's `pptdif.exe` may be moved anywhere and still upgrades in place.
- **Release discovery and trust.** The same latest-release manifest as the
  check (15 s timeout), then
  `releases/download/<tag>/pptdif-<tag>-<target>.zip` (at most 64 MiB,
  300 s). That name comes from the version and the target, not from the
  manifest, whose `sha256` must match the bytes. In the archive's one
  folder, `pptdif.exe` may stand beside documents only (`.md`, `.txt`,
  `.html`), which an upgrade leaves out; the staged executable must print
  `pptdif <version>` for `--version` within 60 seconds, as an antivirus
  checks it first. GitHub immutable releases are not enabled, so trust
  rests on these checks and the maintainer-only release workflow.
- **What released versions accept.** v0.0.2 to v0.0.18 upgrade only to an
  archive of exactly `pptdif.exe`, `README.md`, and `LICENSE.md`, under the
  name the manifest gives. So the release workflow packs these three, and
  `scripts/notices.py` appends the licence notices to the packaged
  `LICENSE.md` where a file of their own would stop every upgrade.
- **Replacement.** Stage beside the executable as `.pnew.exe`, no longer
  than `pptdif.exe`, since Windows starts no program whose path has 260
  characters; refuse when its canonical path leaves the directory (a
  packaged app's shell redirecting writes). Windows renames the running
  executable aside to `.pptdif-old-<pid>.exe` and moves the new one in; Unix
  keeps a hard-link backup and renames over it. Where the command is a
  link, the file it leads to is replaced. A file that another program is
  using is tried again for 10 seconds, and for 30 to put the old executable
  back. A failed move restores the old executable, or fails with
  `upgrade_recovery_required` naming the rename that restores it. The next
  upgrade removes leftovers, those of released versions too
  (`.pptdif-new-<pid>.exe`). A leftover that someone runs to recover refuses
  to upgrade, with the same code and the name it should have.
  Observed from v0.0.2 to v0.0.3 on Windows: the executable then matched
  the published archive's, with `.pptdif-old-<pid>.exe` and the lock file
  left beside it.
- **Concurrency.** `.pptdif-upgrade.lock` beside the executable, held with
  `File::try_lock` (Rust 1.89, the reason for the toolchain bump) before
  the manifest is read, so an upgrade that waited on another never
  installs an older release than that one did; a second upgrade fails with
  `upgrade_in_progress`. The OS releases the lock when a process dies; the
  lock file stays. A process killed between moving the old executable
  aside and moving the new one in leaves only `.pptdif-old-<pid>.exe`,
  which the installation guide says to rename back.
- **Output.** One envelope; `result` is `{status, currentVersion,
  latestVersion, target, releaseUrl, executable}` with `status`
  `up_to_date`, `ahead`, `update_available` or `incomplete_distribution`
  (`--check` only), or `upgraded`. `--check` downloads no archive and changes
  no file. A missing target archive fails a real upgrade with
  `release_incomplete`. stderr stays empty (no progress lines, unlike darty),
  keeping the process contract. `PPTDIF_NO_UPDATE_CHECK` does not apply.
- **Tests.** Debug builds honor `PPTDIF_FIXTURE_ARCHIVE_TARGET` and
  `PPTDIF_FIXTURE_VERSION` so `tests/upgrade.rs` can run a copied test
  executable as an older archive build against a local origin.

## HTML report

- **Layout:** a top bar with counts, search, and previous and next
  difference with the current position ("3 / 16"); a left panel with
  switches (changed slides only, expand unchanged, formatting; keys O, E,
  F; formatting starts off, and off leaves formatting and position or size
  differences undrawn, unstepped, and out of the slide counts; a layout or
  shape name changed alone counts as formatting; and a slide
  with no other change is hidden with the unchanged ones), a list
  of slides with a change count each, and the keys; and the two slides of
  each pair side by side. B or Ctrl+B hides the panel. Labels are Korean;
  the readers are the maintainer's colleagues (see
  [PRODUCT.md](PRODUCT.md)), and so are warnings, with the original in the
  tooltip. [DESIGN.md](DESIGN.md) owns the look (redesigned 2026-12-17; the
  same theme is planned for the xldif and dsdai reports).
- **Order:** slides and difference numbers follow the later deck, each
  removed slide after the one it followed, under its old number ("이전 8").
  The JSON keeps its own order and pair ids.
- **Search:** finds text in both decks, in unchanged slides too, so a
  figure left behind in the later deck shows up; commas in figures and case
  do not matter. It can be limited to changed text (Alt+C). Text in slide
  images and charts is not found.
- **Slides:** each pane shows its slides in aligned order; an inserted or
  deleted slide has a hatched placeholder opposite it, and moved slides
  are marked. The report opens with the "changed slides only" switch (O)
  on, so unchanged slides are hidden until it is turned off, a search of
  the whole deck runs, or a link names one; when no slide changed it
  starts off. A shown unchanged slide starts collapsed to its heading
  (`<details>`); it opens on click, when the slide list jumps to it, when
  a search steps into it, or with the "expand unchanged" switch. In the
  slide list, a run of two or more unchanged slides is one line until that
  switch is on.
- **With PowerPoint:** changed slides are exported as images and changed
  shapes are outlined over them, placed from their geometry scaled by the
  slide size. Outlines need the resolved geometry: inherited placeholder
  positions and group transforms (`chOff`, `chExt`) applied.
- **Without PowerPoint:** a schematic slide, shape outlines at their
  positions with their text, with a warning naming the fallback.
- **Differences on the slides:** there is no separate change list. Every
  change is drawn where it sits on both slides: a changed shape, paragraph
  (changed words marked), or table cell (the table is drawn as a grid from
  `gridCol` widths, `tr` heights, and spans) is outlined in its status
  colour; a mark that shows only formatting is grey and dotted, and one
  that shows only position or size, with or without formatting, is violet
  and dashed. Changes with no place on the slide (notes, comments, deck-wide
  objects) are listed under the slide. Differences are numbered across the
  report, with the number on both slides (a table has one tag for its
  cells): `j` and `k` step through them across slides, with Shift
  to the first one on the next or previous changed slide (keycaps under the
  slide list name the keys), and hovering one lights it and its
  counterpart and shows both values
  ("81 → 941") and changed properties in a card, which a click pins so its
  text can be selected and copied (C copies it all; clicking alone does not
  copy, as it would replace what the reader had on the clipboard). A long changed text is
  shown there once, with removed words struck and added ones marked where
  they sit and long unchanged stretches cut to their ends, and so is a text
  whose format or place alone changed; a text rewritten too far to mark its
  words shows both versions. When a changed paragraph's, table cell's, or
  notes paragraph's two texts are each one number (2026-12-17, as xldif v0.3.0 does for
  numeric cells), the card adds 차이 and 증감률: the difference in the
  texts' own currency sign, separators, decimals, and unit (`+66억원`; in
  percentage points between percentages, `+1.5%p`), and that over the
  base's magnitude (none for a base of 0). Negatives may be written `-`,
  `−`, `△`, or in parentheses; a number in a sentence, two different units,
  dates, periods (`2024년`, `3분기`, `1Q`), bare years (`2024`), and chart
  values get none. The change data is
  embedded as JSON in the page; the JSON contract is unchanged.
- **Size:** only changed slides carry images; unchanged ones are listed.
  Image size and export time are measured in M4 before limits are set.

## Milestones

Each milestone ends with `python scripts/check.py` green: fmt, clippy
pedantic, tests, and a CLI smoke run.

- **M0 Scaffold and survey.**
  - Survey existing tools (GitHub, commercial libraries, PowerPoint's own
    Compare) and record the result under "Build or reuse".
  - Workspace, `AGENTS.md`, `ARCHITECTURE.md`, `README.md`, `TODO.md`,
    `.gitignore` covering `fixtures/private/`, and `scripts/check.py`.
  - The fixture builder (XML parts into a minimal deck) and a PowerPoint
    COM script that saves invented decks for `fixtures/powerpoint/`.
- **M1 Reader, slide alignment, and text.**
  - `reader`, `model`, `inspect`, `text`, and `compare` over slides and
    text, JSON and `--format text`.
  - Done when: text parity with python-pptx on every fixture and the
    private corpus; fixtures with inserted, deleted, moved, moved-and-edited,
    and duplicated slides give exactly the expected alignment; a deck
    against itself shows nothing; swapping the files mirrors.
- **M2 Shapes and objects.**
  - Shape pairing, geometry with tolerance, tables, pictures, charts'
    cached data, notes, comments, sections, hidden slides, direct
    formatting, computed content counted apart.
  - Done when: a variant fixture for each kind gives exactly the expected
    changes, and a private-corpus smoke run passes printing counts only.
- **M3 Inheritance.**
  - Effective formatting and geometry through layouts, masters, and the
    theme; layout, master, and theme changes.
  - Done when: a PowerPoint COM oracle script (`TextRange.Font`,
    `Shape.Left/Top/Width/Height`) agrees with the resolved values on the
    PowerPoint-saved fixtures and the private corpus.
- **M4 HTML report.**
  - Schematic rendering first, then PowerPoint slide images with outlines.
  - Done when: reports for the fixtures are checked in a browser
    (navigation, synced scrolling, details, mobile width), and a structure
    test asserts no external URLs and the size limits.
- **M5 Skill and release.**
  - The `pptdif` agent skill with evals, and a Windows x64 release
    workflow, as in xldif.

## Risks to watch

- **Reordered and edited slides.** The second pairing pass must not pair
  unrelated slides that merely share a layout and boilerplate (footers,
  logos, disclaimers). Boilerplate that repeats on most slides may need to
  be dropped from tokens.
- **Shape identity across decks.** Slides copied between decks get new
  `cNvPr` ids; pairing then rests on placeholders and content.
- **Inheritance correctness.** Seven levels, each optional; prove each on
  PowerPoint-saved files before relying on it.
- **Overlay accuracy.** Rotated shapes, nested groups, and inherited
  positions all move outlines; check them against exported images.
- **PowerPoint automation.** Protected View, modal dialogs, a deck already
  open, and export speed. Each failure is `powerpoint_failed` with a hint,
  never a hang.
- **Report size.** Slide images embedded as data URIs can make a large
  deck's report heavy.
