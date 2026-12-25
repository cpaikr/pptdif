# Item 3: pairing

This is the brief as it was written during the run, before any of it was built, except where it says otherwise. Paths under `tools/` are those of this folder. "The revisions" are the 541 pairs that [README.md](README.md) describes.

State: points 1 to 11 and 13 to 16 are built on `handoff/pairing`. Points 12 (blank cells) and 17 (comments and other loops that grow with the square) are not, and neither are points 6 and 7 of the acceptance. The text below speaks of the state before the item.

# Goal

Slides, shapes, groups, masters, sections, and comments pair with what a person would call the same thing. Findings 20 to 24, 28, 31, 32, 35, and 55 of TODO.md, each reproduced there. A wrong pair is worse than none: it reports edits nobody made.

# Decided

You may depart from any of this for a good reason. Say so in your report.

**Shapes on a slide pair (20, 21)**

Decks written by programs count ids and names from 1, so one box more shifts all that follow. Decks saved by PowerPoint keep them. The evidence, each step over what is still unpaired and only where its key is unique on both sides:

1. `a16:creationId` with the same kind. PowerPoint gives one to each shape and keeps it, but a copy can keep it too: in public decks that PowerPoint saved, nine shapes of one slide share one. A key that is ambiguous on either side says nothing, so such copies fall through to the next steps. Only a fifth of the shapes in those decks have one at all.
2. The placeholder's type and index, as now.
3. The same id and name with the same content.
4. The same telling content and kind: a text with a word in it (two letters that are not a period or a unit), a picture's hash, a table, a chart. A bare number or `Q1` is not telling: it may equal another box's old figure by accident.
5. If step 4 paired shapes against their ids and names, the ids of this slide were counted anew, at least there. What is left then pairs by `align::align` over the shapes in z-order (the pairs so far as anchors), so that `80` between two labels stays with them. Otherwise the same id and name, then kind and name, as now.
6. Similarity, tables by their labels, and the recovery in grid.rs, as now.
7. Shapes with nothing telling in them pair by kind, outline, and place: the same place first, then the same size and look, then overlap. A line that has a new id and name but stands where it stood is the same line.

**Groups (22)**

8. Groups pair after their members, by the members they share, then by id and name. A shape's `group` compares through these pairs, so a group's new id is no change and a moved group is a moved group. Where two groups of one name have to be told apart, the value says how.

**Masters and layouts (23)**

9. Masters pair by the `p14:creationId` in their `p:cSld`, then by the name of their theme, then by the names of their layouts, and a last one left on both sides pairs where the slides that use it do. Layouts within a master pair by `p14:creationId`, then by name. Each only where the key is unique on both sides.
10. A master is shown by its theme's name, as PowerPoint shows it, not as `#1`. A slide's `layout` compares through these pairs, so another master in front, or a renamed theme or layout, is one change and not one on each slide.

**Sections (28)**

11. A section left without its name on the other side pairs with the one left that shares most of its slides (through the slide pairs, at least half of each). A renamed section is one change with property `name`.

**Tables (24)**

12. Blank cells are no evidence that two rows or columns are the same. `Travel | | 120` and `Training | | 95` share nothing.

**Slides (31, 32, 55)**

13. Before the pass for rewrites, slides left on both sides pair by `p14:creationId` where it is unique in both decks (22 slides in three public decks share theirs with another slide, 16 of 17 in one, and four in ten slides have none), unless they have nothing in common at all and both have content. Then by the words they share, not by whole paragraphs, best first at `MIN_SIMILARITY`, bounded in steps: a slide with every paragraph edited by a word is one slide. These are ordinary pairs, not `inferred`.
14. A slide that holds nothing but a picture reads as removed and added once the picture is replaced (55). The creation id settles it where there is one. Where there is none, slides left on both sides pair when their neighbours on both sides are pairs, their layout is the same, and what they hold is of the same kinds in the same places. A slide with text of its own on both sides never pairs this way. The exception is a slide with next to no text (one or two words, an equation): there the words can't tell, so the shapes do, by id, name, kind, and place. Today a deck of one slide that holds one equation reads as one slide removed and one added when a letter of it changes (`oox/qa/unit/data/import-mce.pptx` of LibreOffice, `<m:t>` edited).
15. The pass for rewrites scores only what can matter: slides without a partner against all others. Paired slides against paired ones cost the most and decide nothing. With that its limits can be such that a deck of 500 dense slides never reaches them.
   What real revisions add to 13 and 14, from holding pptdif's pairs against the creation ids (`truth.py`): of 8,849 slide pairs, 23 are wrong and 33 slides have a partner that isn't found. Four things to know. A slide's id sometimes changes on saving although the slide is the same (95 pairs with equal content and different ids), so different ids are no evidence against a pair. Where a slide was duplicated and the original edited, the id stays with the original, and pairing the untouched copy by its content reads better: content first, ids for what is left. Slides that differ in one word of a short title should pair without an id too. And a divider slide that only shares its number with another is not the same slide.
   For the shapes: 114 of the 122 that aren't found are rectangles without text and without a name in one deck, to which PowerPoint gave names on saving. The id is the same, the place too, and pptdif lists each as removed and added. An id with an empty name on one side is worth as much as id and name. In another deck one speaker's card went and another came, and three text boxes with the same words and different ids were paired across the two cards, as renamed and moved.
16. Where it is left out all the same, the warning says that slides may show as removed and added although they were rewritten, under a code of its own. `alignment_fallback` stays for what it says.

**Speed (35)**

17. Comments with one text pair through a map. Look for the other loops that grow with the square: `gap_a` and `gap_b` in `ordered_pairs`, the join of `arrangement_properties` with the changes, positions found by `position` or `any` inside a loop (`layouts` in deck.rs, `kb.contains` in `template_changes`).

# Acceptance

1. A test for each finding, from the smallest deck that shows it, and one for each step of the evidence above that shows what goes wrong without it. For step 4 and 5 at least: a box inserted in a counted deck of labels and numbers (one added box, no text change), the same with one number edited too (that edit and the added box), figures that rolled forward in boxes that kept their ids (text changes, no moves), two boxes that swapped texts, a duplicated and edited box.
2. New properties over random decks: writing the ids and names of a deck anew changes nothing in the comparison with it; so does giving its masters another order; and a box inserted anywhere in a counted deck is one added box.
3. A deck against itself shows nothing, and swapped decks mirror (the existing properties), over decks with groups, several masters, sections, and textless shapes.
4. Existing expectations hold. Where one changes, say why the new one is right.
5. The example decks and the two fixtures against each other: each line that differs from the build before this item is right.
   The 541 real revisions: `truth.py EXE OUT.json decks --threads 2` and the same with `--strip`, which takes the creation ids out first, so that the other evidence has to do. The baselines are in README.md. No count of wrong pairs may grow, and what is missed should shrink a lot. `steps.py EXE OUT.json decks --threads 2` counts what is listed: read a sample of 40 steps whose listing changed (`list.sh EXE KEY FROM TO`) before and after, and say in your report which became worse. `tools/decks/pairs.py` and `tools/decks/run.py` still find no fault.
6. 40,000 comments in another order take under a second (9.8 s before). `perf1.py deck` takes no longer than before, `perf2.py` and 5,000 replaced slides no longer than before.
7. comparing.md, ARCHITECTURE.md, PLAN.md ("Alignment"), SKILL.md, and the report's Korean sentence for the new warning. Settled findings leave TODO.md, the others keep their numbers. What no PowerPoint-saved deck here shows is marked as unverified in the code and in TODO.md.
8. `python scripts/check.py` passes at the end (once), and `cargo +1.89.0 clippy --workspace --all-targets` is clean.
