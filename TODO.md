# TODO

Open work. [PLAN.md](PLAN.md) holds the decisions and milestones; this file
holds what is left. Remove an item when it lands.

## Next

- **Formatting not resolved:** what a table style gives each cell (a changed
  style, option, or background is one change on the table). A shape style
  (`p:style`) compares as written: what the theme gives for it is not
  resolved, except for its line, and that only to tell whether what a shape
  writes about its line says anything new.
- **Alignment on real decks.** Check inferred pairs across more templates
  and languages, especially repeated tables, split slides and decks where
  unrelated slides share the same header or logo. Check multi-level
  headings and transposed tables separately. The strict alignment uses
  first-row headings and cannot infer all changes of orientation.

## Audit, 2026-12-24

"Reproduced" means seen with a release build on invented decks. Everything else
was found by reading and needs reproducing before it is fixed. Each fix gets a
regression test, or a note here on why it waits. Numbers are never reused; a
missing one has landed.

### Reproduced: wrong or noisy results

20. **One box put in a deck that a program wrote** (ids and names counted from 1)
    gives one added shape and a false text change for every box after it.
    `pair_shapes` takes the same id and name ahead of the same content.
21. **Two lines without text whose ids and names are new** read as two removed
    and two added, though they stand in the same place.
22. **Groups.** `group: "Group 1" => "Group 1"` when only the group's id is new,
    and a moved group with a new id shows only that its member changed groups.
23. **Another master before the first**, as pasting slides with their formatting
    can leave. Masters have no name in the file, so they pair by their place:
    every slide reads as on another layout, and all layouts as removed. The
    theme's name tells them apart.
24. **Blank cells** count as something two table rows share, so a line that
    replaced another reads as that line changed (`Travel => Training`).
28. **A renamed section** reads as one removed and one added.
31. **A long slide without a title, every paragraph of it edited,** reads as one
    removed and one added. Only the pass for rewritten slides pairs it, and that
    gives up on a deck with more than 1 MB of text.
32. **`alignment_fallback` on such a deck** in which any slide was replaced. Only
    that pass is left out, but the warning says that slides were paired near
    their positions.

55. **A slide that holds nothing but a picture** reads as one removed and one
    added when the picture is replaced. One line of text beside it is enough
    for the two to pair.
57. **Rare cases that a review left:** the order of two elements with different
    names inside something pptdif has no field for goes unsaid. A link to a
    slide that is not in the show gives the name of its part, and a section
    that lists a slide the deck lacks says nothing of it. The picture of an
    object that PowerPoint 2007 wrote compares by its image, and not by its crop
    or outline in the VML drawing. An animation of one box of a SmartArt keeps
    PowerPoint's id of the box, so another id is listed as a difference, and
    which box it is can't be read from it (one of the 719 public decks has such
    an animation). No PowerPoint-saved deck seen so far has the first three.

### Reproduced: hostile input, speed, and memory

34. Groups nested 240 deep overflow a stack of 1 MB, which is what Windows gives
    the main thread: pptdif ends without an answer. 250 are refused cleanly.
35. 40,000 comments on one slide in another order take 9.8 s; the time grows
    with the square of their number.
36. A table of 1,000 rows and 900 columns, every other cell edited, gives a
    report of 413 MB and takes 16 s and 3 GB.
37. The report's script places the number tags by trying each spot against each
    tag: a slide with 500 changed boxes answers after 6 s, one with 2,000 after
    101 s.
56. A video is read into memory whole to be hashed: two decks with 900 MB of
    video each take 2.2 GB and 4.7 s. Waits for `dif-core` to give a member of
    the archive in pieces, which is a change in xldif's repository.

### Reproduced: the command line

38. `-o` naming a folder says that the output exists and offers `--force`, which
    then fails after the whole comparison. A folder that doesn't exist is also
    noticed only then. `--force` writes over the old report in place, so a write
    that fails leaves neither.
39. The text listing prints the state of layouts, masters, and sections as
    `OnlyBase` and `OnlyOther`, and of slides as `removed` and `added`.
40. Two decks of one file name have the same warnings, and nothing tells whose
    each one is.
41. `text` doesn't say that a slide is hidden.

### Reproduced: the report

42. A formatting change shows what the file says (`solidFill{schemeClr(val=
    accent2){lumMod(val=75000){}}}`, `ln(w=19050)`), which its readers can't read.
43. A chart is an empty box. Its title, kind, and figures are not shown.
44. A changed master, layout, or text style shows whole levels as JSON where one
    size changed, and the master is called `#1`.
45. It has no content security policy, so nothing holds a mistake in escaping.
46. Nothing in the checks runs its script.

### Found by reading only

47. PowerPoint opens a copy named `deck.pptx` whatever the deck was. It may
    refuse a `.pptm`, a template, or a show under that name.
48. The script that drives PowerPoint doesn't turn macros off
    (`AutomationSecurity`), so a deck's own code may run while it is drawn.
49. When the time limit ends PowerShell, PowerPoint may keep the copied deck
    open, so the copy stays in the temporary folder without a word.
50. The limit is 300 s whatever the number of slides, and one missing image
    drops all of them.
51. Members of a rotated or flipped group are drawn as if it were not.
52. The report reads warnings back from their English sentences.
53. Comments in the code describe an older state: `model.rs`'s header, the note
    on equations in `read_text_body`.

Ordinary large decks are fine: two decks of 500 slides with 10 boxes each, half
of them edited, take 0.41 s and 60 MB, and their report 0.61 s. Checked and fine
too: 5,000 replaced slides, 20,000 boxes with one text, 80,000 paragraphs of
which every other one is new, one paragraph of 200,000 words, a tolerance that is
no number, an output path that links to a deck.

## Verification

- **The next release.** The workflow's checks of the tag and of the packaged
  `pptdif.exe`, the C runtime linked in, and the notices have not run at a
  tag yet: watch the `build` job. Then upgrade from v0.0.18, whose own rules
  the archive has to meet.
- **An upgrade on Windows with `dif-cli`.** v0.0.18 and before upgraded with
  code of their own. Once the release after v0.0.18 has a successor, run
  `pptdif upgrade` from it and check that the executable matches the
  published archive's.

Facts the code relies on that no PowerPoint-saved deck has shown yet:

- which marks PowerPoint writes on its own. Save a deck twice without a
  change: `compare` must list nothing. If it does, that place belongs on the
  list in `node.rs`;
- a modern comment that is resolved or closed (`status`, `complete`), or
  pinned to a shape, a text, or a table's cells (`deMkLst`, `txMkLst`, and
  their like; `sldMkLst` was observed). What it is pinned to doesn't count;
- zooms, which name slides and sections by their ids (`sldZmObj`,
  `sectionZmObj`, `summaryZm`), and links that start a custom show
  (`ppaction://customshow?id=`);
- ink (`p14:contentPart`);
- the margins of a table cell that writes none, taken from the schema's
  defaults;
- that a line without a fill, after the theme's, isn't drawn whatever its
  width and dash, and that lines join round where nothing says how;
- when PowerPoint rewrites the autofit values (`fontScale`,
  `lnSpcReduction`);
- the content type of a macro-enabled template (`.potm`);
- newer charts other than the funnel and the waterfall: a treemap, sunburst,
  histogram, Pareto, box and whisker, or map follows Microsoft's schema for
  them (MS-ODRAWXML);
- how PowerPoint reads a chart that leaves out a setting for which the standard
  gives no answer (`autoTitleDeleted`, `plotVisOnly`, what a label shows).
  Writing one out is listed. When PowerPoint saved charts that python-pptx had
  written, it added some of these;
- a link on a box of a SmartArt (`a:hlinkClick` in `dgm14:cNvPr`), and whether
  PowerPoint gives the boxes new ids (`modelId`) when it lays a SmartArt out
  again. The ids don't count.

Observed in decks that PowerPoint saved:

- `fixtures/powerpoint/powerpoint-saved.pptx` (2026-11-26), asserted in
  `crates/pptdif/tests/powerpoint_saved.rs`: `show="0"` on hidden slides,
  `<p:timing>` only on animated slides, sections in the `p14` extension
  listing `sldId` ids, modern comments, and the `graphicData` URIs for
  tables, charts, and SmartArt.
- `powerpoint-styled.pptx` (2026-12-14): table style ids and names, style
  options, table and cell fills, merged cells, shape styles, and
  placeholders without a fill or line whose master has one.
- A paragraph's own `a:defRPr` added by hand (2026-12-14): PowerPoint applied
  its size and bold after the run's own properties and before the list style.

Observed in public test decks that PowerPoint 2007 to 2024 saved
(2026-12-24). None is in this repository. They are in
`test-data/slideshow` of [Apache POI](https://github.com/apache/poi) at
`fbc5252`, and, marked LO, in
[LibreOffice's core](https://github.com/LibreOffice/core) at `1f5b19a`:

| Fact | Deck |
| --- | --- |
| A block with choices (`mc:AlternateContent`) around a transition, an equation, or a newer chart | `bug64693.pptx`, `import-mce.pptx` (LO), `funnel-pp1.pptx` (LO), `forum-mso-de-138303.pptx` (LO) |
| The same around an object or a control, whose picture is only in the `Fallback` | `bug62513.pptx` (embedded), `bug54570.pptx` (linked), `activex_checkbox.pptx` (LO) |
| A control has no frame: its place and name are in that picture | `activex_checkbox.pptx` (LO) |
| PowerPoint 2007's object and control, whose `spid` names a shape in the VML drawing: by `id`, or by `o:spid` where the shape has a name, which every control has | `45541_Footer.pptx`, `PPTWithAttachments.pptm`, `keyframes.pptx` |
| Around a control's picture in that drawing, `<![if gte mso 9]>` and `<![endif]>`, which isn't XML | `keyframes.pptx` |
| Legacy comments, one `p:cm` each, and a reply that names its `p15:parentCm` | `45545_Comment.pptx`, `sections-replies-saved-by-powerpoint.pptx` |
| A video or sound named twice, both times the same file | `EmbeddedVideo.pptx`, `EmbeddedAudio.pptx` |
| A transition's look as one element, and a link to another slide | `51187.pptx` |
| A page's own colour map, all twelve colours | `60810.pptx` (slide), `ArtisticEffectSample.pptx` (layout) |
| Links to the last slide, with a tooltip, and on mouse-over | `tdf141704.pptx` (LO), `customGeo.pptx`, `keyframes.pptx` |
| Cell borders | `2411-Performance_Up.pptx` |
| The formatting of an equation's characters (`a:rPr` inside `m:r`) | `import-characters.pptx` (LO) |
| Embedded fonts | `placeholder-layout-color.pptx` |
| The password to modify a deck (`p:modifyVerifier`) | `tdf144943.pptx` (LO) |
| The content types of `.pptm` (with `vbaProject`), `.potx`, `.ppsx`, and `.ppsm` | `PPTWithAttachments.pptm`, `bug59273.potx`, `testPPT.ppsx`, `testPPT.ppsm` |
| Custom shows | `tdf125071.pptx` (LO) |
| SmartArt: an assistant (`asst`), and boxes that hang to one side (`hierBranch`) | `Horizontal_Organization_Chart.pptx` (LO) |
| SmartArt: text on the connector to the next box (`sibTrans`) | `cool15967_BasicProcess_ConnectorText.pptx` (LO) |
| SmartArt: a box moved or resized by hand (`cust…` on a point of type `pres`) | `bnc870233_2.pptx` (LO) |
| SmartArt: from right to left (`dir`), a background, a line around it, pictures in its boxes | `smartart-dir.pptx`, `Bar_List.pptx`, `smartart-tdf134221.pptx`, `smartart-picture-strip.pptx` (all LO) |
| SmartArt: a point in a block with choices | `tdf131553.pptx` (LO) |
| A chart point with its own number format | `aascu.org_workarea_downloadasset.aspx_id=5864.pptx` |
| A paragraph's own `a:defRPr` with attributes | `45541_Footer.pptx` |
| `fontScale` with `lnSpcReduction` | `60810.pptx` |
| The field types `slidenum`, `datetimeFigureOut`, and `datetime1`, `4`, and `5` | in 503 decks |
| An empty timeline, a background's empty `effectLst`, and `textNoShape` | `2411-Performance_Up.pptx` |
| A placeholder without a position takes the layout's, and the master's where the layout has none: PowerPoint's own picture of the first slide shows the text there | `SampleShow.pptx`, `2411-Performance_Up.pptx`; `bar-chart.pptx`, `bug65523.pptx` |
