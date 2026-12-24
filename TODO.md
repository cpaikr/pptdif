# TODO

Open work. [PLAN.md](PLAN.md) holds the decisions and milestones; this file
holds what is left. Remove an item when it lands.

## Next

- **Formatting not read:** what a table style gives each cell (a changed
  style, option, or background is one change on the table), cell borders,
  margins, and anchoring, and a shape's own effects (`a:effectLst`). A
  shape style (`p:style`) compares as written: what the theme gives for it
  is not resolved.
- **Alignment on real decks.** Check inferred pairs across more templates
  and languages, especially repeated tables, split slides and decks where
  unrelated slides share the same header or logo. Check multi-level
  headings and transposed tables separately. The strict alignment uses
  first-row headings and cannot infer all changes of orientation.

## Verification

- **The next release.** The workflow's checks of the tag and of the packaged
  `pptdif.exe`, the C runtime linked in, and the notices have not run at a
  tag yet: watch the `build` job. Then upgrade from v0.0.18, whose own rules
  the archive has to meet.
- **An upgrade on Windows with `dif-cli`.** v0.0.18 and before upgraded with
  code of their own. Once the release after v0.0.18 has a successor, run
  `pptdif upgrade` from it and check that the executable matches the
  published archive's.

Facts the code relies on that need a PowerPoint-saved deck before they
count as verified:

- markup-compatibility blocks in shape trees, read from the first choice
  (PowerPoint wrote none in the current fixture);
- legacy comment lists (`p:cmLst`, one `p:cm` each, a reply marked by
  `p15:threadingInfo/p15:parentCm`); only modern comments were observed;
- video and audio pictures (`videoFile`, `audioFile`, `p14:media`);
- `.pptm`, template, and show content types, and the `vbaProject`
  relationship;
- `custShowLst` for custom shows;
- a chart point with its own number format (`c:pt` `formatCode`); the
  fixture has one format per value cache (`c:numCache` `c:formatCode`);
- a paragraph's own `a:defRPr`: PowerPoint applied one added by hand, after
  the run's own properties and before the list style (size and bold, drawn
  and reported, 2026-12-14), but wrote none itself in the fixtures;
- a placeholder with no `xfrm` taking its geometry from the layout, then
  the master;
- which autofit values PowerPoint writes (`fontScale`, `lnSpcReduction`)
  and when it rewrites them, and the field types for slide numbers and
  dates.

Observed in `fixtures/powerpoint/powerpoint-saved.pptx` (2026-11-26) and
asserted in `crates/pptdif/tests/powerpoint_saved.rs`: `show="0"` on hidden
slides, `<p:timing>` only on animated slides, sections in the `p14`
extension listing `sldId` ids, modern comments, and the `graphicData` URIs
for tables, charts, and SmartArt. In `powerpoint-styled.pptx`
(2026-12-14): table style ids and names, style options, table and cell
fills, merged cells, shape styles, and placeholders without a fill or line whose master
has one.
