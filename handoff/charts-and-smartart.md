# Charts and SmartArt: the open findings and how to fix them

For the branch `handoff/charts-and-powerpoint`. The findings, with the cases that
show them, are in
[review-charts-and-smartart.md](review-charts-and-smartart.md). The designs below
are decided and not built. Line numbers are those of `52a57d2`.

## 1. `box.with` instead of `box.withPrevious` (findings 1 and 5)

`box_properties` in diff/text.rs (from line 381) and `paragraph_changes` in diff.rs
(from 1033). No release had the property.

Pair the boxes first: among all pairs of a base box and another box that share a
paired line, take them greedily, first those whose first paired line is first in
both boxes, then by the number of lines, then in order. A line whose two boxes
aren't such a pair gets `box.with`: the first other paired line of its box on each
side, `null` where it is alone. Where both read the same, add the box's number.

- `[Plan, Budget] [Build] [Close]` => `[Plan] [Build, Budget] [Close]`: only
  Budget, `"Plan" => "Build"`.
- `[A] [B]` => `[A, B]`: B, `null => "A"`. The reverse: `"A" => null`.
- Lines swapped in a box, or a line removed beside another: nothing.

It goes on the paragraph's `text` change, as `link` and `fields` do there (a
paragraph that is the same otherwise becomes `changed`), so that the report shows it
from the start. `box.…` for what was done to a box by hand stays `format`. Update
the Korean word in html.rs (for example `같은 상자의 다른 글`), comparing.md, and
tests/smartart.rs.

## 2. Plots of a combined chart (findings 2 and 3)

`said_of_plots` in diff/charts.rs. With one plot on each side all stays as it is.
Otherwise a plot is named by its kind, the second of a kind with its number:
`barChart.gapWidth`, `barChart[2].labels`. `paired_plots` pairs the n-th of a kind
with the n-th, so the name is right for both sides.

- Two plots of one kind: the differences under that name.
- Two of different kinds, paired by position: each difference becomes one or two
  properties, `lineChart.labels: X => null` and `areaChart.labels: null => Y`, so
  that it is true whichever deck comes first.
- A plot that only one side has: what one reads off it (`about`, not its looks), at
  least `grouping` and `labels`.

`property_word` in html.rs needs the kinds in Korean (막대형, 꺾은선형, 원형, 영역형,
분산형, 방사형, 도넛형, 거품형, 주식형, 표면형, and so on). Also comparing.md, and the
test `the_plots_of_a_combined_chart_compare_by_their_kind` in tests/charts.rs, where
`ends_with(wider)` hides a wrong name.

## 3. Small ones

- Finding 4: a plot's `marker` only exists in a line plot, so it goes for two plots
  of different kinds. `can_have` stays as it is for series.
- Finding 6: leave out `autoTitleDeleted` where exactly one side has a title and the
  other says 1 (in `Says::chart`). Words for `autoTitleDeleted` (자동 제목 없음),
  `automatic` (자동), and `blank` (빈 글자). `title.automatic` in comparing.md.
- Finding 7: take `majorUnit`, `majorTimeUnit`, `tickLblSkip`, and `dispUnits` out of
  `axis_can_have`, so that they are said: which labels an axis shows is content. For
  the rest one sentence in comparing.md beside "What another kind of chart doesn't
  have".
- The old fault 6, a long label over many points: `TEXT_COST` 16 => 4
  (reader/chart.rs). With 20,000,000 records a deck then holds at most 80 MB of
  repeated text instead of 320. The test `repeated_text_costs_what_it_takes` should
  run with the default limits.
- In the text listing an empty box that is removed ends in nothing: say
  `(empty box)`.
- Tests that are missing: a line plot against scatter and radar; a line that moves
  under the only line of another box; `title.automatic` in the report; blank lines of
  several lengths in `a_blank_paragraph_that_shows_is_compared`.

## How the boxes of a SmartArt work since `e9b2d1b`

`Paragraph::within` (model.rs) names the box a paragraph is in: its number, whether
it is empty, and what is said of it. An empty box is one paragraph without runs, or
its blank paragraphs that show. `blank_lines` in diff.rs pairs in each gap first what
is alike from both ends, then empty boxes and boxes whose text only one side has
(same level, same look, one of the two empty), then blanks by order, then blanks of
the same text anywhere (`of_one_length`). `box_properties` in diff/text.rs compares
what is said of two boxes once for each pair of numbers (`box.…`).

Left unsaid on purpose: that an added line went into a box that has others. An empty
box that moves past a text reads as removed and added.

## After the fixes

1. Break the new code on purpose, one place at a time, and add a test for each break
   that nothing notices (`tools/tests/mutate.py`). Of ten breaks in the code of the
   boxes six were caught and four never ran: blank lines of an empty box kept, texts
   not taken out when a box is filled, two texts paired as boxes, an unseen box not
   asked about.
2. Compare the build before the fixes with the one after over the revisions
   (`tools/revisions/twobuilds.py`): a change on a deck without a chart or SmartArt
   needs a reason. Then `onpage.py`, and the cases in `tools/cases/charts`.
3. A short review of `output.rs` and the PowerPoint part by somebody who didn't write
   them: what could lose a file or disturb a PowerPoint that the user works in.
   Suspected and not looked into: two sessions of Windows with different temporary
   folders don't share the lock but do share PowerPoint, and a network share may
   report a write error only on closing.
4. `python scripts/check.py`, Rust 1.89, then main. Look at the run on Windows: the
   scripts meet Windows PowerShell 5.1 there for the first time.
