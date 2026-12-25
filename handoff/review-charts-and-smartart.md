# Second review of charts and SmartArt

Of the commits `f9c9554`, `1f7cd89`, and `e9b2d1b` on `handoff/charts-and-powerpoint`, word for word. All seven faults are open. The decided fixes are in [charts-and-smartart.md](charts-and-smartart.md).

**Seven of the nine old faults are gone, and two are partly left (6 and 8).** I found three new false statements and four other faults. The scripts are in `tools/cases/charts`; README.md says how to run them. Code paths are under `crates/pptdif/src`.

# Faults, worst first

1. **A line moved to another SmartArt box is described falsely** (`g10.py`, `g12.py`). New with e9b2d1b.
   - Pair: `[Plan, Budget] [Build] [Close]` => `[Plan] [Build, Budget] [Close]`.
   - It prints `text moved Build`, Build `box.withPrevious: null => "1"`, and Budget `"1" => null`.
   - All of it misleads: Build is still first in its box, and Budget still shares one. By comparing.md this reads as one merge and one split. It should say only that Budget moved.
   - It happens when the target box has one line, or as many as stay behind: 14 of 108 single-line moves tried.
   - Where: diff/text.rs:397-416. The moved line counts last, so the wrong line is taken as first in its box.

2. **What a new or removed plot says goes unsaid** (`g8.py`, `g1.py`). It was there before.
   - Move series C and D to the secondary axis. The output is the same whether they are clustered or stacked to 100 %: `kinds: ["barChart"] => ["barChart","barChart"]`, the new axes, and `secondaryAxis`.
   - Labels set on the plot go unsaid too: C and D as stacked lines showing values print only their `kind`.
   - It should print the new plot's `grouping` and `labels`. comparing.md exempts only what another kind can't have.
   - Where: `said_of_plots`, diff/charts.rs:318, which visits only paired plots.

3. **`plot[2]` can name the wrong plot** (`g1.py`, `g11.py`). New with 1f7cd89.
   - Bars primary and line secondary => line primary and bars secondary, gap 150 => 50, prints `plot[2].gapWidth: "150" => "50"`. In the base the bars are plot 1.
   - The other way round, labels taken off the line read `plot[2].labels: "shows=value" => null`. In the base, plot 2 is the bars, which never had labels. The report says `plot 2 데이터 레이블`.
   - The number comes from whichever deck the comparison ran from, which a hash decides, and nothing says which.
   - Where: diff/charts.rs:322-326. The plot's kind, or both numbers, would settle it.

4. **Line to scatter or radar says the markers went** (`g8.py`, `p1.py`). New with 1f7cd89.
   - It prints `format marker: "1" => null` (report: `표식 1 → (없음)`), also for LINE_MARKERS => XY_SCATTER from python-pptx, where both have markers. The reverse reads as markers added.
   - Only a line plot has this `c:marker`; 7 of 11 line plots in the public decks do.
   - Where: `can_have`, diff/charts.rs:120. It is right for a series and wrong for a plot.

5. **Merged or split boxes are hidden when the report opens** (`g14.py`). New with e9b2d1b.
   - `box.withPrevious` is a `format` change, so `is_formatting` (html.rs:1051) hides it until F is pressed, unless formatting is all that changed.
   - With one word changed elsewhere, the reader isn't shown that two boxes became one.

6. **Titles: said twice, and in raw words in the Korean report** (`g13.py`, `g9.py`).
   - Taking a title off prints `title: "Sales" => null` and `autoTitleDeleted: "0" => "1"`. Of 94 public charts, 51 have a title with 0 and 29 have none with 1, so nearly every added or removed title says it twice. It was there before.
   - The report shows `autoTitleDeleted` and `제목 automatic: (없음) → 1`. `property_word` lacks both, and `blank`. The second row is new with 1f7cd89.

7. **A category axis turned into a date axis loses its units** (`g7.py`). New with 1f7cd89.
   - With labels every 3 months it prints only `categoryAxis.type: "category" => "date"`. Before, `majorUnit: null => "3"`, `majorTimeUnit`, and `tickLblSkip` were listed.
   - The commit message covers this. comparing.md doesn't: it exempts only another kind of chart.

# The nine old faults

1. Kind and axis changed together: gone, for newer charts and older => newer too. Faults 2 and 7 are neighbours.
2. Merged and split boxes: gone. They are said, but see faults 1 and 5.
3. A coloured box losing its colour: gone, also with a new colour, a new first line, or an empty box.
4. `title` twice under one name: gone. See fault 6 for the second name.
5. An empty box that moves: gone. It reads as removed and added, as the commit says.
6. Costs: **partly left.** Axis ids (80,000 in 0.1 s of CPU), the long id (14 MB), the many series (17 MB), and 40,000 kinds (0.3 s) are fixed. The long outer label is not (`g6.py`): two 69 KB decks with a 100 KB label over 3,000 points still take 670 MB, the same as before. At 4,000 points it is refused, after 360 MB. `TEXT_COST` in reader/chart.rs allows about 320 MB per deck.
7. Numbers with other digits: gone for categories, X values, bubble sizes, and error bars. `0%` against `0` on an axis is now said.
8. Title back to automatic: **gone in the JSON**, but `title.automatic` is explained nowhere in comparing.md and is raw in the report.
9. An added series with its own categories: gone. It carries `categories` and `values`.

# Tests that wouldn't notice

- charts.rs `the_plots_of_a_combined_chart_compare_by_their_kind` checks `ends_with(wider)`, so a wrong plot number passes (fault 3).
- charts.rs `repeated_text_costs_what_it_takes` runs with 100,000 records, not the default limit (old fault 6).
- Tested nowhere: what an added plot says; line against scatter or radar; a line moved under the only line of another box; the report's word for `title.automatic`.
- The new blank-line rule has no test of its own. `a_blank_paragraph_that_shows_is_compared` has no case with lines of several lengths, where old and new differ.

# Suspicions

- The same combined chart with its plots written in the other order reads as all series changing axis (`g1.py`). It was there before, and I know of no program that does this.
- In the text listing, an empty box that is removed ends in nothing, so a reader may not see what went.

# Checked and in order

- **Mirroring:** 25 real steps with chart or SmartArt changes (3,667 changes), and 1,241 random edits of charts and boxes on the debug build. No panic, all mirrored, and no box edit went silent.
- **Public decks:** all 155 with a chart or SmartArt say nothing against themselves; one is refused with an error.
- **Decks without either:** 217 real pairs give the same changes as before, except one `lineStyle` entry that belongs to cc64b71. I left out the content of moved entries, which another change altered.
- **SmartArt:** boxes of a new diagram filled in any order, a middle box deleted, boxes swapped or rewritten and recoloured, a diagram copied on its slide.
- **Blank lines:** 17 cases, none worse. Two are better: a longer line put first, and the middle one of three deleted.
- **Hostile input:** 20,000 blank lines, empty boxes, split lines, or plots stay under 0.5 s of CPU.

Not done: I didn't open the report in a browser (I read its HTML and data), run the tests, or save decks from LibreOffice, Google Slides, or Keynote.
