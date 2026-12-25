# Item 4: the report

This is the brief as it was written during the run, before any of it was built, except where it says otherwise. Paths under `tools/` are those of this folder. "The revisions" are the 541 pairs that [README.md](README.md) describes.

State: not begun. xldif's report, which this follows in places, is in [cpaikr/xldif](https://github.com/cpaikr/xldif): `crates/xldif/src/html/words.rs` (words), `html.rs` (policy, `MAX_GRID_CELLS`, `MAX_CHANGES`, what it says it left out), and `scripts/report_check.py`. PowerPoint for Mac holds its Korean words in `Contents/Resources/ko.lproj` of the app.

# Goal

A Korean auditor or valuer who opens the report understands every difference in it without knowing the file format, on any deck, in a second or two. Findings 36, 37, 42 to 46, and 51 of TODO.md.

# Decided

You may depart from any of this for a good reason. Say so in your report.

1. **Words (42, 44).** `html/words.rs` puts property names and values as Korean PowerPoint puts them in its dialogs: `solidFill{schemeClr(val=accent2){lumMod(val=75000){}}}` reads `단색, 강조 2, 25% 더 어둡게`, `ln(w=19050)` reads `두께 1.5pt`. The JSON keeps its own values. It reads the canonical descriptions back into a small tree. A text it can't read to its end stays as it is: nothing is ever left out.
   Two names given so far mislead: a highlight reads `강조색`, which is also what an accent colour is called (PowerPoint: `텍스트 강조 색` and `강조 1`), and `글상자` is `텍스트 상자` in PowerPoint. An equation whose layout or formatting changed is listed as its whole tree (`oMathPara{oMathParaPr{…`): say that the equation's form differs and show its text.
2. **Only what differs (44).** A property with parts (a line, a text style by level, a placeholder on a layout) becomes one row for each part that differs: `제목 스타일, 수준 1, 글꼴 크기: 44pt, 40pt`. No JSON is ever shown.
3. **Charts (43).** In its frame a chart shows its title, its kind in Korean, and its figures as a small table, series by category, with the changed ones marked like table cells. The card of a changed series lists the points that differ with their categories, both figures, and the difference as `number.rs` gives it for numbers. A chart too large for its frame shows what fits and says how much it leaves out. Over a slide image the figures stay hidden, as a table's cells do.
4. **Policy (45).** `default-src 'none'`, the one script by its hash, `img-src data:`, no base, no forms. Shapes are placed with `style` attributes, so styles stay inline; with nothing to fetch from, they can't leak.
5. **A bound (36).** Neither the file nor the time grows without end. Take xldif's way: tables beyond a number of cells draw the rows with differences and some context, changes beyond a number are left out evenly by slide and kind, and the report says what is missing, where, and how to see it (`--slide`, `--kind`). The JSON has everything. 1,000 rows by 900 columns with every other cell edited: a file one can open, under 5 s and 1 GB.
6. **Tags (37).** Placed over a grid of taken places, not against each other. 2,000 changed boxes on one slide: the page answers within 2 s, and every key press within 100 ms.
7. **Groups (51).** Members of a rotated or flipped group are drawn where PowerPoint draws them. Compose the transforms: a member's centre goes through the group's scale, flip, and rotation, its own rotation adds to the group's and turns round under a flip.
8. **Warnings (52)** are done, with item 5: `notices` and `without_image` in html.rs make the report's sentences from data (`Presentation::unread`, the marks of `Comparison`, `Images::missing`), and `render` takes `Option<&Images>`. Keep it so. What the report leaves out by point 5 is one more such sentence, and it needs no warning on the command line unless the reader of the JSON would miss something.
9. **A check that runs the script (46).** `scripts/report_check.py` like xldif's: it opens the demo pair's report in a headless Chrome or Edge, once as it is, so that the policy must allow its script, and once driven by keys, and compares what the cards, the counts, the stepper, the switches, and the search say with what they should. scripts/check.py runs it, and says so where there is no browser.

10. **What reading html.rs and number.rs found**, all reproduced:
   - A change on a group is drawn on every group of that slide with the same id, or without one: `Mark::Group` holds the id. Two groups named Left and Right with one id, Left moved, and both are outlined as moved. Give groups a position of their own, as leaves have.
   - A difference on a group that has no position is counted and stepped to, and shown nowhere (`if !group` in `slide_box`). `tools/revisions/onpage.py EXE OUT.json the folder of revisions --threads 2` checks every report of the 541 revisions for such a loss (none today, 40 s): keep it at none, and hold the rule in a test.
   - `2023.12 => 2024.12` reads `차이 +1.00, 증감률 +0.049%`. Korean financial slides write months like that at the head of a column. A year with a month (`2024.12`, `2024.6`), and a label with a leading zero (`01 => 02`, `+100.0%`), are no amounts.
   - A shape that is hidden (`hidden: false => true`) is drawn like one that shows, on both sides.
   - In report.js, `label` looks each number up with `shown.indexOf`, and `tag` joins and dedupes a table's numbers with `concat` and `indexOf`: both grow with the square of the number of differences, like the placing of the tags (6).

# Acceptance

1. A test for each finding. Every property name that `compare` can give has a Korean name: a test takes them from the code or from the unsaid test's decks, not from a list written by hand twice.
2. For each new kind of difference look at the report yourself: write it with `--no-images`, make a picture with a headless Chrome (`tools/speed/shot.sh page.html out.png 1500 1100`), and read the picture. Do so for the demo pair, `tools/speed/sample.py`'s pair, a chart with edited figures, a rotated and flipped group, a changed master, a deck with 2,000 changed boxes, and at phone width. DESIGN.md holds.
3. Self-contained, escaped, and every change on both slides, as tests/report.rs already asks. No test runs these parts of html.rs today (found with cargo-llvm-cov): the list under a slide of differences without a place on it (`off_slide`: notes, comments), marks on whole rows and columns of a table, `셀 비교 안 됨` and `관련 표 후보` in the coverage line. They work, but nothing would notice if they stopped.
4. The figures for 36 and 37, measured with `tools/speed/mkrep.py`, `tools/speed/jsperf.py`, and `tools/speed/perf2.py`, before and after.
   Real reports too: write those of ten revisions, among them one with a changed layout and master (listed as two blobs of JSON), one with a changed equation (listed as its tree), one with hundreds of recoloured shapes, and one saved by Google Slides, make pictures of them, and read them as somebody who has never heard of the file format. Nothing of them goes into the repository.
5. DESIGN.md, PLAN.md ("HTML report"), ARCHITECTURE.md ("Verification"), README.md, and SKILL.md say what is true now. Settled findings leave TODO.md, the others keep their numbers.
6. `python scripts/check.py` passes at the end (once), and `cargo +1.89.0 clippy --workspace --all-targets` is clean.
