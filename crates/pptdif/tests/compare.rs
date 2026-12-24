//! The comparison on synthetic decks: slide alignment, shape pairing,
//! paragraph changes, and the listing.

// Decks a and b, changes c, and their sides read best short in these tests.
#![allow(clippy::many_single_char_names)]

use pptdif::diff::{self, AlignMode, Change, CompareOptions, Comparison, Filter, Kind, Side, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{RawDeck, RawSlide, content_slide, paragraphs_shape, picture, text_shape};
use serde_json::{Value, json};

fn deck(slides: Vec<RawSlide>) -> Presentation {
    let raw = slides.into_iter().fold(RawDeck::new(), RawDeck::slide);
    pptdif::read_bytes(raw.to_bytes()).unwrap()
}

fn compare(a: &Presentation, b: &Presentation) -> Comparison {
    diff::compare("a.pptx", a, "b.pptx", b, CompareOptions::default())
}

fn changes(c: &Comparison) -> Vec<&Change> {
    c.slides.iter().flat_map(|p| &p.changes).collect()
}

fn five() -> Vec<RawSlide> {
    vec![
        content_slide("Agenda", &["Scope", "Timeline", "Budget"]),
        content_slide("Scope", &["Pier", "Deck", "Railings"]),
        content_slide("Timeline", &["Spring: foundations", "Summer: framing"]),
        content_slide("Budget", &["Timber 120", "Steel 80"]),
        content_slide("Questions", &["Contact the planning team"]),
    ]
}

#[test]
fn a_deck_against_itself_shows_nothing() {
    let a = deck(five());
    let c = compare(&a, &a);
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert!(c.slides.iter().all(|p| p.status == Status::Same));
    let s = diff::summarize(&c);
    assert_eq!(s.slides_changed + s.slides_only_base + s.slides_only_other + s.slides_moved, 0);
}

#[test]
fn an_inserted_slide_is_one_change() {
    let mut slides = five();
    slides.insert(2, content_slide("Risks", &["Weather", "Supply"]));
    let c = compare(&deck(five()), &deck(slides));
    let all = changes(&c);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((all[0].kind, all[0].status), (Kind::Slide, Status::OnlyOther));
    let side = all[0].other.as_ref().unwrap();
    assert_eq!((side.slide, side.text.as_deref()), (3, Some("Risks")));
}

#[test]
fn a_deleted_slide_is_one_change() {
    let mut slides = five();
    slides.remove(1);
    let c = compare(&deck(five()), &deck(slides));
    let all = changes(&c);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((all[0].kind, all[0].status, all[0].base.as_ref().unwrap().slide), (Kind::Slide, Status::OnlyBase, 2));
}

#[test]
fn a_reordered_slide_is_moved() {
    let mut slides = five();
    let budget = slides.remove(3);
    slides.insert(1, budget);
    let c = compare(&deck(five()), &deck(slides));
    let moved: Vec<_> = c.slides.iter().filter(|p| p.moved).collect();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].base.as_ref().unwrap().title.as_deref(), Some("Budget"));
    let all = changes(&c);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].status, Status::Moved);
}

#[test]
fn a_slide_moved_and_edited_is_still_one_slide() {
    let mut slides = five();
    slides.remove(3);
    slides.insert(0, content_slide("Budget", &["Timber 140", "Steel 80"]));
    let c = compare(&deck(five()), &deck(slides));
    let pair = c.slides.iter().find(|p| p.base.as_ref().is_some_and(|b| b.index == 4)).unwrap();
    assert!(pair.moved);
    assert_eq!(pair.other.as_ref().unwrap().index, 1);
    let text: Vec<_> = pair.changes.iter().filter(|c| c.kind == Kind::Text).collect();
    assert_eq!(text.len(), 1);
    assert_eq!(text[0].base.as_ref().unwrap().text.as_deref(), Some("Timber 120"));
    assert_eq!(text[0].other.as_ref().unwrap().text.as_deref(), Some("Timber 140"));
}

#[test]
fn an_edited_and_an_added_bullet_are_one_change_each() {
    let mut slides = five();
    slides[1] = content_slide("Scope", &["Pier", "Deck and stairs", "Lighting", "Railings"]);
    let c = compare(&deck(five()), &deck(slides));
    let all = changes(&c);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(all[0].status, Status::Changed);
    assert_eq!(all[0].base.as_ref().unwrap().paragraph, Some(2));
    assert_eq!(all[0].other.as_ref().unwrap().text.as_deref(), Some("Deck and stairs"));
    assert_eq!((all[1].status, all[1].other.as_ref().unwrap().paragraph), (Status::OnlyOther, Some(3)));
    let shape = all[0].base.as_ref().unwrap().shape.as_ref().unwrap();
    assert_eq!((shape.name.as_str(), shape.placeholder.as_deref()), ("Content Placeholder 2", Some("body:1")));
    assert_eq!(all[0].id, "p2:text:s3.2:s3.2");
}

#[test]
fn renumbered_fields_are_not_changes() {
    let footer = |n: &str| {
        let field = format!(r#"<a:fld id="{{1}}" type="slidenum"><a:t>{n}</a:t></a:fld>"#);
        RawSlide::new(1, &paragraphs_shape(4, "Slide Number", Some(("sldNum", 12)), &[&field]))
    };
    let c = compare(&deck(vec![footer("3")]), &deck(vec![footer("4")]));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
}

#[test]
fn shapes_pair_by_placeholder_and_report_added_and_renamed() {
    let base = RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Site"), picture(3, "Photo")].concat());
    let other = RawSlide::new(
        1,
        &[
            text_shape(7, "Heading", Some(("title", 0)), "Site"),
            picture(3, "Photo"),
            text_shape(9, "Caption", None, "North view"),
        ]
        .concat(),
    );
    let c = compare(&deck(vec![base]), &deck(vec![other]));
    let all = changes(&c);
    assert_eq!(all.len(), 2, "{all:?}");
    let renamed = all.iter().find(|c| c.status == Status::Changed).unwrap();
    assert_eq!((renamed.kind, renamed.properties[0].name), (Kind::Shape, "name"));
    let added = all.iter().find(|c| c.status == Status::OnlyOther).unwrap();
    assert_eq!(added.other.as_ref().unwrap().text.as_deref(), Some("North view"));
}

#[test]
fn notes_and_visibility_are_compared() {
    let a = deck(vec![content_slide("Plan", &["One"]).notes("Speak slowly")]);
    let b = deck(vec![content_slide("Plan", &["One"]).notes("Speak clearly").hidden()]);
    let c = compare(&a, &b);
    let kinds: Vec<(Kind, Status)> = changes(&c).iter().map(|c| (c.kind, c.status)).collect();
    assert_eq!(kinds, [(Kind::Slide, Status::Changed), (Kind::Notes, Status::Changed)]);
    assert_eq!(changes(&c)[0].properties[0].name, "hidden");
}

#[test]
fn position_alignment_pairs_slide_n_with_slide_n() {
    let mut slides = five();
    slides.insert(0, content_slide("Cover", &["Harbour project"]));
    let (a, b) = (deck(five()), deck(slides));
    let c = diff::compare("a", &a, "b", &b, CompareOptions { align: AlignMode::Position, ..CompareOptions::default() });
    assert!(c.slides.iter().take(5).all(|p| p.base.as_ref().unwrap().index == p.other.as_ref().unwrap().index));
    assert_eq!(c.slides.last().unwrap().status, Status::OnlyOther);
}

#[test]
fn the_listing_filters_and_counts_what_the_limit_cut() {
    let mut slides = five();
    slides[1] = content_slide("Scope", &["Pier only"]);
    slides[3] = content_slide("Budget", &["Timber 200", "Steel 90"]);
    let c = compare(&deck(five()), &deck(slides));
    let total = changes(&c).len();
    let limited = diff::listing(&c, &Filter { limit: 1, ..Filter::default() });
    assert_eq!(limited.listed, 1);
    let cut: usize = limited.omitted.values().flat_map(|m| m.values()).sum();
    assert_eq!(cut, total - 1);
    let one = diff::listing(&c, &Filter { slide: Some(4), ..Filter::default() });
    assert_eq!(one.slides.len(), 1);
    let every = diff::listing(&c, &Filter { all: true, ..Filter::default() });
    assert_eq!(every.slides.len(), 5);
}

/// A change's marks as the output has them, `null` without any.
fn marks_of(c: &Change) -> Value {
    serde_json::to_value(c).unwrap()["marks"].take()
}

fn describe(c: &Change, swap: bool) -> String {
    let (base, other) = if swap { (&c.other, &c.base) } else { (&c.base, &c.other) };
    let marks = marks_of(c);
    let marks = if swap { [&marks["other"], &marks["base"]] } else { [&marks["base"], &marks["other"]] };
    let status = match (c.status, swap) {
        (Status::OnlyBase, true) => Status::OnlyOther,
        (Status::OnlyOther, true) => Status::OnlyBase,
        (s, _) => s,
    };
    let loc = |s: &Option<Side>| {
        s.as_ref().map(|s| (s.slide, s.shape.as_ref().map(|r| (r.id, r.name.clone())), s.paragraph, s.text.clone()))
    };
    let props: Vec<String> = c
        .properties
        .iter()
        .map(|p| {
            if swap {
                format!("{}:{}>{}", p.name, p.other, p.base)
            } else {
                format!("{}:{}>{}", p.name, p.base, p.other)
            }
        })
        .collect();
    format!("{:?} {status:?} {:?} {:?} {props:?} {marks:?}", c.kind, loc(base), loc(other))
}

/// Swapping the decks mirrors every change with its marks, and every slide pair's status
/// and moved flag.
fn assert_mirrors(a: &Presentation, b: &Presentation) {
    let (ab, ba) = (compare(a, b), compare(b, a));
    let mut forward: Vec<String> = changes(&ab).iter().map(|c| describe(c, false)).collect();
    let mut backward: Vec<String> = changes(&ba).iter().map(|c| describe(c, true)).collect();
    forward.sort();
    backward.sort();
    assert_eq!(forward, backward);
    let pairs = |c: &Comparison, swap: bool| {
        let mut v: Vec<String> = c
            .slides
            .iter()
            .map(|p| {
                let (x, y) = (p.base.as_ref().map(|r| r.index), p.other.as_ref().map(|r| r.index));
                let (x, y) = if swap { (y, x) } else { (x, y) };
                let status = match (p.status, swap) {
                    (Status::OnlyBase, true) => Status::OnlyOther,
                    (Status::OnlyOther, true) => Status::OnlyBase,
                    (s, _) => s,
                };
                format!("{x:?} {y:?} {status:?} {}", p.moved)
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(pairs(&ab, false), pairs(&ba, true));
}

#[test]
fn swapping_the_decks_mirrors_the_result() {
    let mut slides = five();
    slides.insert(2, content_slide("Risks", &["Weather"]));
    slides.remove(4);
    slides[1] = content_slide("Scope", &["Pier", "Deck", "Lighting", "Railings"]);
    assert_mirrors(&deck(five()), &deck(slides));
}

mod properties {
    use proptest::prelude::*;

    use super::{assert_mirrors, changes, compare, deck};
    use pptdif_fixtures::content_slide;

    const TITLES: [&str; 4] = ["One", "Two", "Three", "Four"];
    const WORDS: [&str; 6] = ["alpha", "beta", "gamma", "delta", "pier", "deck"];

    fn spec() -> impl Strategy<Value = Vec<(usize, Vec<usize>)>> {
        prop::collection::vec((0..4usize, prop::collection::vec(0..6usize, 0..4)), 0..6)
    }

    /// Slides of one title each, whose paragraphs share words and repeat them.
    fn prose() -> impl Strategy<Value = Vec<Vec<usize>>> {
        prop::collection::vec(prop::collection::vec(0..6usize, 3..8), 1..5)
    }

    fn sentences(spec: &[Vec<usize>]) -> pptdif::model::Presentation {
        let lines: Vec<String> =
            spec.iter().map(|ws| ws.iter().map(|&w| WORDS[w]).collect::<Vec<_>>().join(" ")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        deck(vec![content_slide("Prose", &lines).notes(lines[0])])
    }

    fn build(spec: &[(usize, Vec<usize>)]) -> pptdif::model::Presentation {
        deck(
            spec.iter()
                .map(|(t, ws)| {
                    let bullets: Vec<&str> = ws.iter().map(|&w| WORDS[w]).collect();
                    content_slide(TITLES[*t], &bullets)
                })
                .collect(),
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn self_compare_is_empty(s in spec()) {
            let d = build(&s);
            prop_assert!(changes(&compare(&d, &d)).is_empty());
        }

        #[test]
        fn swapping_mirrors(a in spec(), b in spec()) {
            assert_mirrors(&build(&a), &build(&b));
        }

        #[test]
        fn swapping_mirrors_the_marks(a in prose(), b in prose()) {
            assert_mirrors(&sentences(&a), &sentences(&b));
        }
    }
}

#[test]
fn a_field_and_its_text_typed_in_differ() {
    let slide = |p: &str| {
        let footer = paragraphs_shape(4, "Slide Number", Some(("sldNum", 12)), &[p]);
        RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Budget"), footer].concat())
    };
    let field = deck(vec![slide(r#"<a:fld id="{1}" type="slidenum"><a:t>3</a:t></a:fld>"#)]);
    // Braces were once how a field compared; typed in, they are text.
    let typed = deck(vec![slide("<a:r><a:t>{slidenum}</a:t></a:r>")]);
    let c = compare(&field, &typed);
    assert_eq!(changes(&c).len(), 1, "{:?}", changes(&c));
}

#[test]
fn a_field_without_text_is_still_a_field() {
    let empty = r#"<a:fld id="{1}" type="datetime1"/>"#;
    let d = deck(vec![RawSlide::new(1, &paragraphs_shape(4, "Date", Some(("dt", 10)), &[empty]))]);
    let runs = &d.slides[0].shapes[0].text.as_ref().unwrap()[0].runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].kind, pptdif::model::RunKind::Field("datetime1".to_owned()));
    assert!(runs[0].text.is_empty());
}

#[test]
fn a_fields_paragraph_properties_do_not_set_the_level() {
    let p = r#"<a:pPr lvl="2"/><a:fld id="{1}" type="slidenum"><a:pPr lvl="0"/><a:t>3</a:t></a:fld>"#;
    let d = deck(vec![RawSlide::new(1, &paragraphs_shape(4, "N", None, &[p]))]);
    assert_eq!(d.slides[0].shapes[0].text.as_ref().unwrap()[0].level, 2);
}

#[test]
fn empty_shapes_do_not_pair_by_kind_alone() {
    let blank = |id: u32, name: &str| {
        format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#)
    };
    let c = compare(&deck(vec![RawSlide::new(1, &blank(5, "Old"))]), &deck(vec![RawSlide::new(1, &blank(6, "New"))]));
    let mut statuses: Vec<String> = changes(&c).iter().map(|c| format!("{:?}", c.status)).collect();
    statuses.sort();
    assert_eq!(statuses, ["OnlyBase", "OnlyOther"]);
}

#[test]
fn blank_slides_pair_by_layout() {
    let blank = || RawSlide::new(1, "");
    let a = deck(vec![content_slide("Cover", &["x"]), blank(), blank()]);
    assert!(changes(&compare(&a, &a)).is_empty());
    let b = deck(vec![content_slide("Cover", &["x"]), blank(), blank(), blank()]);
    let c = compare(&a, &b);
    assert_eq!(changes(&c).len(), 1, "{:?}", changes(&c));
}

#[test]
fn grown_paragraphs_pair_in_order() {
    let a = deck(vec![content_slide("Plan", &["Pier", "Deck", "Rail"])]);
    let b =
        deck(vec![content_slide("Plan", &["Pier footings poured", "New item", "Deck boards laid", "Rail posts set"])]);
    let c = compare(&a, &b);
    let edits: Vec<(Option<usize>, Option<usize>)> = changes(&c)
        .iter()
        .filter(|c| c.status == Status::Changed)
        .map(|c| (c.base.as_ref().and_then(|s| s.paragraph), c.other.as_ref().and_then(|s| s.paragraph)))
        .collect();
    assert_eq!(edits, [(Some(1), Some(1)), (Some(2), Some(3)), (Some(3), Some(4))]);
}

#[test]
fn a_hidden_shape_is_a_shape_change() {
    let shown = text_shape(5, "Note", None, "Draft");
    let hidden = shown.replace(r#"name="Note"/>"#, r#"name="Note" hidden="1"/>"#);
    let c = compare(&deck(vec![RawSlide::new(1, &shown)]), &deck(vec![RawSlide::new(1, &hidden)]));
    assert_eq!(changes(&c)[0].properties[0].name, "hidden");
}

#[test]
fn changed_paragraphs_carry_word_marks() {
    let a = deck(vec![content_slide("Plan", &["Order the timber railings this week"])]);
    let b = deck(vec![content_slide("Plan", &["Order the steel railings this week"])]);
    let c = compare(&a, &b);
    // Each side's `[start, end)`: `timber` and `steel`.
    assert_eq!(marks_of(changes(&c)[0]), json!({"base": [[10, 16]], "other": [[10, 15]]}));
}

#[test]
fn a_paragraph_that_moved_and_changed_is_one_change() {
    let railings = "Order the timber railings for the north pier this week";
    let steel = "Order the steel railings for the north pier this week";
    let rest = ["Book the crane", "Confirm the delivery dates", "Check the load figures"];
    let a = deck(vec![content_slide("Plan", &[&[railings][..], &rest].concat())]);
    let b = deck(vec![content_slide("Plan", &[&rest, &[steel][..]].concat())]);
    let c = compare(&a, &b);
    let all = changes(&c);
    assert_eq!(all.len(), 1, "{all:?}");
    let (base, other) = (all[0].base.as_ref().unwrap(), all[0].other.as_ref().unwrap());
    assert_eq!((all[0].kind, all[0].status), (Kind::Text, Status::Moved));
    assert_eq!((base.paragraph, base.text.as_deref()), (Some(1), Some(railings)));
    assert_eq!((other.paragraph, other.text.as_deref()), (Some(4), Some(steel)));
    assert_eq!(marks_of(all[0]), json!({"base": [[10, 16]], "other": [[10, 15]]}));
}

/// Its runs changed with its text, so characters at the same place are not the
/// same characters, and formatting has nothing to compare.
#[test]
fn a_paragraph_that_moved_and_changed_compares_no_formatting() {
    let bold = |before: &str, word: &str, after: &str| {
        format!(
            "<a:r><a:t>{before}</a:t></a:r><a:r><a:rPr b=\"1\"/><a:t>{word}</a:t></a:r><a:r><a:t>{after}</a:t></a:r>"
        )
    };
    let slide = |lines: &[&str]| RawSlide::new(1, &paragraphs_shape(3, "Body", Some(("body", 1)), lines));
    let (old, new) = (
        bold("Order the ", "timber", " railings for the north pier"),
        bold("Then order the ", "steel", " railings for the north pier"),
    );
    let rest = ["Book the crane", "Confirm the delivery dates", "Check the load figures"];
    let a = deck(vec![slide(&[&[old.as_str()][..], &rest].concat())]);
    let b = deck(vec![slide(&[&rest, &[new.as_str()][..]].concat())]);
    let c = compare(&a, &b);
    let found: Vec<(Kind, Status)> = changes(&c).iter().map(|c| (c.kind, c.status)).collect();
    assert_eq!(found, [(Kind::Text, Status::Moved)]);
}

/// Pairs made by position alone, which the reader must be told of.
#[test]
fn too_many_paragraphs_or_rows_to_compare_are_said_to_fall_back() {
    let text = |text, n| deck(vec![content_slide("Log", &vec![text; n])]);
    assert!(compare(&text("one two", 1_000), &text("three four", 5_000)).fell_back);
    let table = |text, n| {
        let title = text_shape(2, "Title 1", Some(("title", 0)), "Log");
        let row = [text];
        deck(vec![RawSlide::new(1, &[title, pptdif_fixtures::table(3, "Rows", &vec![&row[..]; n])].concat())])
    };
    assert!(compare(&table("one two", 1_000), &table("three four", 5_000)).fell_back);
    assert!(!compare(&text("one two", 10), &text("three four", 50)).fell_back);
}

#[test]
fn all_lists_unchanged_slides_whatever_the_kinds() {
    let mut slides = five();
    slides[1] = content_slide("Scope", &["Pier only"]);
    let c = compare(&deck(five()), &deck(slides));
    let listing = diff::listing(&c, &Filter { all: true, kinds: vec![Kind::Notes], ..Filter::default() });
    assert_eq!(listing.slides.len(), 4);
}

// Pairs found only after the title and whole-paragraph passes fail.
#[test]
fn paraphrases_survive_reordering_and_swapping_the_decks() {
    let text = |line| RawSlide::new(1, &text_shape(8, "textbox", None, line));
    let old = text("Northern observatory: field engineers recorded 542 meteor trails in August.");
    let new = text("In August the northern observatory field engineers recorded 728 meteor trails.");
    let mut a = five();
    let mut b = five();
    a.insert(1, old);
    b.push(new);
    let (a, b) = (deck(a), deck(b));
    for (x, y, i, j) in [(&a, &b, 1, 6), (&b, &a, 5, 2)] {
        let result = compare(x, y);
        let pair = &result.slides[i];
        assert!(pair.moved && pair.inferred);
        assert_eq!(pair.other.as_ref().unwrap().index, j);
        assert_eq!(result.slides.iter().filter(|p| p.inferred).count(), 1);
    }
    let by_index =
        diff::compare("left", &a, "right", &b, CompareOptions { align: AlignMode::Position, ..Default::default() });
    assert!(by_index.slides.iter().all(|p| !p.inferred));
}

#[test]
fn a_rebuilt_table_can_pair_despite_new_titles_and_new_numbers() {
    let make = |name, year, value| {
        RawSlide::new(
            1,
            &format!(
                "{}{}",
                text_shape(2, "Heading", Some(("title", 0)), name),
                pptdif_fixtures::table(
                    10,
                    "Measurements",
                    &[&["Habitat", year], &["Woodland", value], &["Wetlands", value], &["Grassland", value]]
                )
            ),
        )
    };
    let (a, b) = (
        deck(vec![make("Bird census", "2012", "824")]),
        deck(vec![make("Observed populations", "2014", "170"), content_slide("Oceans", &["Salinity"])]),
    );
    let result = compare(&a, &b);
    assert_eq!(result.slides.len(), 2);
    assert!(result.slides[0].inferred);
    assert_eq!(result.slides[0].table_pairs[0].interior_cells, 0);
    assert!(changes(&result).iter().any(|c| c.kind == Kind::Table));
}

#[test]
fn a_shared_footer_or_equally_good_successors_cannot_identify_a_rewrite() {
    let slide = |line| {
        RawSlide::new(
            1,
            &format!(
                "{}{}",
                text_shape(2, "Heading", None, line),
                text_shape(4, "Footer", Some(("ftr", 2)), "For internal distribution only")
            ),
        )
    };
    let old = deck(vec![slide("Orange trees")]);
    let other = deck(vec![slide("Glacier lakes")]);
    assert_eq!(compare(&old, &other).slides.len(), 2);
    let a = deck(vec![slide("Orchard production forecasts 100")]);
    let b = deck(vec![slide("Orchard production forecasts 200"), slide("Orchard production forecasts 300")]);
    assert_eq!(compare(&a, &b).slides.len(), 3);
}

#[test]
fn an_identical_numbered_marker_needs_context_to_pair_translated_dividers() {
    let make = |title, anchors: usize| {
        let mut slides = five();
        slides.truncate(anchors);
        slides.insert(0, content_slide("Water", &["Part 6"]));
        slides.push(content_slide(title, &["Part 7"]));
        // The primary pass pairs equal-size gaps with a shared paragraph.
        // Inserting a page leaves the divider for rewrite matching.
        if title != "Drought" {
            slides.push(content_slide("Contact", &["Email"]));
        }
        deck(slides)
    };
    let (a, b) = (make("Drought", 1), make("가뭄", 1));
    assert!(compare(&a, &b).slides[2].inferred);
    let (a, b) = (make("Drought", 0), make("Furniture", 0));
    assert_eq!(compare(&a, &b).slides.len(), 4);
}

#[test]
fn one_shared_cell_does_not_identify_an_entire_table() {
    let make = |title, amount| {
        RawSlide::new(
            1,
            &format!(
                "{}{}",
                text_shape(2, "Heading", Some(("title", 0)), title),
                pptdif_fixtures::table(3, "Stats", &[&["Information provided for illustrative purposes only", amount]])
            ),
        )
    };
    let a = deck(vec![make("Orchards", "120")]);
    let b = deck(vec![make("Glaciers", "500"), content_slide("Soils", &["Clay"])]);
    assert_eq!(compare(&a, &b).slides.len(), 3);
}

#[test]
fn a_date_in_the_body_is_not_a_section_number() {
    let make = |title| {
        let mut slides = five();
        slides.push(content_slide(title, &["FY 2014"]));
        if title == "Camping" {
            slides.push(content_slide("Notes", &["A"]));
        }
        deck(slides)
    };
    assert_eq!(compare(&make("History"), &make("Camping")).slides.len(), 8);
}

#[test]
fn rebuilt_grid_reports_only_intersections_not_rolled_years() {
    let example = |id, name, header, year, measurement| {
        RawSlide::new(
            1,
            &format!(
                "{}{}",
                text_shape(3, "heading", Some(("title", 0)), "Observations"),
                pptdif_fixtures::table(
                    id,
                    name,
                    &[
                        &["Site", header, year],
                        &["Lakefront", measurement, measurement],
                        &["Prairie", measurement, measurement],
                        &["Orchard", measurement, measurement]
                    ]
                )
            ),
        )
    };
    let old = deck(vec![example(12, "Census", "2010", "2011", "71")]);
    let new = deck(vec![example(48, "Counts", "2011년", "2012", "983")]);
    for (x, y) in [(&old, &new), (&new, &old)] {
        let result = diff::compare("x", x, "y", y, CompareOptions { align: AlignMode::Position, ..Default::default() });
        let pair = &result.slides[0];
        let table = &pair.table_pairs[0];
        assert!(table.inferred);
        assert_eq!((table.compared_cells, table.interior_cells), (8, 3));
        assert!(pair.changes.iter().any(|c| c.kind == Kind::Table
            && c.base.as_ref().is_some_and(|s| s.row == Some(2) && s.column.is_some())
            && c.other.is_some()));
        let listing = diff::listing(&result, &Filter { limit: 1, ..Filter::default() });
        assert_eq!(listing.slides[0].table_pairs, pair.table_pairs);
    }
}

#[test]
fn two_indistinguishable_replacement_tables_are_left_unpaired() {
    let t = |id, name, year, v| {
        pptdif_fixtures::table(id, name, &[&["Station", year], &["Uptown", v], &["Midtown", v], &["Airport", v]])
    };
    let old = deck(vec![RawSlide::new(1, &t(2, "Old", "1985", "10"))]);
    let new = deck(vec![RawSlide::new(1, &(t(7, "East", "1986", "12") + &t(8, "West", "1987", "14")))]);
    let result =
        diff::compare("x", &old, "y", &new, CompareOptions { align: AlignMode::Position, ..Default::default() });
    assert!(result.slides[0].table_pairs.is_empty());
}

#[test]
fn split_table_adds_a_hint_without_consuming_the_extra_slide() {
    let make = |name, rows: &[&[&str]]| {
        RawSlide::new(
            1,
            &format!(
                "{}{}",
                text_shape(2, "title", Some(("title", 0)), name),
                pptdif_fixtures::table(3, "Observations", rows)
            ),
        )
    };
    let full = make(
        "Weather",
        &[
            &["City", "Degrees"],
            &["Dublin", "4"],
            &["Vienna", "6"],
            &["Nice", "12"],
            &["Stockholm", "0"],
            &["Bergen", "3"],
            &["Oslo", "1"],
        ],
    );
    let north = make("North", &[&["City", "Degrees"], &["Stockholm", "0"], &["Bergen", "3"], &["Oslo", "1"]]);
    let old = deck(vec![full.clone()]);
    let new = deck(vec![full, north]);
    let result = compare(&old, &new);
    assert_eq!(result.slides.len(), 2);
    assert_eq!(result.slides[1].status, Status::OnlyOther);
    assert_eq!(result.slides[0].related, ["p2"]);
    assert_eq!(result.slides[1].related, ["p1"]);
}

#[test]
fn a_summary_should_not_take_a_detail_table_by_substrings() {
    let old = deck(vec![RawSlide::new(
        1,
        &pptdif_fixtures::table(
            2,
            "Logs",
            &[&["Zone", "Count"], &["Birds", ""], &["Sandpipers", "120"], &["Plovers", "14"], &["Petrels", "80"]],
        ),
    )]);
    let new = deck(vec![RawSlide::new(
        1,
        &pptdif_fixtures::table(
            8,
            "Survey",
            &[
                &["Region", "Count"],
                &["Birds", "380"],
                &["Eastern sandpipers", "25"],
                &["Plovers at risk", "31"],
                &["Wetland petrels", "18"],
            ],
        ),
    )]);
    let result =
        diff::compare("x", &old, "y", &new, CompareOptions { align: AlignMode::Position, ..Default::default() });
    assert!(result.slides[0].table_pairs.is_empty());
}

#[test]
fn normalized_periods_support_a_set_of_renamed_rows() {
    let old = deck(vec![RawSlide::new(
        1,
        &pptdif_fixtures::table(
            4,
            "Count",
            &[
                &["City", "2016", "2017", "2018"],
                &["Madrid flights", "10", "20", "30"],
                &["London flights", "12", "6", "7"],
                &["Dublin flights", "8", "5", "9"],
            ],
        ),
    )]);
    let new = deck(vec![RawSlide::new(
        1,
        &pptdif_fixtures::table(
            8,
            "Total",
            &[
                &["City", "2017년", "2018년", "2019년"],
                &["Madrid", "49", "42", "51"],
                &["London", "52", "64", "68"],
                &["Dublin", "75", "78", "81"],
            ],
        ),
    )]);
    let result =
        diff::compare("x", &old, "y", &new, CompareOptions { align: AlignMode::Position, ..Default::default() });
    assert_eq!(result.slides[0].table_pairs[0].interior_cells, 6);
}
