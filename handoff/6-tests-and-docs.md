# Item 6: tests that would pass while broken, and documents

This is the brief as it was written during the run, before any of it was built, except where it says otherwise. Paths under `tools/` are those of this folder. "The revisions" are the 541 pairs that [README.md](README.md) describes.

State: not begun.

# Goal

Nothing the documents promise can stop working without a test failing, and the documents say what is true. Code changes only where a test you write finds a fault.

# Decided

You may depart from any of this for a good reason. Say so in your report.

**What holds of every comparison** (common/mod.rs, `compare_with`, so that every test and the thousands of edits in unsaid.rs check it)

1. No two changes share an id, those of the deck itself included. The summary counts what the unlimited listing holds, kind by kind. (Both hold on 692 pairs of public decks; no test says so.)

**The JSON** is what other programs read. The library's tests use Rust fields, so a renamed key passes them all: `tablePairs`, `comparedCells`, `interiorCells`, `onlyBase`, `slidesMoved`, `marks`, `hidden`, `section`, and some thirty others stand in no test.

2. One test in tests/cli.rs runs `inspect`, `text`, and `compare` on a pair that has every kind of change and holds the whole set of key paths, with the type of each value, against a list in the test. `tools/tests/keys.py EXE SRC` prints that set and which keys no test names. The names inside `properties` that come from the file format are not part of it.
3. comparing.md, SKILL.md, README.md, and the help name keys, kinds, statuses, warning codes, and error codes. A test (or `scripts/check.py`, if that is simpler) takes them from the documents and expects each in the code or in that list, so a document can't promise what is gone. `tools/tests/names.py` is a start.

**The command line.** The library is tested with these, but nothing notices when the command drops one:

4. `--tolerance` (in points: 0.4 pt is nothing and 0.6 pt is a change, by default and as given), `--align position`, `--kind` for each of its 15 values and for a list of them, `--limit` with its default of 500, `--pretty`, `-o` with JSON and with text (the listing, and the summary on stdout), a deck that is the output by another spelling of its path, for the first deck and the second.
5. The report shows every change whatever `--limit` says, and only what `--kind` selects.
6. The text listing: header line, a change with both texts, with properties, on a cell, a row, a column, a note, a table pair (inferred and replaced), a related pair, layouts and the like, the `omitted` line, warnings last. One line for each record, also when a name holds a tab, a line break, or a control character.
7. The warnings of `compare`: `alignment_fallback` (both sentences), `not_compared` for a file that can't be read, `images_unavailable` off Windows.

**What coverage shows is run by no test** (`cargo llvm-cov`, on the state before item 1's fixes; see which are left, `tools/tests/uncovered.py SRC` lists them from `cargo llvm-cov --json`)

8. An equation (`a14:m`): its text, a changed letter, a changed form. `everything.rs` should have one: PowerPoint writes it as in `oox/qa/unit/data/import-mce.pptx` of LibreOffice.
9. A moved column. A theme override on a page. Templates and shows (`.potx`, `.potm`, `.ppsx`, `.ppsm`) and a package that is something else. A second media file on one shape. The words for emphasis, motion path, action, and media effects, and for `with` and `after the one before`. A size of a thousand bytes or more (`12,288 bytes`). A shape without a name that an effect or a link names. The heuristics in rewrite.rs, grid.rs, and axes.rs that no pair of decks reaches: either a small pair of decks shows what each is for, or it goes.

**Sentences and tests**

10. Match each sentence of comparing.md and each invariant of ARCHITECTURE.md with a test that fails when it is no longer so. Where none does, write it. What can't be tested here goes to TODO.md under "Rules without a test", each with the reason, as xldif's TODO.md has it.

**Breaks put into the code on purpose**

11. `cargo mutants --list --json` lists 2,865 breaks. A script that is lost tried a random sample of them, the quick tests first; `tools/tests/mutate.py` does the same with breaks that one writes by hand. What a sample of FILES found is in "Found so far" below. Write the tests it asks for, then draw another sample of about 150 over the files that items 2 to 5 changed (reader/*, diff.rs, diff/objects.rs, diff/charts.rs, reader.rs, html.rs, html/*, and of the command line commands.rs, output.rs, warnings.rs, and powerpoint.rs with `-p pptdif-cli`), and close those gaps too. A break that changes nothing anyone can see is no gap: say which and why. TODO.md says what was not sampled.

**Documents**

12. (53) Comments in the code that describe an older state: `model.rs`'s header, the note on equations in `read_text_body`, and what you come across.
13. README.md: `inspect` says whether a slide has notes, it doesn't count them (also in the help); people don't "will read" the report, they read it; the paragraph on `compare` is one wall of 60 lines, and most of it stands better in comparing.md: keep what a reader needs to choose a command, and link the rest. Every command in README.md, SKILL.md, the references, and the help runs as written.
14. PLAN.md's status says M0 to M5 and the audit; what it says about the run of 2026-12-24 becomes what is true at the end of it. ARCHITECTURE.md's list of test files is complete. TODO.md holds only what is open.

# Found so far

A sample of 144 breaks in `68500d8` (12 each in diff/text.rs, values.rs, deck.rs, grid.rs, axes.rs, rewrite.rs, views.rs, inherit.rs, animation.rs, html/number.rs, node.rs, model.rs): 97 caught, 9 don't build, 38 noticed by no test. animation.rs, number.rs, and node.rs had none of these. The line numbers are those of `68500d8`, and tools/tests/results.jsonl has all of it. No test notices when:

- **model.rs:123** a line break inside a paragraph is dropped from its text (the help promises `\n`)
- **views.rs:109, 110, 114** `inspect` counts pictures, tables, or shapes wrong
- **inherit.rs:37** a date, footer, or slide number on a slide no longer finds its counterpart on the master; **136, 137** the theme's fonts for complex scripts are not followed
- **diff/text.rs:356** neighbours that differ in the same way are listed one by one instead of joined; **220** two links on one paragraph; **302** the short cut for paragraphs that are formatted alike; **73, 130** the arithmetic of marks and of the walk along two texts
- **diff/values.rs:95** a shape of a name that others share too is shown by its place; **131** the short cut for equal sets that hold references
- **diff/deck.rs:77** which table style a property is about; **280** which of two pages is the fuller one
- **diff/axes.rs:71, 74** the column headings `명칭`, `납입일`; **269, 276** links that contradict a fixed one, tables without rows or columns
- **diff/grid.rs:94, 160, 168, 170, 216** what counts as an identifier, the weights and the margin between two candidates
- **diff/rewrite.rs:262, 273, 399, 475, 505, 527, 534** eight of twelve: neighbours of pairs, what supports a pair, dividers. These rules came from decks nobody has here. Each needs a small pair of decks that shows what it is for, or it goes: a rule that no test needs costs every reader of the code, and a wrong pair is worse than none.

`Debug` for cells and series (model.rs:291, 333) prints only in failing tests: no gap.

# Acceptance

1. Each test you add fails when what it guards is broken. Show it for a sample of ten by breaking the code.
2. `cargo test --workspace` takes no longer than a minute more than before, and says which part is slow if it does.
3. `python scripts/check.py` passes at the end (once), and `cargo +1.89.0 clippy --workspace --all-targets` is clean.
