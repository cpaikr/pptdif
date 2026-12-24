//! What a comparison says about `SmartArt`: its text as the text of any other
//! shape, box by box in the order of the diagram, and what was done to a box
//! with the words in it.

mod common;

use std::time::{Duration, Instant};

use common::{assert_mirrors, assert_same, changes, compare, edited, of, read};
use pptdif::diff::{Change, Comparison, Kind, Side, Status};
use pptdif::model::{Presentation, Shape};
use pptdif::{read_bytes, views};
use pptdif_fixtures::{RawDeck, RawSlide, frame, members, smartart, stored, text_shape, uri};

const DATA: &str = "ppt/diagrams/data1.xml";
const STEPS: &str = "ppt/diagrams/data2.xml";

/// `format [Crew] level: 1 => 2`, with the words a change is on, and `text
/// [Crew] => [Team]` where they changed.
fn lines(c: &Comparison) -> Vec<String> {
    let words = |side: &Option<Side>| side.as_ref().and_then(|s| s.text.clone());
    let one = |c: &Change| -> Vec<String> {
        let (base, other) = (words(&c.base), words(&c.other));
        if c.properties.is_empty() {
            let shown = |words: Option<String>| words.map_or_else(String::new, |w| format!("[{w}]"));
            let moved = if c.status == Status::Moved { " moved" } else { "" };
            return vec![format!("{}{moved} {} => {}", c.kind.as_str(), shown(base), shown(other))];
        }
        let on = base.or(other).map_or_else(String::new, |words| format!(" [{words}]"));
        let kind = c.kind.as_str();
        c.properties.iter().map(|p| format!("{kind}{on} {}: {} => {}", p.name, p.base, p.other)).collect()
    };
    changes(c).into_iter().flat_map(one).collect()
}

/// What is said of an edit to the deck of `SmartArt`, each of its edits the
/// first place in a part that says one text and now says another.
fn said_of(edits: &[(&str, &str, &str)]) -> Vec<String> {
    let base = read(&smartart());
    let other = read_bytes(edited(&smartart(), edits)).unwrap();
    assert_mirrors(&base, &other);
    let c = compare(&base, &other);
    assert!(c.objects.is_empty(), "{:?}", c.objects);
    lines(&c)
}

const NAMES: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// A slide with a `SmartArt` that has no part but its data.
fn slide_of(points: &str, connections: &str) -> RawSlide {
    slide_beside(points, connections, "")
}

/// The same with other shapes beside it.
fn slide_beside(points: &str, connections: &str, shapes: &str) -> RawSlide {
    let data = format!(
        "<dgm:dataModel {NAMES}><dgm:ptLst>{points}</dgm:ptLst><dgm:cxnLst>{connections}</dgm:cxnLst></dgm:dataModel>"
    );
    let ids = format!(r#"<dgm:relIds {NAMES} r:dm="rIdDm" r:lo="rIdLo" r:qs="rIdQs" r:cs="rIdCs"/>"#);
    RawSlide::new(1, &(frame(4, "Plan", uri::DIAGRAM, &ids) + shapes)).part(
        "rIdDm",
        "diagramData",
        "diagrams/data1.xml",
        data.as_bytes(),
    )
}

fn of_data(points: &str, connections: &str) -> Presentation {
    read(&RawDeck::new().slide(slide_of(points, connections)))
}

/// A box that says its own id.
fn point(id: &str) -> String {
    format!(r#"<dgm:pt modelId="{id}"><dgm:t><a:p><a:r><a:t>{id}</a:t></a:r></a:p></dgm:t></dgm:pt>"#)
}

fn connection(from: &str, to: &str, order: usize) -> String {
    format!(r#"<dgm:cxn modelId="{from}-{to}" srcId="{from}" destId="{to}" srcOrd="{order}" destOrd="0"/>"#)
}

const WHOLE: &str = r#"<dgm:pt modelId="w" type="doc"/>"#;

/// The lines in a box, and its colour, if it has one.
type Lines<'a> = (&'a [&'a str], &'a str);

/// Boxes in a row.
fn row(boxes: &[Lines<'_>]) -> Presentation {
    let one = |(n, (lines, color)): (usize, &Lines<'_>)| {
        let line = |line: &&str| format!("<a:p><a:r><a:t>{line}</a:t></a:r></a:p>");
        let text: String = if lines.is_empty() { "<a:p/>".to_owned() } else { lines.iter().map(line).collect() };
        let fill = format!(r#"<a:solidFill><a:srgbClr val="{color}"/></a:solidFill>"#);
        let fill = if color.is_empty() { String::new() } else { fill };
        format!(r#"<dgm:pt modelId="{n}"><dgm:spPr>{fill}</dgm:spPr><dgm:t>{text}</dgm:t></dgm:pt>"#)
    };
    let points: String = boxes.iter().enumerate().map(one).collect();
    let connections: String = (0..boxes.len()).map(|n| connection("w", &n.to_string(), n)).collect();
    // The slide says something else as well, so that it stays one slide.
    let note = text_shape(9, "Note", None, "The harbour as planned");
    read(&RawDeck::new().slide(slide_beside(&(WHOLE.to_owned() + &points), &connections, &note)))
}

/// What is said of two rows of boxes, sorted.
fn between(a: &[Lines<'_>], b: &[Lines<'_>]) -> Vec<String> {
    let (a, b) = (row(a), row(b));
    assert_same(&a);
    assert_mirrors(&a, &b);
    let mut said = lines(&compare(&a, &b));
    said.sort();
    said
}

/// `format [Dredge] box.fill: red => blue`, as [`lines`] has it.
fn recolored(words: &str, from: &str, to: &str) -> String {
    let fill = |color: &str| match color {
        "" => "null".to_owned(),
        color => format!(r#""solidFill{{srgbClr(val={color}){{}}}}""#),
    };
    format!("format [{words}] box.fill: {} => {}", fill(from), fill(to))
}

/// The text as an outline: `Master > Crew >> Divers`.
fn outline(shape: &Shape) -> String {
    let paragraphs = shape.text.iter().flatten();
    paragraphs.map(|p| format!("{}{}", ">".repeat(usize::from(p.level)), p.text())).collect::<Vec<_>>().join(" ")
}

fn outline_of(points: &[&str], connections: &[(&str, &str, usize)]) -> String {
    let points: String = points.iter().map(|id| if *id == "w" { WHOLE.to_owned() } else { point(id) }).collect();
    let connections: String = connections.iter().map(|(from, to, order)| connection(from, to, *order)).collect();
    let deck = of_data(&points, &connections);
    assert_same(&deck);
    outline(&deck.slides[0].shapes[0])
}

#[test]
fn a_deck_of_smartart_says_nothing_of_itself() {
    let deck = read(&smartart());
    assert_same(&deck);
    assert!(deck.unread.is_empty(), "{:?}", deck.unread);
}

/// Boxes come in the order of the connections, not of the file, their depth
/// as the level, and a connector's text between the boxes it connects.
#[test]
fn the_text_is_the_boxes_in_order_with_their_depth() {
    let deck = read(&smartart());
    let all = &deck.slides[0].shapes[0];
    assert_eq!(
        outline(all),
        "Harbour master >Runs the port >Clerk >sends >Crew >>Divers >>Riggers >then >",
        "the last box is empty"
    );
    let listing = views::text("a.pptx", &deck, None);
    let shown: Vec<&str> = listing.slides[1].shapes[0].paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(shown, ["Survey", "Dredge", "Build"]);
    assert_eq!(listing.slides[0].shapes[0].paragraphs[5].level, 2);
    assert_eq!(views::not_shown(&deck), [""; 0]);
}

#[test]
fn a_changed_word_and_its_formatting_are_said_like_any_text() {
    assert_eq!(said_of(&[(STEPS, "Dredge", "Dredge twice")]), ["text [Dredge] => [Dredge twice]"]);
    assert_eq!(said_of(&[(DATA, "sends", "leads")]), ["text [sends] => [leads]"]);
    assert_eq!(
        said_of(&[(DATA, r#"sz="1800" b="1""#, r#"sz="2000""#)]),
        [r#"format [Harbour master] bold: "1" => null"#, r#"format [Harbour master] size: "18pt" => "20pt""#]
    );
    // From the box's own list style.
    assert_eq!(said_of(&[(DATA, r#"i="1""#, r#"i="0""#)]), [r#"format [Harbour master] italic: "1" => "0""#]);
    // What a connector's own text says, and the picture and the link of one
    // word, which another part's relationships lead to.
    assert_eq!(
        said_of(&[("ppt/diagrams/_rels/data1.xml.rels", "example.com/port", "example.com/pier")]),
        [
            r#"text [Runs the port] link: "https://example.com/port" => "https://example.com/pier""#,
            r#"format [Harbour master] box.pictRect.link: "https://example.com/port" => "https://example.com/pier""#
        ]
    );
}

#[test]
fn boxes_come_go_move_and_change_their_level() {
    let base = of_data(
        &[WHOLE, &point("Survey"), &point("Dredge"), &point("Build")].concat(),
        &[connection("w", "Survey", 0), connection("w", "Dredge", 1), connection("w", "Build", 2)].concat(),
    );
    let with = |points: &[&str], connections: &[(&str, &str, usize)]| {
        let points: String = points.iter().map(|id| point(id)).collect();
        let connections: String = connections.iter().map(|(from, to, order)| connection(from, to, *order)).collect();
        let other = of_data(&format!("{WHOLE}{points}"), &connections);
        assert_mirrors(&base, &other);
        lines(&compare(&base, &other))
    };
    let three = ["Build", "Dredge", "Survey"];
    let in_a_row = [("w", "Survey", 0), ("w", "Dredge", 1), ("w", "Build", 2)];
    // The order in the file says nothing.
    assert_eq!(with(&three, &in_a_row), [""; 0]);
    assert_eq!(
        with(&["Survey", "Dredge", "Build", "Paint"], &[&in_a_row[..], &[("w", "Paint", 3)]].concat()),
        ["text  => [Paint]"]
    );
    assert_eq!(with(&["Survey", "Dredge"], &in_a_row[..2]), ["text [Build] => "]);
    assert_eq!(
        with(&three, &[("w", "Survey", 0), ("w", "Dredge", 1), ("Dredge", "Build", 0)]),
        ["format [Build] level: 0 => 1"]
    );
    assert_eq!(
        with(&three, &[("w", "Survey", 2), ("w", "Dredge", 0), ("w", "Build", 1)]),
        ["text moved [Survey] => [Survey]"]
    );
}

/// What makes a `SmartArt` look as it does, which PowerPoint has galleries
/// and buttons for.
#[test]
fn the_layout_the_style_and_the_colours_are_named() {
    assert_eq!(
        said_of(&[
            (STEPS, "layout/process1", "layout/chevron1"),
            (STEPS, "quickstyle/simple1", "quickstyle/3d2"),
            (STEPS, "colors/colorful1", "colors/accent2_1"),
        ]),
        [
            r#"shape diagram.layout: "process1" => "chevron1""#,
            r#"format diagram.colors: "colorful1" => "accent2_1""#,
            r#"format diagram.style: "simple1" => "3d2""#,
        ]
    );
    // The number is only for a file that holds one twice.
    assert_eq!(said_of(&[(STEPS, "quickstyle/simple1", "quickstyle/simple1#4")]), [""; 0]);
    assert_eq!(said_of(&[(DATA, r#"<dgm:dir val="rev"/>"#, "<dgm:dir/>")]), [r#"format diagram.dir: "rev" => null"#]);
    assert_eq!(
        said_of(&[(DATA, r#"<dgm:hierBranch val="r"/>"#, r#"<dgm:hierBranch val="init"/>"#)]),
        [r#"format [Crew] box.hierBranch: "r" => null"#]
    );
    // What is behind it is the frame's own fill, and the line around it.
    let said = said_of(&[(DATA, "FAFAFA", "FAFAAF"), (DATA, r#"<a:ln w="9525">"#, r#"<a:ln w="19050">"#)]);
    assert!(said[0].starts_with("format fill: ") && said[0].contains("FAFAAF"), "{said:?}");
    assert!(said[1].starts_with("format line: ") && said[1].contains("19050"), "{said:?}");
    assert_eq!(said.len(), 2);
}

/// What somebody did to one box is said with its words.
#[test]
fn what_was_done_to_a_box_names_it() {
    for (from, to, expected) in [
        (
            "FFCC00",
            "FFCC11",
            r#"format [Harbour master] box.fill: "solidFill{srgbClr(val=FFCC00){}}" => "solidFill{srgbClr(val=FFCC11){}}""#,
        ),
        (
            r#"custScaleX="120000""#,
            r#"custScaleX="80000""#,
            r#"format [Harbour master] box.rootText.custScaleX: "120000" => "80000""#,
        ),
        (
            r#"custLinFactNeighborY="-3000""#,
            "",
            r#"format [Harbour master] box.rootText.custLinFactNeighborY: "-3000" => null"#,
        ),
        (
            r#"prst="roundRect""#,
            r#"prst="hexagon""#,
            r#"format [Harbour master] box.rootText.outline: "roundRect" => "hexagon""#,
        ),
        ("A crane", "A gantry", r#"format [Harbour master] box.pictRect.altText: "A crane" => "A gantry""#),
        (r#"vert="vert270""#, r#"vert="horz""#, r#"format [Harbour master] box.textBox.vert: "vert270" => "horz""#),
        (r#"type="asst""#, "", r#"format [Clerk] box.assistant: "1" => null"#),
        (
            r#"<a:ln w="12700"/>"#,
            r#"<a:ln w="38100"/>"#,
            r#"format [Clerk] box.fromParent.line: "ln(w=12700){}" => "ln(w=38100){}""#,
        ),
        (
            "CCCCCC",
            "CCCCDD",
            r#"format [then] box.fill: "solidFill{srgbClr(val=CCCCCC){}}" => "solidFill{srgbClr(val=CCCCDD){}}""#,
        ),
        // An empty box too.
        (
            r#"custScaleX="150000""#,
            r#"custScaleX="50000""#,
            r#"format [] box.rootText.custScaleX: "150000" => "50000""#,
        ),
    ] {
        assert_eq!(said_of(&[(DATA, from, to)]), [expected]);
    }
}

const RED: &str = "FF0000";
const BLUE: &str = "0000FF";

/// Two boxes that became one hold the same words as before, and so do the
/// halves of one.
#[test]
fn boxes_that_merge_or_split_are_said() {
    let shares = r#"format [Dredge] box.withPrevious: null => "1""#;
    let parts = r#"format [Dredge] box.withPrevious: "1" => null"#;
    assert_eq!(between(&[(&["Survey"], ""), (&["Dredge"], "")], &[(&["Survey", "Dredge"], "")]), [shares]);
    assert_eq!(between(&[(&["Survey", "Dredge"], "")], &[(&["Survey"], ""), (&["Dredge"], "")]), [parts]);
    // From one box to the next.
    assert_eq!(
        between(&[(&["Survey", "Dredge"], ""), (&["Build"], "")], &[(&["Survey"], ""), (&["Dredge", "Build"], "")]),
        [r#"format [Build] box.withPrevious: null => "1""#, parts]
    );
    // A box takes its colour with it into another.
    assert_eq!(
        between(&[(&["Survey"], RED), (&["Dredge"], BLUE)], &[(&["Survey", "Dredge"], RED)]),
        [recolored("Dredge", BLUE, RED), shares.to_owned()]
    );
    // An indented line in the box, and a box below it.
    let survey = r#"<dgm:pt modelId="Survey"><dgm:t><a:p><a:r><a:t>Survey</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:t>Dredge</a:t></a:r></a:p></dgm:t></dgm:pt>"#;
    let inside = of_data(&(WHOLE.to_owned() + survey), &connection("w", "Survey", 0));
    let below = of_data(
        &[WHOLE, &point("Survey"), &point("Dredge")].concat(),
        &(connection("w", "Survey", 0) + &connection("Survey", "Dredge", 0)),
    );
    assert_mirrors(&inside, &below);
    assert_eq!(lines(&compare(&inside, &below)), [parts]);
}

/// A line that comes, goes, or moves within its box leaves the others in one.
#[test]
fn a_line_in_a_box_is_no_other_box() {
    let one = |lines: &[&str]| between(&[(&["Survey", "Dredge", "Build"], "")], &[(lines, "")]);
    assert_eq!(one(&["Plan", "Survey", "Dredge", "Build"]), ["text  => [Plan]"]);
    assert_eq!(one(&["Survey", "Dredge", "Plan", "Build"]), ["text  => [Plan]"]);
    assert_eq!(one(&["Dredge", "Build"]), ["text [Survey] => "]);
    assert_eq!(one(&["Survey", "Build"]), ["text [Dredge] => "]);
    assert_eq!(one(&["Build", "Survey", "Dredge"]), ["text moved [Build] => [Build]"]);
    assert_eq!(one(&["Survey", "Dredge the basin", "Build"]), ["text [Dredge] => [Dredge the basin]"]);
    // Away from its box, into the next and into one of its own.
    let two: [Lines<'_>; 2] = [(&["Survey", "Dredge"], ""), (&["Build"], "")];
    assert_eq!(between(&two, &[(&["Dredge"], ""), (&["Build", "Survey"], "")]), ["text moved [Survey] => [Survey]"]);
    assert_eq!(
        between(&two, &[(&["Dredge"], ""), (&["Build"], ""), (&["Survey"], "")]),
        [r#"format [Survey] box.withPrevious: "1" => null"#, "text moved [Survey] => [Survey]"]
    );
}

/// What is said of a box holds for all that is in it: it stays as it was when
/// a line is put before the others, and is said once.
#[test]
fn what_is_said_of_a_box_is_said_of_all_its_lines() {
    let first = "text  => [Plan]".to_owned();
    assert_eq!(between(&[(&["Dredge"], RED)], &[(&["Plan", "Dredge"], RED)]), [first.as_str()]);
    assert_eq!(between(&[(&["Dredge"], RED)], &[(&["Plan", "Dredge"], BLUE)]), [recolored("Dredge", RED, BLUE), first]);
    assert_eq!(between(&[(&["Plan", "Dredge"], RED)], &[(&["Dredge"], RED)]), ["text [Plan] => "]);
    let three: &[&str] = &["Survey", "Dredge", "Build"];
    assert_eq!(between(&[(three, "")], &[(three, BLUE)]), [recolored("Survey", "", BLUE)]);
}

/// A box without a text is there all the same: it comes and goes, is filled
/// and emptied, and has its own look and place.
#[test]
fn an_empty_box_is_a_paragraph_without_a_text() {
    const EMPTY: &[&str] = &[];
    let (survey, dredge): (Lines<'_>, Lines<'_>) = ((&["Survey"], ""), (&["Dredge"], RED));
    assert_eq!(between(&[survey], &[survey, (EMPTY, "")]), ["text  => []"]);
    assert_eq!(between(&[survey, (EMPTY, "")], &[(EMPTY, ""), survey]), ["text  => []", "text [] => "]);
    assert_eq!(between(&[survey, (EMPTY, RED)], &[survey, (EMPTY, BLUE)]), [recolored("", RED, BLUE)]);
    // Another before one that somebody coloured, with a text and without.
    assert_eq!(between(&[survey, (EMPTY, RED)], &[survey, (EMPTY, ""), (EMPTY, RED)]), ["text  => []"]);
    assert_eq!(between(&[survey, (EMPTY, RED)], &[survey, (&["Build"], ""), (EMPTY, RED)]), ["text  => [Build]"]);
    // Filled, emptied, and coloured on the way.
    assert_eq!(between(&[survey, (EMPTY, RED)], &[survey, dredge]), ["text [] => [Dredge]"]);
    assert_eq!(between(&[survey, dredge], &[survey, (EMPTY, RED)]), ["text [Dredge] => []"]);
    assert_eq!(
        between(&[survey, (EMPTY, BLUE)], &[survey, dredge]),
        [recolored("", BLUE, RED), "text [] => [Dredge]".to_owned()]
    );
    // The one that has its colour is the one that was filled.
    assert_eq!(between(&[(EMPTY, RED)], &[(&["Build"], ""), dredge]), ["text  => [Build]", "text [] => [Dredge]"]);
    // A line in the box before it is not what it was filled with.
    assert_eq!(between(&[survey, (EMPTY, "")], &[(&["Survey", "Build"], "")]), ["text  => [Build]", "text [] => "]);

    // Nor is the text of a connector, which is no box.
    let survey_and = |more: &str, connections: &str| {
        of_data(&[WHOLE, &point("Survey"), more].concat(), &(connections.to_owned() + &connection("w", "x", 1)))
    };
    let then = point("then").replace("<dgm:pt ", r#"<dgm:pt type="sibTrans" "#);
    let on = connection("w", "Survey", 0);
    let empty = survey_and(r#"<dgm:pt modelId="x"><dgm:t><a:p/></dgm:t></dgm:pt>"#, &on);
    let connected = survey_and(&then, &on.replace("/>", r#" sibTransId="then"/>"#));
    assert_mirrors(&empty, &connected);
    let mut said = lines(&compare(&empty, &connected));
    said.sort();
    assert_eq!(said, [r#"shape diagram.unusedConnections: null => "1""#, "text  => [then]", "text [] => "]);

    // Where it hangs.
    let deck = |connections: &str| {
        of_data(
            &format!(r#"{WHOLE}{}<dgm:pt modelId="e"><dgm:t><a:p/></dgm:t></dgm:pt>"#, point("Survey")),
            connections,
        )
    };
    let beside = deck(&(connection("w", "Survey", 0) + &connection("w", "e", 1)));
    let below = deck(&(connection("w", "Survey", 0) + &connection("Survey", "e", 0)));
    assert_mirrors(&beside, &below);
    assert_eq!(lines(&compare(&beside, &below)), ["format [] level: 0 => 1"]);
}

/// The boxes of a new `SmartArt` are filled one after the other, each in its
/// place.
#[test]
fn empty_boxes_are_filled_where_they_are() {
    const EMPTY: Lines<'_> = (&[], "");
    let places = |texts: [Lines<'_>; 3]| -> Vec<(Option<usize>, Option<usize>)> {
        let c = compare(&row(&[EMPTY; 3]), &row(&texts));
        let place = |side: &Option<Side>| side.as_ref().and_then(|s| s.paragraph);
        changes(&c).iter().map(|c| (place(&c.base), place(&c.other))).collect()
    };
    let filled = |n: usize| (Some(n), Some(n));
    assert_eq!(places([(&["Survey"], ""), EMPTY, EMPTY]), [filled(1)]);
    assert_eq!(places([EMPTY, EMPTY, (&["Build"], "")]), [filled(3)]);
    assert_eq!(places([(&["Survey"], ""), EMPTY, (&["Build"], "")]), [filled(1), filled(3)]);
    assert_eq!(places([(&["Survey"], ""), (&["Dredge"], ""), (&["Build"], "")]), [filled(1), filled(2), filled(3)]);
}

/// Blank lines in an empty box say nothing, unless they show.
#[test]
fn blank_lines_in_an_empty_box() {
    let with = |text: &str| {
        let points = format!(r#"{WHOLE}<dgm:pt modelId="e"><dgm:t>{text}</dgm:t></dgm:pt>"#);
        of_data(&points, &connection("w", "e", 0))
    };
    let said = |from: &str, to: &str| {
        let (a, b) = (with(from), with(to));
        assert_mirrors(&a, &b);
        lines(&compare(&a, &b))
    };
    let blank = "<a:p><a:r><a:t>  </a:t></a:r></a:p>";
    let to_sign = r#"<a:p><a:r><a:rPr u="sng"/><a:t>     </a:t></a:r></a:p>"#;
    assert_eq!(said("", "<a:p/>"), [""; 0]);
    assert_eq!(said("<a:p/>", &format!("<a:p/>{blank}<a:p/>")), [""; 0]);
    assert_eq!(said("<a:p/>", &format!("<a:p/>{to_sign}")), ["text [] => [     ]"]);
    assert_eq!(said(to_sign, &format!("{to_sign}{blank}{to_sign}")), ["text  => [     ]"]);
}

/// Saving gives every point and connection a new id, and PowerPoint draws it
/// anew.
#[test]
fn ids_and_what_powerpoint_draws_or_notes_for_itself_say_nothing() {
    let renumbered = |xml: &str| {
        let ids = ["riggers", "master", "clerk", "crew", "divers", "open"];
        ids.iter().fold(xml.to_owned(), |xml, id| {
            xml.replace(&format!(r#"="{id}"#), &format!(r#"="{{{}-1}}"#, id.to_uppercase()))
        })
    };
    let mut all = members(&smartart().to_bytes());
    for (name, content) in &mut all {
        let text = std::str::from_utf8(content).unwrap();
        *content = match name.as_str() {
            DATA => renumbered(text)
                .replace("[Name]", "[Words]")
                .replace(r#"presStyleCnt="4""#, r#"presStyleCnt="5""#)
                .replace(r#"presStyleLbl="node1""#, r#"presStyleLbl="node0""#)
                .replace(r#"destOrd="0""#, r#"destOrd="1""#)
                .replace(r#"loCatId="hierarchy""#, r#"loCatId="list""#)
                .into_bytes(),
            _ if name.starts_with("ppt/diagrams/drawing") => b"<drawn anew".to_vec(),
            _ if name.starts_with("ppt/diagrams/") && !name.contains("/data") && !name.contains("_rels") => Vec::new(),
            _ => continue,
        };
    }
    let (base, other) = (read(&smartart()), read_bytes(stored(&all)).unwrap());
    assert_eq!(lines(&compare(&base, &other)), [""; 0]);
    // Nor are they asked for.
    all.retain(|(name, _)| !name.starts_with("ppt/diagrams/") || name.contains("data"));
    assert_eq!(lines(&compare(&base, &read_bytes(stored(&all)).unwrap())), [""; 0]);
}

/// The data has relationships of its own: a picture in a box compares by its
/// content, and a file of a kind that nobody knows is a file.
#[test]
fn what_the_data_leads_to_compares() {
    let base = read(&smartart());
    let mut all = members(&smartart().to_bytes());
    all.iter_mut().find(|(name, _)| name == "ppt/media/crane.png").unwrap().1 = b"another crane".to_vec();
    let said = lines(&compare(&base, &read_bytes(stored(&all)).unwrap()));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("format [Harbour master] box.pictRect.fill: "), "{said:?}");

    let more = r#"<Relationship Id="rIdNew" Type="http://example.com/relationships/recipe" Target="../media/crane.png"/></Relationships>"#;
    let said = said_of(&[("ppt/diagrams/_rels/data1.xml.rels", "</Relationships>", more)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("shape parts: null => \"recipe="), "{said:?}");
}

/// Of a box in a compatibility block one form is read, the one a comparison
/// takes everywhere.
#[test]
fn a_box_in_a_compatibility_block_is_read_once() {
    assert_eq!(said_of(&[(DATA, "Crew, drawn the old way", "Nobody")]), [""; 0]);
    assert_eq!(said_of(&[(DATA, "<a:t>Crew</a:t>", "<a:t>Team</a:t>")]), ["text [Crew] => [Team]"]);
}

/// Whatever the connections say, every box is read once.
#[test]
fn a_tree_that_is_none_loses_no_text() {
    // Around in a circle, with and without a way in.
    assert_eq!(outline_of(&["w", "a", "b"], &[("w", "a", 0), ("a", "b", 0), ("b", "a", 0)]), "a >b");
    assert_eq!(outline_of(&["w", "a", "b", "c"], &[("a", "b", 0), ("b", "a", 0), ("w", "c", 0)]), "c a >b");
    assert_eq!(outline_of(&["w", "a"], &[("w", "a", 0), ("a", "a", 0)]), "a");
    // Points that aren't there, and boxes that hang on nothing: those after
    // the others, below each other as far as that goes.
    assert_eq!(
        outline_of(&["b", "a", "w", "c"], &[("w", "x", 0), ("x", "a", 0), ("a", "b", 0), ("w", "c", 1)]),
        "c a >b"
    );
    assert_eq!(outline_of(&["a", "b"], &[]), "a b");
    // Two that lead to one box, one box twice, and two at one place.
    assert_eq!(outline_of(&["w", "a", "b"], &[("w", "a", 0), ("w", "b", 1), ("a", "b", 0)]), "a >b");
    assert_eq!(outline_of(&["w", "a", "a"], &[("w", "a", 0)]), "a a");
    assert_eq!(outline_of(&["w", "a", "b"], &[("w", "b", 0), ("w", "a", 0)]), "b a");
}

/// What hangs on nothing, and a connection that leads nowhere, are said.
#[test]
fn a_box_that_comes_loose_is_said() {
    let points = [WHOLE, &point("Survey"), &point("Dredge")].concat();
    let base = of_data(&points, &(connection("w", "Survey", 0) + &connection("w", "Dredge", 1)));
    let other = of_data(&points, &(connection("w", "Survey", 0) + &connection("w", "nowhere", 1)));
    assert_mirrors(&base, &other);
    assert_eq!(
        lines(&compare(&base, &other)),
        [r#"shape diagram.unusedConnections: null => "1""#, r#"format [Dredge] box.unconnected: null => "1""#]
    );
    // So is the text of a connector that no connection names any more.
    assert_eq!(
        said_of(&[(DATA, r#"parTransId="crewp""#, r#"parTransId="gone""#)]),
        [
            "text moved [sends] => [sends]",
            "format [sends] level: 1 => 0",
            r#"format [sends] box.unconnected: null => "1""#
        ]
    );
}

/// A hundred thousand boxes, each below the one before, in a file of no size.
#[test]
fn a_chain_without_end_is_read_in_no_time() {
    let n = 100_000;
    let points = (0..n).map(|i| format!(r#"<dgm:pt modelId="{i}"/>"#)).collect::<Vec<_>>().concat();
    let chain: String = (0..n).map(|i| connection(&i.to_string(), &((i + 1) % n).to_string(), 0)).collect();
    let start = Instant::now();
    let deck = of_data(&(WHOLE.to_owned() + &points), &(connection("w", "0", 0) + &chain));
    assert_same(&deck);
    let boxes = deck.slides[0].shapes[0].text.as_ref().unwrap();
    assert_eq!(boxes.len(), n);
    assert_eq!((boxes[0].level, boxes[1].level, boxes[n - 1].level), (0, 1, u8::MAX));
    // Held against as many in a row, which differ in nothing but their level.
    let row: String = (0..n).map(|i| connection("w", &i.to_string(), i)).collect();
    let c = compare(&deck, &of_data(&(WHOLE.to_owned() + &points), &row));
    assert_eq!(of(&c, Kind::Format).len(), n - 1);
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
}

/// A slide whose only text is in its `SmartArt` is found again elsewhere.
#[test]
fn slides_pair_by_the_text_of_their_smartart() {
    let plan = |words: [&str; 3]| {
        let points: String = words.iter().map(|w| point(w)).collect();
        let connections: String = words.iter().enumerate().map(|(n, w)| connection("w", w, n)).collect();
        slide_of(&format!("{WHOLE}{points}"), &connections)
    };
    let (survey, build) =
        (["Survey the bed", "Dredge the basin", "Drive the piles"], ["Order timber", "Lay planks", "Paint"]);
    let single =
        |words| read(&RawDeck::new().slide(plan(words)).slide(RawSlide::new(1, &text_shape(9, "Note", None, "Tide"))));
    let c = compare(&single(survey), &single(["Survey the bed", "Dredge the basin", "Drive the steel piles"]));
    assert_eq!(lines(&c), ["text [Drive the piles] => [Drive the steel piles]"]);
    let c = compare(&single(survey), &single(build));
    assert_eq!(c.slides.iter().filter(|p| p.status == Status::OnlyBase).count(), 1, "another plan is another slide");
}
