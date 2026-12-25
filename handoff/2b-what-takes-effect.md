# Item 2b: what takes effect

This is the brief as it was written during the run, before any of it was built, except where it says otherwise. Paths under `tools/` are those of this folder. "The revisions" are the 541 pairs that [README.md](README.md) describes.

State: point 1 is done (`cc64b71`, on both code branches). The rest is not begun.

# Goal

pptdif lists what differs between two decks as it takes effect. A review of the last round, and 541 pairs of consecutive revisions of real decks, found where that isn't so yet: differences that go unsaid, a value that is wrong, things listed though nobody could see them, and small files that take long. All of it was reproduced on the build before item 2. Fix it.

The rule behind every point: a value written down though it would be so anyway says nothing, a value without effect says nothing, everything else is said, and "before" and "after" are the values in effect. What doesn't count stands in `UNCOUNTED`, `DEFAULTS`, or `UNREAD`, with its reason, in comparing.md in a user's words, and in the lists of tests/unsaid.rs and tests/defaults.txt, which are written apart from the code.

# Faults

1. **Done**, "Say when a shape's style draws its line in another way": what a line is painted with has the style's colour now, and `lines_differ` in diff/objects.rs decides for `line` and `lineStyle` alike.
2. **The text of a shape with a style has the wrong "before".** `p:style/a:fontRef` gives a shape's text its font and colour: PowerPoint draws the text of a new blue rectangle in `lt1` though the deck's default style says `tx1`. pptdif doesn't resolve that. Making such text white lists `color: tx1 => FFFFFF`, though it was white (`tools/cases/2b/n1.py`, first cases; run it as README.md says). Let the style's font and colour join what a slide's text inherits: after the shape's own list style and its placeholders', before the presentation's default style. `major` and `minor` are `+mj-…` and `+mn-…` for all three scripts. Then a changed `fontRef` shows as the `font` and `color` of the text, and `fontStyle` goes for shapes on slides. On layouts and masters, whose shapes compare as written, it stays. A `fontRef` of `minor` without a colour, which LibreOffice writes on every shape, then says nothing (579 times in 5 of the revisions). `Question` in inherit.rs caches by address, so what it asks about must not move.
3. **Text in table cells** isn't resolved, so `b="0"`, `i="0"`, or `marL="0"` written in a cell is listed against `null` (`tools/cases/2b/a1.py`). A table's style can give text only bold, italic, a font, and a colour (`a:tcTxStyle`). All else comes from the presentation's default style at the paragraph's level, then the format's defaults: resolve it, so that a cell says `18pt => 12pt` and not `null => 12pt`. The four stay as written where the table has a style, and are resolved as well where it has none.
4. **A table without a style** has nothing that a cell could turn off: `<a:noFill/>` as a cell's fill and a border that isn't drawn say nothing there. In any table, two borders that aren't drawn are the same whatever their width (`tools/cases/2b/a12.py`; `cell_look` in reader.rs keeps the width unless the style's borders are plain).
5. **`--tolerance` misses lengths.** It should also cover where a control is (`placed`, `placed_by_style`: "10" against "10.2" is listed, see `a6.py`), a group's `childFrame` (`a15.py`; `geometry_properties` asks only whether they differ), the insets and column gap of a text box (`lIns`, `tIns`, `rIns`, `bIns`, `spcCol`), a paragraph's margins and indent, and a cell's margins. Google Slides writes 91425 for 91440 and LibreOffice 90000, on every shape: 445 of 1,075 changed insets differ by less than half a point. Letter spacing and the space before and after a paragraph have finer steps, so there it is a 25th of it (0.02 pt by default; LibreOffice turns 300 into 299). `--tolerance 0` still lists every one of these. Say so in comparing.md, `--help`, and README.md.
6. **Three slow cases**, each quadratic: `tools/cases/2b/slow.py` with `blank 10000` (36 KB, 4.4 s; `blank_lines` in diff.rs looks for an equal text by going through all that are left), `vml 4000` (67 KB, 1.4 s; `drawing` in reader.rs goes through all of the page's drawings for each control), and `props 60000` (180 KB, 4.4 s; `Formats::replaced` in diff/text.rs looks each property up in an unordered list). Each should take about as long as reading the file. Look for the same shape of loop in the code around them.
7. **Memory.** 150 slides that name one theme override of 3,000 settings (186 KB) take 150 MB, because `finish_page` copies the settings into each slide. Keep them once.
8. **A drawing of PowerPoint 2007 that is empty, or that ends inside an open condition**, drops the pictures of the page's objects without a warning (`a13.py`, "vml empty" and "vml condition open"). It should warn as an unreadable one does.

# What is listed though nothing looks different

Counts are changes in the 541 revisions, before item 2.

9. A transition without an effect: `spd` and `dur` say nothing then, `advClick`, `advTm`, and a sound still do. LibreOffice and ONLYOFFICE write one on every slide (92 slides).
10. The colour, font, size, and first number of a bullet where the paragraph has none in effect (`bullet: none`). They stay on layouts and masters, which lend them. And a bullet size of 100% is `text` (`buSzTx`).
11. `lvl` on a level of a list style (`<a:lvl1pPr lvl="0">`), whose name says the level (139).
12. An element that says nothing when it holds nothing: `fillRect` in `stretch` (66), `alphaModFix` (12), `lum`, `hsl`, and `tint` on a picture, and a clip's `trim` and `fade`. `a:blipFill`'s `dpi="0"` is what the standard says for a missing one. `rotWithShape="1"` on a picture (49): pictures turn with their frame anyway. On a shape's fill leave it: what a missing one means there is not known.
13. `ph@hasCustomPrompt`: the prompt's text compares on the layout, and the flag matters only while editing.
14. A placeholder's outline compares as written, its fill and line as they take effect. `outline: null => "rect"` is listed where a slide writes the rectangle that its layout gives anyway (10 in 7 decks). Resolve the outline together with its `adjustments` as well: the slide's, else the layout's, else the master's, else `rect`. On layouts and masters what is written still compares.
15. Equations. PowerPoint splits the runs of one differently each time it saves (`+2` becomes `+` and `2`), and writes an empty `m:rPr` or none: `equation` is listed though the text and its look are the same (26 in 3 decks). Join neighbouring `m:r` that have the same properties, and drop an empty `m:rPr`, before an equation is described or hashed.
16. The outline of letters that writes `cap="flat"`, `cmpd="sng"`, `algn="ctr"`, a solid dash, or a round join (`a9.py`): the same defaults as `Line::leave_out_defaults`.
17. `a16:predDERef` holds the id of another shape, which PowerPoint keeps for itself. `adec:decorative val="0"` and `wrappingTextBoxFlag val="0"` say what is so without them.
18. The font for East Asian text, for complex scripts, and for symbols, where no paragraph on either side has a letter of the kind: 630 changes hold nothing else. PowerPoint writes `cs`, Google Slides all of them, whenever somebody picks a font. Decide by the paragraph, not by the run: "매출 2026" is one stretch today and must stay one. For East Asian fonts leave the property out only where all of the text is ASCII or Latin letters: PowerPoint draws some quotation marks, dashes, and symbols with that font. Say it in comparing.md. Pick the ranges conservatively and name them in the code.

# Documents

19. comparing.md doesn't mention what is skipped of a layout or a master (`preserve`, `userDrawn`, a layout's `type`) and `txBox`: say it, in a user's words, in the group they belong to.

# Acceptance

- A test for each point that fails before the fix. Points of one kind may share a test with a table of cases.
- `tests/unsaid.rs` and `tests/defaults.rs` still walk all places. No entry excuses more than it says: when you excuse a place, ask whether anything else says the same.
- A deck against itself shows nothing, and swapped decks mirror.
- The revisions: `tools/revisions/steps.py EXE OUT.json decks --threads 2` compares all 541 in about a minute and counts what is listed. Compare the build before your work with the one after: what you name above goes or shrinks, nothing else does, and nothing new appears except values that are now in effect. Look at every property whose count grew. The decks are other people's: read them only there, copy none, and quote nothing from them.
- `python tools/decks/run.py` and `tools/decks/pairs.py` on the public decks as their first lines say: every deck equals itself and its python-pptx copy, and no pair fails.
- `tools/speed/perf1.py deck` takes no longer than with the build before, measured at the same time.
- comparing.md, ARCHITECTURE.md, SKILL.md, and TODO.md say what is true now. What nobody has seen in PowerPoint is marked in TODO.md under "Verification": the order of a placeholder's list style and a shape's style (point 2), and that `lvl` on a list style's level is ignored (point 11).
- `python scripts/check.py` passes at the end (once), and `cargo +1.89.0 clippy --workspace --all-targets --locked -- -D warnings` is clean.

# Where the points sit in the code

- 4: `table`, `cell`, and `cell_look(node, plain, look)` in reader.rs. A hidden border keeps its width unless `plain`, which is true for a table without a style or with a plain one (`ornate_styles`), and `cell.fill` takes `noFill` as it is.
- 6: `blank_lines` in diff.rs (the closure `alike` looks through all that are left; rewritten in `e9b2d1b`, so look again), `drawing` in reader.rs (all `vmlDrawing` relationships for each control), `Formats::replaced` in diff/text.rs (`agreed.retain` with a search in a list).
- 7: `finish_page` and `theme_override` in reader.rs.
- 8: `vml_shapes` gives no shapes for an empty text, and `without_conditions` drops the rest after an open `<![if`. An unreadable drawing goes into `self.unread`.
- 9: the `"transition"` branch of `page_element` in reader.rs. The effect is the first child that isn't `sndAc`; without one, `spd` and `dur` go.
- 10: `paragraph_format` in reader.rs (`buSzPct`, `buSzTx` is `text`).
- 11: `levels` in reader.rs, where `lvl` can be taken off before `paragraph_format`.
- 13, 17: `UNCOUNTED` and `DEFAULTS` in node.rs. The test `every_uncounted_entry_has_an_example` wants an example of each entry in everything.rs.
- 16: `leave_out_nothing` in inherit.rs, which runs only where defaults are given (slides, not layouts and masters).
- Tests to build on: `listed` and `sheet` in tests/defaults.rs, `said_of` in tests/differences.rs.
