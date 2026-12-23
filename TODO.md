# TODO

Open work. [PLAN.md](PLAN.md) holds the decisions and milestones; this file
holds what is left. Remove an item when it lands.

## Next

- **The shared crate.** Replace the five copied modules with
  `dif-core = { git = "https://github.com/cpaikr/xldif", rev = "833a385d5ea0779d61690b09b0bb9459af5e85ff" }`, or a later commit
  (PLAN.md, "Relation to xldif"). It has the fixes these copies lack: a
  second root element is an error, marks are the same whichever file is the
  base, a word is kept before a space, long labels count as work, the list
  of members is bounded before it is read, and members of one name that
  differ are refused. `http.rs`, `release_check.rs`, and `upgrade.rs` are to
  follow as `crates/dif-cli` (xldif's `TODO.md`, "Carry over from docdif").
  What changes here:
  - `Package::open` and `from_bytes` take a `Format` with the words for
    messages (tool, app, noun, older format, extension) and the crate's
    `Limits`; `max_records` stays here. `relationships` returns
    `Relationships`: `get(id)`, `part(kind)`, `iter()`.
  - Ask each part for its root first (`Parser::root`), so that an empty part
    or one of another kind fails instead of reading as one with nothing in
    it. Reproduce that on a slide before the change.
  - An attribute is a struct with `name`, `value`, and `prefixed`.
  - `Marks` is one list of parts, the two texts read as one, so
    `redline::weave` has nothing left to do. The JSON keeps
    `marks: {base, other}`: fill it from `ranges(Part::Removed)` and
    `ranges(Part::Added)`.
  - `describe_rest` quotes a value that has a space or a separator in it.
    `settle` still finds `embed=rId3`.
  - `fnv` is `dif_core::align::fnv`, and `Marker::new()` is
    `Marker::default()`.
  - The release then has to carry the crate's licence with the other notices.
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
