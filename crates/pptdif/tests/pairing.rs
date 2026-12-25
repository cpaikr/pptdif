//! Which shape, group, slide, master, or section of one deck is which of the
//! other: what a person would call the same thing, whatever ids and names the
//! program that wrote the deck gave.

mod common;

use common::{assert_mirrors, assert_same, changes, compare, deck, edited, of, read, said};
use pptdif::diff::{Change, Comparison, Kind, ObjectChange, ShapeRef, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{
    RawDeck, RawSlide, chart_frame, chart_part, content_slide, group, picture_of, placed_box, placeholder_def, table,
    text_shape,
};

const INCH: i64 = 914_400;

/// One slide, titled so that it is the same slide whatever is on it.
fn one(shapes: &str) -> Presentation {
    let title = text_shape(1, "Title", Some(("title", 0)), "Site plan");
    deck(vec![RawSlide::new(1, &(title + shapes))])
}

/// Boxes as a program writes them that counts: ids from 2, and names after them.
fn counted(texts: &[&str]) -> String {
    let at = |n: i64| (n % 4 * 2 * INCH, n / 4 * INCH, INCH, INCH / 2);
    boxes(texts.iter().zip(0..).map(|(text, n)| (*text, at(n))))
}

fn boxes<'t>(boxes: impl Iterator<Item = (&'t str, (i64, i64, i64, i64))>) -> String {
    let one = |(id, (text, at)): (u32, (&str, _))| placed_box(id, &format!("TextBox {}", id - 1), text, at, "");
    (2..).zip(boxes).map(one).collect()
}

/// The shape with an id PowerPoint gave it when it was made.
fn made(shape: &str, id: &str) -> String {
    let own = format!(
        r#"<a:extLst><a:ext uri="{{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}}"><a16:creationId xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main" id="{{{id}}}"/></a:ext></a:extLst></p:cNvPr>"#
    );
    let (before, after) = shape.split_once("/>").unwrap();
    assert!(before.contains("<p:cNvPr "), "{before}");
    format!("{before}>{own}{after}")
}

/// A shape without text: a rectangle of this colour.
fn plain(id: u32, name: &str, (x, y, cx, cy): (i64, i64, i64, i64), color: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></p:spPr></p:sp>"#
    )
}

/// The names of the shapes each change is about, and what it says.
fn about(c: &Comparison) -> Vec<String> {
    let name = |s: Option<&ShapeRef>| s.map_or_else(|| "-".to_owned(), |s| s.name.clone());
    let one = |c: &&Change| {
        let shape = |side: &Option<pptdif::diff::Side>| name(side.as_ref().and_then(|s| s.shape.as_ref()));
        let mut line = format!("{} {:?} {} > {}", c.kind.as_str(), c.status, shape(&c.base), shape(&c.other));
        for p in &c.properties {
            line.extend([" ", &p.name]);
        }
        line
    };
    let mut lines: Vec<String> = changes(c).iter().map(one).collect();
    lines.sort();
    lines
}

fn statuses(c: &Comparison) -> Vec<(Kind, Status)> {
    changes(c).iter().map(|c| (c.kind, c.status)).collect()
}

// ---------------------------------------------------------------------------
// Shapes

#[test]
fn a_creation_id_pairs_shapes_that_nothing_else_does() {
    let note = |id, name: &str, text: &str, x: i64| placed_box(id, name, text, (x * INCH, 0, INCH, INCH), "");
    let (old, new) = (note(5, "Note", "Order the timber", 0), note(9, "Remark", "Rail posts are set", 6));
    let c = compare(&one(&made(&old, "A1")), &one(&made(&new, "A1")));
    assert_eq!(
        about(&c),
        ["geometry Changed Note > Remark x", "shape Changed Note > Remark name", "text Changed Note > Remark"]
    );
    // Without it they are two.
    assert_eq!(about(&compare(&one(&old), &one(&new))), ["shape OnlyBase Note > -", "shape OnlyOther - > Remark"]);
}

#[test]
fn a_creation_id_that_a_copy_shares_says_nothing() {
    let note = |id, text: &str, x: i64| {
        made(&placed_box(id, &format!("Note {id}"), text, (x * INCH, 0, INCH, INCH), ""), "A1")
    };
    let a = one(&[note(5, "Order the timber", 0), note(6, "Rail posts are set", 3)].concat());
    let b = one(&[note(6, "Rail posts are set", 3), note(5, "Order the timber", 0)].concat());
    assert!(about(&compare(&a, &b)).iter().all(|line| line.ends_with("zOrder")), "{:?}", about(&compare(&a, &b)));
}

#[test]
fn a_box_put_into_a_counted_deck_is_the_only_change() {
    let a = one(&counted(&["Timber", "80", "Steel", "95", "Glass", "80"]));
    let at = |n: i64| (n % 4 * 2 * INCH, n / 4 * INCH, INCH, INCH / 2);
    let texts = [("Timber", 0), ("80", 1), ("Rope", 9), ("Steel", 2), ("95", 3), ("Glass", 4), ("80", 5)];
    let b = one(&boxes(texts.into_iter().map(|(text, n)| (text, at(n)))));
    let c = compare(&a, &b);
    assert_eq!(statuses(&c), [(Kind::Shape, Status::OnlyOther)], "{:?}", about(&c));
    assert_eq!(changes(&c)[0].other.as_ref().unwrap().text.as_deref(), Some("Rope"));
    assert_mirrors(&a, &b);
}

/// The boxes after it moved on in id, name, and place, and one says more.
#[test]
fn a_figure_edited_after_a_box_put_in_is_a_change_of_its_own() {
    let a = one(&counted(&["Timber", "80", "Steel", "95", "Glass", "70"]));
    let b = one(&counted(&["Timber", "80", "Rope", "12", "Steel", "96", "Glass", "70"]));
    let c = compare(&a, &b);
    let added = of(&c, Kind::Shape);
    let texts: Vec<&str> = added.iter().filter_map(|c| c.other.as_ref()?.text.as_deref()).collect();
    assert_eq!(texts, ["Rope", "12"]);
    let edited = of(&c, Kind::Text);
    let said: Vec<_> = edited.iter().map(|c| [&c.base, &c.other].map(|s| s.as_ref()?.text.clone())).collect();
    assert_eq!(said, [["95", "96"].map(|t| Some(t.to_owned()))]);
    assert_eq!(of(&c, Kind::Geometry).len(), 4, "{:?}", about(&c));
}

#[test]
fn figures_rolled_forward_are_text_changes() {
    let a = one(&counted(&["Year", "2023", "2024", "2025", "Sales", "10", "20", "30"]));
    let b = one(&counted(&["Year", "2024", "2025", "2026", "Sales", "20", "30", "40"]));
    let c = compare(&a, &b);
    assert_eq!(statuses(&c), [(Kind::Text, Status::Changed); 6], "{:?}", about(&c));
    // So are words that went from box to box.
    let a = one(&counted(&["Last week", "Pour the footings", "This week", "Set the posts"]));
    let b = one(&counted(&["Last week", "Set the posts", "This week", "Hang the gate"]));
    let c = compare(&a, &b);
    assert_eq!(statuses(&c), [(Kind::Text, Status::Changed); 2], "{:?}", about(&c));
}

#[test]
fn boxes_that_swapped_their_texts_stay_where_they_are() {
    let a = one(&counted(&["Timber", "Steel", "Glass"]));
    let b = one(&counted(&["Glass", "Timber", "Steel"]));
    let c = compare(&a, &b);
    assert_eq!(statuses(&c), [(Kind::Text, Status::Changed); 3], "{:?}", about(&c));
}

/// Two boxes that changed places keep their ids and their texts.
#[test]
fn boxes_that_changed_places_moved() {
    let at = |x: i64| (x * INCH, 0, INCH, INCH / 2);
    let a = one(&[placed_box(4, "TextBox 3", "m", at(0), ""), placed_box(5, "TextBox 4", "n", at(3), "")].concat());
    let b = one(&[placed_box(4, "TextBox 3", "m", at(3), ""), placed_box(5, "TextBox 4", "n", at(0), "")].concat());
    let c = compare(&a, &b);
    assert_eq!(about(&c), ["geometry Changed TextBox 3 > TextBox 3 x", "geometry Changed TextBox 4 > TextBox 4 x"]);
}

#[test]
fn a_box_that_was_duplicated_and_edited_is_one_more() {
    let first = placed_box(4, "TextBox 3", "Order the timber railings", (0, 0, 3 * INCH, INCH), "");
    let copy = placed_box(9, "TextBox 8", "Order the steel railings", (0, 2 * INCH, 3 * INCH, INCH), "");
    // In front of the first or behind it.
    for shapes in [[first.clone(), copy.clone()].concat(), [copy, first.clone()].concat()] {
        let c = compare(&one(&first), &one(&shapes));
        assert_eq!(about(&c), ["shape OnlyOther - > TextBox 8"]);
    }
}

#[test]
fn an_id_counts_without_a_name_where_the_place_agrees() {
    let a = |x: i64| one(&plain(7, "", (x * INCH, 0, INCH, INCH), "FF0000"));
    let b = one(&plain(7, "Rectangle 6", (0, 0, INCH, INCH), "00FF00"));
    assert_eq!(about(&compare(&a(0), &b)), ["format Changed  > Rectangle 6 fill", "shape Changed  > Rectangle 6 name"]);
    assert_eq!(about(&compare(&a(5), &b)), ["shape OnlyBase  > -", "shape OnlyOther - > Rectangle 6"]);
}

#[test]
fn pictures_tables_and_charts_pair_by_what_they_hold() {
    const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    const CHART: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";
    let slide = |ids: [u32; 4]| {
        let rows: &[&[&str]] = &[&["", "2026"], &["Timber", "10"]];
        let shapes = [
            picture_of(ids[0], &format!("Photo {}", ids[0]), "rIdA"),
            picture_of(ids[1], &format!("Photo {}", ids[1]), "rIdB"),
            table(ids[2], &format!("Costs {}", ids[2]), rows),
            chart_frame(ids[3], &format!("Trend {}", ids[3]), "rIdC"),
        ];
        RawSlide::new(1, &shapes.concat())
            .part("rIdA", IMAGE, "media/a.png", b"one")
            .part("rIdB", IMAGE, "media/b.png", b"two")
            .part("rIdC", CHART, "charts/c.xml", chart_part(&["Q1"], &[("Sales", &[1.0])]).as_bytes())
    };
    let c = compare(&deck(vec![slide([2, 3, 4, 5])]), &deck(vec![slide([3, 9, 5, 8])]));
    assert!(changes(&c).is_empty(), "{:?}", about(&c));
}

/// `Site manager` is what every card says, so it doesn't make one card of two.
#[test]
fn the_same_few_words_on_two_cards_are_two_shapes() {
    let card = |id: u32, name: &str, x: i64| {
        let part = |id: u32, text: &str, y: i64| {
            let shape = placed_box(id, &format!("TextBox {}", id - 1), text, (x * INCH, y * INCH, INCH, INCH), "");
            made(&shape, &id.to_string())
        };
        [part(id, name, 0), part(id + 1, "Site manager", 1)].concat()
    };
    let rest = card(20, "Ada", 3);
    let c = compare(&one(&[card(4, "Brita", 0), rest.clone()].concat()), &one(&[rest, card(40, "Cyrus", 6)].concat()));
    assert_eq!(statuses(&c), [[(Kind::Shape, Status::OnlyBase); 2], [(Kind::Shape, Status::OnlyOther); 2]].concat());
}

#[test]
fn shapes_without_text_pair_by_where_they_are_and_how_they_look() {
    let at = |x: i64, y: i64, cx: i64| (x * INCH / 4, y * INCH / 4, cx * INCH / 4, INCH);
    let a = one(&[plain(4, "Bar", at(0, 0, 4), "FF0000"), plain(5, "Line", at(20, 0, 9), "00FF00")].concat());
    // The first in its place and in another colour, the second elsewhere.
    let b = one(&[plain(8, "Box", at(0, 0, 4), "0000FF"), plain(9, "Rule", at(3, 20, 9), "00FF00")].concat());
    let c = compare(&a, &b);
    assert_eq!(
        about(&c),
        [
            "format Changed Bar > Box fill",
            "geometry Changed Line > Rule x y",
            "shape Changed Bar > Box name",
            "shape Changed Line > Rule name"
        ]
    );
    // One that was made longer, and one that is another shape altogether.
    let long = one(&plain(8, "Box", at(0, 0, 6), "FF0000"));
    assert_eq!(statuses(&compare(&one(&plain(4, "Bar", at(0, 0, 4), "FF0000")), &long)).len(), 2);
    let away = one(&plain(8, "Box", at(20, 20, 6), "0000FF"));
    let c = compare(&one(&plain(4, "Bar", at(0, 0, 4), "FF0000")), &away);
    assert_eq!(statuses(&c), [(Kind::Shape, Status::OnlyBase), (Kind::Shape, Status::OnlyOther)]);
}

#[test]
fn what_was_moved_together_pairs_together() {
    let mark = |id: u32, text: &str, x: i64| {
        placed_box(id, &format!("Mark {id}"), text, (x * INCH, INCH * (i64::from(id % 2)), INCH / 2, INCH / 2), "")
    };
    let a = [mark(2, "Pump", 0), mark(4, "Valve", 1), mark(6, "x", 2), mark(8, "x", 3)].concat();
    // Pasted again two inches on, the two marks in the other order.
    let b = [mark(12, "Pump", 2), mark(14, "Valve", 3), mark(18, "x", 5), mark(16, "x", 4)].concat();
    let c = compare(&one(&a), &one(&b));
    let moved: Vec<String> = said(&c).into_iter().filter(|line| line.starts_with("geometry x")).collect();
    assert_eq!(
        moved,
        [
            "geometry x: 0.0 => 144.0",
            "geometry x: 72.0 => 216.0",
            "geometry x: 144.0 => 288.0",
            "geometry x: 216.0 => 360.0"
        ]
    );
}

/// PowerPoint names a shape by the number before its id, and Google Slides by
/// a number for every shape it writes. Another number is no other name.
#[test]
fn a_name_that_only_counts_is_not_compared() {
    let named = |id, name: &str| one(&placed_box(id, name, "Order the timber", (0, 0, INCH, INCH), ""));
    assert!(changes(&compare(&named(4, "TextBox 3"), &named(9, "TextBox 8"))).is_empty());
    assert!(changes(&compare(&named(4, "Google Shape;54;p13"), &named(4, "Google Shape;90;p2"))).is_empty());
    for (x, y) in [("TextBox 3", "Label 8"), ("Row 1", "Row 2"), ("TextBox 3", "Google Shape;90;p2")] {
        assert_eq!(about(&compare(&named(4, x), &named(9, y))), [format!("shape Changed {x} > {y} name")]);
    }
}

// ---------------------------------------------------------------------------
// Groups

#[test]
fn a_group_is_what_it_holds() {
    let loose = |id: u32, words: [&str; 2], x: i64| {
        let part = |n: u32| {
            let at = (x * INCH, i64::from(n) * INCH, INCH, INCH / 2);
            placed_box(id + n, &format!("TextBox {}", id + n - 1), words[n as usize - 1], at, "")
        };
        [part(1), part(2)].concat()
    };
    let pair = |id: u32, words: [&str; 2], x: i64| group(id, &format!("Group {}", id - 1), &loose(id, words, x));
    let (north, south) = (["North", "Order the timber"], ["South", "Set the posts"]);
    let a = one(&[pair(5, north, 0), pair(8, south, 3)].concat());
    // One in front, so that the others are counted on.
    let b = one(&[pair(5, ["West", "Hang the gate"], 6), pair(8, north, 0), pair(11, south, 3)].concat());
    let c = compare(&a, &b);
    assert_eq!(statuses(&c), [(Kind::Shape, Status::OnlyOther); 2], "{:?}", about(&c));
    assert_mirrors(&a, &b);
    // Ungrouped, its members are in none.
    let c = compare(&one(&pair(5, north, 0)), &one(&loose(20, north, 0)));
    assert_eq!(said(&c), vec!["shape group: \"Group 4\" => null"; 2]);
}

#[test]
fn a_group_around_a_group_is_the_only_new_one() {
    let inner = |id| {
        let at = |x: i64| (x * INCH, 0, INCH, INCH);
        group(
            id,
            "Inner",
            &[placed_box(20, "A", "Timber", at(0), ""), placed_box(21, "B", "Steel", at(2), "")].concat(),
        )
    };
    let c = compare(&one(&inner(5)), &one(&group(4, "Outer", &inner(6))));
    let groups = |x: &str, y: &str| format!("shape group: \"{x}\" => \"{y}\"");
    assert_eq!(said(&c), vec![groups("Inner", "Outer / Inner"); 2]);
}

// ---------------------------------------------------------------------------
// Slides

/// The decks with an id of PowerPoint's for each slide that is given one.
fn with_ids(slides: Vec<RawSlide>, ids: &[&str]) -> Presentation {
    let raw = slides.into_iter().fold(RawDeck::new(), RawDeck::slide);
    let edits: Vec<(String, String)> = (1..)
        .zip(ids)
        .map(|(n, id)| {
            let own = format!(
                r#"</p:spTree><p:extLst><p:ext uri="{{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}}"><p14:creationId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="{id}"/></p:ext></p:extLst></p:cSld>"#
            );
            (format!("ppt/slides/slide{n}.xml"), own)
        })
        .collect();
    let edits: Vec<_> = edits.iter().map(|(part, own)| (part.as_str(), "</p:spTree></p:cSld>", own.as_str())).collect();
    pptdif::read_bytes(edited(&raw, &edits)).unwrap()
}

/// Each slide of the first deck with the one it is in the other, and how they
/// were found; then what only the other has.
fn slide_pairs(c: &Comparison) -> Vec<(Option<usize>, Option<usize>)> {
    assert!(c.slides.iter().all(|s| !s.inferred), "{:?}", c.slides);
    c.slides.iter().map(|s| (s.base.as_ref().map(|r| r.index), s.other.as_ref().map(|r| r.index))).collect()
}

const TWO_SLIDES: [(Option<usize>, Option<usize>); 2] = [(Some(1), None), (None, Some(1))];
const ONE_SLIDE: [(Option<usize>, Option<usize>); 1] = [(Some(1), Some(1))];

#[test]
fn a_creation_id_pairs_slides_that_were_written_again() {
    let old = || content_slide("Costs", &["Timber is ordered in spring", "Steel follows in autumn"]);
    let new =
        || content_slide("Spending by quarter", &["The crane is hired", "Steel is on its way", "Nobody is paid yet"]);
    let compare = |x: &[&str], y: &[&str]| slide_pairs(&compare(&with_ids(vec![old()], x), &with_ids(vec![new()], y)));
    assert_eq!(compare(&["1"], &["1"]), ONE_SLIDE);
    assert_eq!(compare(&[], &[]), TWO_SLIDES);
    assert_eq!(compare(&["1"], &["2"]), TWO_SLIDES);
    // An id that two slides of a deck share says nothing, and neither does one
    // of a slide that was taken for something else.
    let twice = with_ids(vec![new(), content_slide("Weather", &["It rained"])], &["1", "1"]);
    let c = common::compare(&with_ids(vec![old()], &["1"]), &twice);
    assert_eq!(slide_pairs(&c), [(Some(1), None), (None, Some(1)), (None, Some(2))]);
    let c = common::compare(
        &with_ids(vec![old()], &["1"]),
        &with_ids(vec![content_slide("Weather", &["It rained"])], &["1"]),
    );
    assert_eq!(slide_pairs(&c), TWO_SLIDES);
}

/// Every paragraph was edited, so none is the same.
#[test]
fn slides_pair_by_their_words() {
    let a = content_slide("Pier", &["Order the timber railings for the pier", "Book the crane for two days"]);
    let b = content_slide("Harbour", &["Order the steel railings for the pier", "Book the crane for three days"]);
    let c = compare(&deck(vec![a]), &deck(vec![b]));
    assert_eq!(slide_pairs(&c), ONE_SLIDE);
}

#[test]
fn a_word_of_their_own_pairs_slides_of_a_short_title() {
    let titles =
        |of: &str| ["concat()", "toLower()", "resourceId()"].map(|name| content_slide(&format!("{of}: {name}"), &[]));
    let mut other = titles("Function").to_vec();
    other.reverse();
    let c = compare(&deck(titles("Feature").to_vec()), &deck(other));
    assert_eq!(slide_pairs(&c), [(Some(1), Some(3)), (Some(2), Some(2)), (Some(3), Some(1))]);
}

/// The two share the number, the layout, and the picture that all headings have.
#[test]
fn headings_that_share_a_number_are_two_slides() {
    const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    let heading = |number: &str, text: &str| {
        let shapes = [
            placed_box(2, "Number", number, (0, 0, INCH, INCH), ""),
            placed_box(3, "Name", text, (INCH, 0, INCH, INCH), ""),
            picture_of(4, "Rule", "rIdP"),
        ];
        RawSlide::new(1, &shapes.concat()).part("rIdP", IMAGE, "media/rule.png", b"rule")
    };
    let intro = || heading("01", "Introduction");
    let c = compare(&deck(vec![intro(), heading("03", "Demo")]), &deck(vec![intro(), heading("03", "Results")]));
    assert_eq!(slide_pairs(&c), [(Some(1), Some(1)), (Some(2), None), (None, Some(2))]);
    // A slide in another language keeps all its figures.
    let figures = |title: &str| content_slide(title, &["12,400", "9,100"]);
    let c = compare(&deck(vec![figures("Umsatz")]), &deck(vec![figures("Revenue")]));
    assert_eq!(slide_pairs(&c), ONE_SLIDE);
}

#[test]
fn slides_without_words_pair_by_their_neighbours_and_shapes() {
    const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    let photo = |bytes: &[u8], x: i64, caption: &str| {
        let shape = plain(4, "Photo", (x * INCH, 0, 4 * INCH, 3 * INCH), "FFFFFF");
        let picture = picture_of(5, "Picture", "rIdP").replace(
            "<p:spPr/>",
            &format!(r#"<p:spPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="{INCH}" cy="{INCH}"/></a:xfrm></p:spPr>"#),
        );
        assert!(picture.contains("a:off"), "{picture}");
        let caption = placed_box(9, "Caption", caption, (0, 5 * INCH, INCH, INCH), "");
        RawSlide::new(1, &(shape + &picture + &caption)).part("rIdP", IMAGE, &format!("media/{x}.png"), bytes)
    };
    let text = |title| content_slide(title, &["Order the timber"]);
    let a = deck(vec![text("Cover"), photo(b"one", 0, ""), text("End")]);
    let c = compare(&a, &deck(vec![text("Cover"), photo(b"two", 0, ""), text("End")]));
    assert_eq!(slide_pairs(&c), [(Some(1), Some(1)), (Some(2), Some(2)), (Some(3), Some(3))]);
    // One more of them, and nothing says which is which.
    let more = deck(vec![text("Cover"), photo(b"two", 0, ""), photo(b"three", 1, ""), text("End")]);
    assert_eq!(slide_pairs(&compare(&a, &more)).len(), 5);
    // Each says something, and not the same.
    let c = compare(
        &deck(vec![text("Cover"), photo(b"one", 0, "Harbour"), text("End")]),
        &deck(vec![text("Cover"), photo(b"two", 0, "Railings"), text("End")]),
    );
    assert_eq!(slide_pairs(&c).len(), 4);
}

// ---------------------------------------------------------------------------
// Masters, layouts, and sections

/// The deck with an id of PowerPoint's in each of these masters or layouts.
fn with_part_ids(raw: &RawDeck, ids: &[(&str, &str)]) -> Presentation {
    let own = |id: &str| {
        format!(
            r#"</p:spTree><p:extLst><p:ext uri="{{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}}"><p14:creationId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="{id}"/></p:ext></p:extLst></p:cSld>"#
        )
    };
    let edits: Vec<_> = ids.iter().map(|(part, id)| (format!("ppt/{part}.xml"), own(id))).collect();
    let edits: Vec<_> = edits.iter().map(|(part, own)| (part.as_str(), "</p:spTree></p:cSld>", own.as_str())).collect();
    pptdif::read_bytes(edited(raw, &edits)).unwrap()
}

/// What changed about the deck: the kind, what it is called on either side,
/// and the properties.
fn on_deck(c: &Comparison) -> Vec<String> {
    let one = |o: &ObjectChange| {
        let side =
            |v: &Option<serde_json::Value>| v.as_ref().map_or("-".to_owned(), |v| v.as_str().unwrap().to_owned());
        let properties: Vec<&str> = o.properties.iter().map(|p| &*p.name).collect();
        format!("{} {} > {}: {}", o.kind.as_str(), side(&o.base), side(&o.other), properties.join(" "))
    };
    c.objects.iter().map(one).collect()
}

/// A deck of one slide for each of these layouts.
fn on_layouts(raw: RawDeck, layouts: &[usize]) -> RawDeck {
    let titles = ["Harbour", "Railings", "Weather", "Costs"];
    let slide =
        |(title, &layout): (&&str, &usize)| RawSlide::new(layout, &text_shape(2, "Title 1", Some(("title", 0)), title));
    titles.iter().zip(layouts).map(slide).fold(raw, RawDeck::slide)
}

#[test]
fn a_master_before_the_first_is_one_change() {
    let raw = || on_layouts(RawDeck::new().theme("Office", ""), &[0, 1]);
    let more = raw().another_master("Client", &["Title Slide"]);
    let c = compare(&read(&raw()), &read(&more.masters_reversed()));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(on_deck(&c), ["master - > Client: "]);
}

#[test]
fn masters_in_another_order_are_one_change() {
    let raw = || on_layouts(RawDeck::new().theme("Office", "").another_master("Client", &["Title Slide"]), &[0, 1, 2]);
    let c = compare(&read(&raw()), &read(&raw().masters_reversed()));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(said(&c), [r#"deck masters: ["Office","Client"] => ["Client","Office"]"#]);
}

#[test]
fn a_renamed_theme_or_layout_is_one_change() {
    // Whether slides are on it or not, with an id or without.
    let raw = |theme: &str, layouts: [&str; 2], slides: &[usize]| {
        let title = placeholder_def(2, "Title 1", ("title", 0), (0, 0, 8 * INCH, INCH), "");
        on_layouts(RawDeck::new().theme(theme, "").layout_names(&layouts).layout_shapes(0, &title), slides)
    };
    for slides in [&[0, 0, 1][..], &[]] {
        let a = read(&raw("Office", ["Cover", "Text"], slides));
        let c = compare(&a, &read(&raw("Client", ["Cover", "Text"], slides)));
        assert!(changes(&c).is_empty(), "{:?}", changes(&c));
        assert_eq!(on_deck(&c), ["theme Office > Client: name"]);
        let c = compare(&a, &read(&raw("Office", ["Front", "Text"], slides)));
        assert!(changes(&c).is_empty(), "{:?}", changes(&c));
        assert_eq!(on_deck(&c), ["layout Cover > Front: name"]);
    }
    // All of it, which only the slides can tell.
    let a = read(&raw("Office", ["Cover", "Text"], &[0, 0, 1]));
    let c = compare(&a, &read(&raw("Client", ["Front", "Body"], &[0, 0, 1])));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(on_deck(&c), ["theme Office > Client: name", "layout Cover > Front: name", "layout Text > Body: name"]);
    // And a slide without anything on it, which has only its layout.
    let blank = |name: &str| {
        let raw = RawDeck::new().layout_names(&[name]).slide(RawSlide::new(0, ""));
        with_part_ids(&raw, &[("slideLayouts/slideLayout1", "7")])
    };
    assert_eq!(compare(&blank("Blank"), &blank("Empty")).slides.len(), 1);
}

#[test]
fn ids_tell_masters_and_layouts_of_one_name() {
    let raw = |second: &str| {
        let deck =
            RawDeck::new().theme("Office", "").layout_names(&["Text", second]).another_master("Office", &["Text"]);
        on_layouts(deck, &[])
    };
    let ids = |raw: &RawDeck, ids: [&str; 4]| {
        let parts = [
            "slideMasters/slideMaster1",
            "slideMasters/slideMaster2",
            "slideLayouts/slideLayout1",
            "slideLayouts/slideLayout2",
        ];
        with_part_ids(raw, &parts.into_iter().zip(ids).collect::<Vec<_>>())
    };
    let a = ids(&raw("Text"), ["1", "2", "3", "4"]);
    // The masters changed places, and so did the layouts of one.
    let c = compare(&a, &ids(&raw("Text").masters_reversed(), ["1", "2", "3", "4"]));
    assert_eq!(on_deck(&c), ["deck - > -: masters"]);
    let c = compare(&a, &ids(&raw("Text"), ["1", "2", "4", "3"]));
    assert_eq!(on_deck(&c), ["master Office#1 > Office#1: layouts"]);
    // An id on two of them says nothing.
    let c = compare(&ids(&raw("Quote"), ["1", "1", "3", "3"]), &ids(&raw("Quote"), ["1", "1", "3", "3"]));
    assert!(c.objects.is_empty(), "{:?}", c.objects);
}

#[test]
fn a_slide_that_went_to_another_master_says_which() {
    let raw = |layout: usize| {
        let deck =
            RawDeck::new().theme("Office", "").layout_names(&["Text", "Quote"]).another_master("Client", &["Text"]);
        read(&on_layouts(deck, &[0, 1, 2, layout]))
    };
    let c = compare(&raw(0), &raw(2));
    assert_eq!(said(&c), [r#"slide layout: "Office / Text" => "Client / Text""#]);
    assert_eq!(said(&compare(&raw(0), &raw(1))), [r#"slide layout: "Text" => "Quote""#]);
}

#[test]
fn a_renamed_section_is_the_one_with_its_slides() {
    let raw = |sections: &[(&str, &[usize])]| {
        let raw = on_layouts(RawDeck::new(), &[1; 4]);
        read(&sections.iter().fold(raw, |raw, (name, slides)| raw.section(name, slides)))
    };
    let a = raw(&[("Intro", &[0, 1]), ("Works", &[2, 3])]);
    let c = compare(&a, &raw(&[("Opening", &[0, 1]), ("Works", &[2, 3])]));
    assert_eq!(on_deck(&c), ["section Intro > Opening: name"]);
    let c = compare(&a, &raw(&[("Opening", &[0]), ("Works", &[1, 2, 3])]));
    assert_eq!(on_deck(&c), ["section Intro > Opening: name slides", "section Works > Works: slides"]);
    // Both halves have as much of it, so neither is it.
    let c = compare(&a, &raw(&[("Opening", &[0]), ("Plan", &[1]), ("Works", &[2, 3])]));
    assert_eq!(on_deck(&c), ["section Intro > -: ", "section - > Opening: ", "section - > Plan: "]);
}

// ---------------------------------------------------------------------------
// What holds of any deck

mod properties {
    use proptest::prelude::*;

    use super::*;

    /// What a shape is, which of a few texts it has, and whether it starts a
    /// group with the one after it.
    type Item = (u8, usize, bool);

    const WORDS: [&str; 6] = ["Timber", "Steel posts", "Glass", "Timber", "Order the rope", "Rope"];
    const FIGURES: [&str; 6] = ["80", "95", "80", "12", "Q1", "7%"];

    /// Each item in the place of its number, as a program writes them that
    /// counts from `first`.
    fn write(items: &[(Item, u32)], first: u32) -> String {
        let mut id = first;
        let mut name = |kind: &str| {
            id += 1;
            (id, format!("{kind} {}", id - 1))
        };
        let (mut out, mut open) = (String::new(), None);
        for ((kind, text, starts), place) in items {
            if open.is_none() && *starts {
                open = Some((name("Group"), String::new()));
            }
            let place = i64::from(*place);
            let at = (place % 5 * 2 * INCH, place / 5 * INCH, INCH + place % 3 * 1000, INCH / 2);
            let shape = match kind {
                0 | 1 => {
                    let (id, name) = name("TextBox");
                    placed_box(id, &name, if *kind == 0 { WORDS[*text] } else { FIGURES[*text] }, at, "")
                }
                _ => {
                    let (id, name) = name("Rectangle");
                    plain(id, &name, at, ["FF0000", "00FF00"][*text % 2])
                }
            };
            match &mut open {
                Some((_, members)) if *starts => members.push_str(&shape),
                Some(((id, name), members)) => {
                    out.push_str(&group(*id, name, &(std::mem::take(members) + &shape)));
                    open = None;
                }
                None => out.push_str(&shape),
            }
        }
        if let Some(((id, name), members)) = open {
            out.push_str(&group(id, &name, &members));
        }
        out
    }

    /// Items with a place each, no two in one.
    fn items(least: usize) -> impl Strategy<Value = Vec<(Item, u32)>> {
        let places = Just((0..25).collect::<Vec<u32>>()).prop_shuffle();
        let items = prop::collection::vec((0u8..3, 0usize..6, prop::bool::weighted(0.2)), least..12);
        (items, places).prop_map(|(items, places)| items.into_iter().zip(places).collect())
    }

    /// Decks of a few masters and sections: the theme and the layouts of each
    /// master, the layout of each slide, and the section it starts.
    fn templates() -> impl Strategy<Value = RawDeck> {
        let names = || prop::collection::vec(0usize..3, 1..3);
        let masters = prop::collection::vec((0usize..3, names()), 1..4);
        (masters, prop::collection::vec((0usize..6, prop::option::weighted(0.4, 0usize..3)), 0..5)).prop_map(
            |(masters, slides)| {
                const THEMES: [&str; 3] = ["Office", "Client", "Office"];
                const LAYOUTS: [&str; 3] = ["Cover", "Text", "Quote"];
                let layouts: Vec<Vec<&str>> =
                    masters.iter().map(|(_, names)| names.iter().map(|&n| LAYOUTS[n]).collect()).collect();
                let raw = RawDeck::new().theme(THEMES[masters[0].0], "").layout_names(&layouts[0]);
                let more = masters.iter().zip(&layouts).skip(1);
                let raw = more.fold(raw, |raw, ((theme, _), layouts)| raw.another_master(THEMES[*theme], layouts));
                let all: usize = layouts.iter().map(Vec::len).sum();
                let on: Vec<usize> = slides.iter().map(|(layout, _)| layout % all).collect();
                let mut sections: Vec<(&str, Vec<usize>)> = Vec::new();
                for (n, (_, starts)) in slides.iter().take(4).enumerate() {
                    if let Some(name) = starts {
                        sections.push((["Intro", "Works", "Costs"][*name], Vec::new()));
                    }
                    if let Some((_, slides)) = sections.last_mut() {
                        slides.push(n);
                    }
                }
                sections.iter().fold(on_layouts(raw, &on), |raw, (name, slides)| raw.section(name, slides))
            },
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(192))]

        #[test]
        fn a_deck_of_masters_and_sections_is_itself(a in templates()) {
            assert_same(&read(&a));
        }

        #[test]
        fn swapping_mirrors_masters_and_sections(a in templates(), b in templates()) {
            assert_mirrors(&read(&a), &read(&b));
        }

        #[test]
        fn masters_in_another_order_change_nothing_else(a in templates()) {
            let c = compare(&read(&a), &read(&a.masters_reversed()));
            prop_assert!(changes(&c).is_empty(), "{:?}", changes(&c));
            prop_assert!(said(&c).iter().all(|line| line.starts_with("deck masters: ")), "{:?}", said(&c));
        }

        #[test]
        fn a_deck_is_itself(a in items(0)) {
            assert_same(&one(&write(&a, 1)));
        }

        #[test]
        fn swapping_mirrors(a in items(0), b in items(0)) {
            assert_mirrors(&one(&write(&a, 1)), &one(&write(&b, 1)));
        }

        #[test]
        fn other_ids_and_names_change_nothing(a in items(1), first in 2u32..40) {
            let c = compare(&one(&write(&a, 1)), &one(&write(&a, first)));
            prop_assert!(changes(&c).is_empty(), "{:?}", about(&c));
        }

        #[test]
        fn a_box_put_in_anywhere_is_one_more_box(a in items(1), at in 0usize..12) {
            let mut a: Vec<(Item, u32)> = a.into_iter().map(|((kind, text, _), p)| ((kind, text, false), p)).collect();
            let new = a.pop().unwrap();
            let without = one(&write(&a, 1));
            a.insert(at.min(a.len()), new);
            let c = compare(&without, &one(&write(&a, 1)));
            prop_assert_eq!(statuses(&c), [(Kind::Shape, Status::OnlyOther)], "{:?}", about(&c));
        }
    }
}
