//! What a comparison says about everything besides words, positions, and the
//! look of text: the deck itself, a slide's background, transition, and
//! animations, links, alternative text, text boxes, effects, embedded files,
//! and what only one of two shapes has.

mod common;

use std::sync::Arc;

use common::{assert_mirrors, assert_same, changes, compare, count, deck, edited, of, read, said};
use pptdif::ErrorCode;
use pptdif::diff::{Change, Kind, Side, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{
    RawDeck, RawSlide, chart_frame, chart_part, content_slide, everything, frame, group, members, paragraphs_shape,
    picture, placed_box, stored, table, text_shape, uri,
};

const PRESENTATION: &str = "ppt/presentation.xml";
const MASTER: &str = "ppt/slideMasters/slideMaster1.xml";
const LAYOUT: &str = "ppt/slideLayouts/slideLayout2.xml";
const THEME: &str = "ppt/theme/theme1.xml";
/// Shapes and text; pictures, media, and a group; a table and frames.
const SHAPES: &str = "ppt/slides/slide1.xml";
const PICTURES: &str = "ppt/slides/slide2.xml";
const FRAMES: &str = "ppt/slides/slide3.xml";

/// What is said when the deck that holds everything has these edits, each
/// the first place in a part that says one text and now says another.
fn said_of(edits: &[(&str, &str, &str)]) -> Vec<String> {
    let base = read(&everything());
    let other = pptdif::read_bytes(edited(&everything(), edits)).unwrap();
    assert_mirrors(&base, &other);
    said(&compare(&base, &other))
}

/// A slide with a title and these shapes.
fn titled(shapes: &str) -> RawSlide {
    RawSlide::new(1, &[&text_shape(2, "Title 1", Some(("title", 0)), "Site plan"), shapes].concat())
}

#[test]
fn the_decks_that_hold_everything_mirror_and_say_nothing_of_themselves() {
    let decks = [read(&everything()), common::saved("powerpoint-saved.pptx"), common::saved("powerpoint-styled.pptx")];
    for a in &decks {
        assert_same(a);
        for b in &decks {
            assert_mirrors(a, b);
        }
    }
}

#[test]
fn the_deck_itself_is_compared() {
    for (part, from, to, expected) in [
        (
            PRESENTATION,
            r#"cx="12192000""#,
            r#"cx="9144000""#,
            vec![r#"deck slideSize: "960.0 x 540.0 pt" => "720.0 x 540.0 pt""#],
        ),
        (PRESENTATION, r#"firstSlideNum="5""#, r#"firstSlideNum="1""#, vec![r#"deck firstSlideNumber: "5" => "1""#]),
        (PRESENTATION, r#" rtl="1""#, "", vec![r#"deck direction: "rightToLeft" => "leftToRight""#]),
        (
            PRESENTATION,
            "Harbour Sans",
            "Harbour Serif",
            vec![
                r#"deck embeddedFonts.Harbour Sans: "regular, bold, italic, boldItalic" => null"#,
                r#"deck embeddedFonts.Harbour Serif: null => "regular, bold, italic, boldItalic""#,
            ],
        ),
        (
            PRESENTATION,
            r#"<p:sld r:id="rId4"/>"#,
            "",
            vec![r#"deck customShows.Short: "slide 1, slide 3" => "slide 1""#],
        ),
        (
            "ppt/vbaProject.bin",
            "macros",
            "MACROS",
            vec![r#"deck macros: "bin, 6 bytes, 8eabb4a2" => "bin, 6 bytes, c7e68a00""#],
        ),
    ] {
        assert_eq!(said_of(&[(part, from, to)]), expected);
    }
    // A slide size PowerPoint only calls something else is the same size.
    assert_eq!(said_of(&[(PRESENTATION, r#" type="custom""#, r#" type="screen16x10""#)]), [""; 0]);
}

#[test]
fn a_background_is_compared_like_a_fill_on_slides_layouts_and_masters() {
    assert_eq!(
        said_of(&[(SHAPES, "FFF2CC", "FF0000")]),
        [r#"slide background: "solidFill{srgbClr(val=FFF2CC){}}" => "solidFill{srgbClr(val=FF0000){}}""#]
    );
    let red =
        r#"<p:bg><p:bgPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>"#;
    assert_eq!(
        said_of(&[(LAYOUT, "<p:spTree>", red)]),
        [r#"layout background: null => "solidFill{srgbClr(val=FF0000){}}""#]
    );
    assert_eq!(
        said_of(&[(MASTER, r#"idx="1001""#, r#"idx="1003""#)]),
        [r#"master background: "bgRef(idx=1001){schemeClr(val=bg1){}}" => "bgRef(idx=1003){schemeClr(val=bg1){}}""#]
    );
}

#[test]
fn links_on_text_are_part_of_what_it_says_and_links_on_shapes_of_the_shape() {
    let linked = r#"<a:rPr><a:hlinkClick r:id="rIdWeb" tooltip="Supplier"/></a:rPr>"#;
    let there = "from the supplier (https://example.com/timber, tooltip=Supplier); ";
    let rest = "as costed (slide 3); here (ppaction://hlinkshowjump?jump=nextslide); \
                in short (custom show \"Short\", return=true)";
    assert_eq!(said_of(&[(SHAPES, linked, "")]), [format!("text link: {:?} => {rest:?}", format!("{there}{rest}"))]);
    // On a whole paragraph the target says enough.
    let rels = "ppt/slides/_rels/slide3.xml.rels";
    assert_eq!(
        said_of(&[(rels, "example.com/timber", "example.com/steel")]),
        [r#"table link: "https://example.com/timber" => "https://example.com/steel""#]
    );
    assert_eq!(
        said_of(&[(
            SHAPES,
            r#" action="ppaction://hlinksldjump" tooltip="Costs""#,
            r#" action="ppaction://hlinksldjump""#
        )]),
        [r#"shape link: "slide 3, tooltip=Costs" => "slide 3""#]
    );
    assert_eq!(
        said_of(&[(SHAPES, r#"<a:hlinkHover r:id="rIdWeb"/>"#, "")]),
        [r#"shape hoverLink: "https://example.com/timber" => null"#]
    );
}

#[test]
fn a_link_to_a_slide_follows_the_slide() {
    let to = |target: usize| {
        let link =
            r#"<p:cNvPr id="4" name="Go"><a:hlinkClick r:id="rIdTo" action="ppaction://hlinksldjump"/></p:cNvPr>"#;
        let button = placed_box(4, "Go", "See the costs", (0, 0, 900_000, 300_000), "")
            .replace(r#"<p:cNvPr id="4" name="Go"/>"#, link);
        RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Start"), button].concat()).part(
            "rIdTo",
            "slide",
            &format!("slides/slide{target}.xml"),
            b"",
        )
    };
    let (costs, people) = (content_slide("Costs", &["Timber went up"]), content_slide("People", &["Two joined"]));
    let first = deck(vec![to(2), costs.clone(), people.clone()]);
    let pushed_back = deck(vec![to(3), content_slide("News", &["The crane came"]), costs.clone(), people.clone()]);
    let c = compare(&first, &pushed_back);
    let added = c.slides.iter().filter(|p| p.status == Status::OnlyOther).count();
    assert_eq!((count(&c), added), (1, 1), "{:?}", said(&c));
    let elsewhere = deck(vec![to(3), costs, people]);
    assert_eq!(said(&compare(&first, &elsewhere)), [r#"shape link: "slide 2" => "slide 3""#]);
    assert_mirrors(&first, &pushed_back);
    assert_mirrors(&first, &elsewhere);
}

#[test]
fn a_preset_shape_is_compared_by_how_it_is_adjusted() {
    assert_eq!(said_of(&[(SHAPES, "val 25000", "val 50000")]), [r#"format adjustments.adj: "25000" => "50000""#]);
    let written = r#"<a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst>"#;
    assert_eq!(said_of(&[(SHAPES, written, "<a:avLst/>")]), [r#"format adjustments: "adj=25000" => null"#]);
}

#[test]
fn numbering_and_a_bullets_colour_and_size_are_formatting() {
    assert_eq!(said_of(&[(SHAPES, r#"startAt="3""#, r#"startAt="4""#)]), [r#"format bulletStart: "3" => "4""#]);
    assert_eq!(
        said_of(&[(SHAPES, "<a:buClrTx/>", r#"<a:buClr><a:srgbClr val="FF0000"/></a:buClr>"#)]),
        [r#"format bulletColor: "text" => "srgbClr(val=FF0000){}""#]
    );
    assert_eq!(
        said_of(&[(SHAPES, r#"<a:buSzPts val="1400"/>"#, r#"<a:buSzPts val="1800"/>"#)]),
        [r#"format bulletSize: "14pt" => "18pt""#]
    );
}

#[test]
fn a_text_box_compares_by_what_is_in_effect() {
    let boxed = |body: &str| {
        let shape = placed_box(4, "Note", "Mind the step", (0, 0, 900_000, 300_000), "").replace("<a:bodyPr/>", body);
        deck(vec![titled(&shape)])
    };
    let plain = boxed("<a:bodyPr/>");
    // Writing a default down changes nothing.
    let defaults =
        boxed(r#"<a:bodyPr vert="horz" wrap="square" lIns="91440" tIns="45720" anchor="t"><a:noAutofit/></a:bodyPr>"#);
    assert_eq!(said(&compare(&plain, &defaults)), [""; 0]);
    let turned = boxed(r#"<a:bodyPr vert="vert270" lIns="0" numCol="2" anchor="ctr"/>"#);
    assert_eq!(
        said(&compare(&plain, &turned)),
        [
            r#"format textBox.anchor: "t" => "ctr""#,
            r#"format textBox.lIns: "91440" => "0""#,
            r#"format textBox.numCol: "1" => "2""#,
            r#"format textBox.vert: "horz" => "vert270""#
        ]
    );
    assert_mirrors(&plain, &turned);
    // The title's layout anchors it in the middle, so writing that down is
    // no change, and writing something else is one against the middle.
    let title = (SHAPES, r#"<p:ph type="title" idx="0"/></p:nvPr></p:nvSpPr><p:spPr></p:spPr><p:txBody><a:bodyPr/>"#);
    let anchored = |anchor: &str| title.1.replace("<a:bodyPr/>", &format!(r#"<a:bodyPr anchor="{anchor}"/>"#));
    assert_eq!(said_of(&[(title.0, title.1, &anchored("ctr"))]), [""; 0]);
    assert_eq!(said_of(&[(title.0, title.1, &anchored("b"))]), [r#"format textBox.anchor: "ctr" => "b""#]);
    // Another anchor on the layout is one change to the layout.
    let on_layout = said_of(&[(LAYOUT, r#"anchor="ctr""#, r#"anchor="t""#)]);
    assert_eq!(on_layout.len(), 1);
    assert!(on_layout[0].starts_with("layout placeholder: ") && on_layout[0].contains(r#""textBox.anchor":"t""#));
}

/// A slide with a box of these paragraphs, each the content of an `a:p`.
fn written(paragraphs: &[&str]) -> Presentation {
    deck(vec![titled(&paragraphs_shape(3, "Body", None, paragraphs))])
}

/// Each formatting change as `base text => other text: properties`.
fn formatting(a: &Presentation, b: &Presentation) -> Vec<String> {
    assert_mirrors(a, b);
    let c = compare(a, b);
    let text = |side: &Option<Side>| side.as_ref().and_then(|s| s.text.clone()).unwrap_or_default();
    let one = |c: &&Change| {
        let props: Vec<String> = c.properties.iter().map(|p| format!("{} {} => {}", p.name, p.base, p.other)).collect();
        format!("{} => {}: {}", text(&c.base), text(&c.other), props.join(", "))
    };
    of(&c, Kind::Format).iter().map(one).collect()
}

/// A run with these properties.
fn run(format: &str, text: &str) -> String {
    format!("<a:r><a:rPr {format}/><a:t>{text}</a:t></a:r>")
}

/// Words that gave way to others: how the old ones look against the new.
#[test]
fn the_formatting_of_replaced_words_is_compared() {
    // One figure for another, and a title for another.
    let bold = r#"b="1" sz="2000""#;
    assert_eq!(
        formatting(&written(&[&run("", "3")]), &written(&[&run(bold, "5")])),
        [r#"3 => 5: bold "0" => "1", size null => "20pt""#]
    );
    // In a sentence, joined with what follows and differs in the same way.
    let sentence = |figure: &str, tail: &str, format: &str| {
        written(&[
            &[run("", "The tower stands "), run(format, figure), run(format, tail), run("", " above ground")].concat()
        ])
    };
    assert_eq!(
        formatting(&sentence("40", " metres", ""), &sentence("55", " metres", bold)),
        [r#"40 metres => 55 metres: bold "0" => "1", size null => "20pt""#]
    );
    // What differs in the words around them goes on over them where they
    // say nothing: here the old ones don't agree.
    let mixed = |words: &str, format: &str| {
        written(&[&[run(format, "The tower stands "), words.to_owned(), run(format, " above ground today")].concat()])
    };
    let old = [run(r#"i="1""#, "forty"), run("", " odd"), run("", " metres")].concat();
    assert_eq!(
        formatting(&mixed(&old, ""), &mixed(&run(r#"i="1""#, "fifty feet"), r#"i="1""#)),
        [r#"The tower stands … above ground today => The tower stands … above ground today: italic "0" => "1""#]
    );
    // A property counts where the words of each side agree on it.
    let old = [run(r#"b="1" sz="2000""#, "forty"), run(r#"b="1" sz="1200""#, " metres")].concat();
    assert_eq!(
        formatting(&written(&[&old]), &written(&[&run("", "nothing")])),
        [r#"forty metres => nothing: bold "1" => "0""#]
    );
    // Words that only one side has are held against nothing.
    let added = [run("", "The tower stands above ground"), run(bold, " today")].concat();
    assert_eq!(formatting(&written(&[&run("", "The tower stands above ground")]), &written(&[&added])), [""; 0]);
}

#[test]
fn a_formatted_field_reads_as_its_kind() {
    let field = |format: &str| {
        let number = r#"<a:fld id="{1}" type="slidenum"><a:rPr/><a:t>3</a:t></a:fld>"#
            .replace("<a:rPr/>", &format!("<a:rPr {format}/>"));
        written(&[&[run(format, "Page "), number].concat()])
    };
    assert_eq!(formatting(&field(""), &field(r#"b="1""#)), [r#"Page [slidenum] => Page [slidenum]: bold "0" => "1""#]);
}

/// A line to sign on is blank text that is underlined.
#[test]
fn a_blank_paragraph_that_shows_is_compared() {
    let line = |format: &str| run(format, "            ");
    let (ruled, plain) = (line(r#"u="sng""#), line(""));
    let page = |blanks: &[&str]| {
        let head = run("", "Signed for the board");
        let tail = run("", "Date and place");
        written(&[&[head.as_str()][..], blanks, &[tail.as_str()]].concat())
    };
    let found = |a: &[&str], b: &[&str]| -> Vec<(Kind, Status, Option<usize>, Option<usize>)> {
        let (a, b) = (page(a), page(b));
        assert_mirrors(&a, &b);
        let at = |side: &Option<Side>| side.as_ref().and_then(|s| s.paragraph);
        changes(&compare(&a, &b)).iter().map(|c| (c.kind, c.status, at(&c.base), at(&c.other))).collect()
    };
    assert_eq!(found(&[&ruled], &[]), [(Kind::Text, Status::OnlyBase, Some(2), None)]);
    assert_eq!(found(&[], &[&ruled, &ruled]).len(), 2);
    assert_eq!(formatting(&page(&[&ruled]), &page(&[&plain])).len(), 1);
    // Beside other blank lines, and in another place among them.
    assert_eq!(found(&["", &ruled], &[&plain]), [(Kind::Format, Status::Changed, Some(3), Some(2))]);
    assert_eq!(found(&["", &ruled, &plain], &[&ruled]), []);
    assert_eq!(found(&[&plain, ""], &[]), []);
    // Longer, the line is another text.
    assert_eq!(found(&[&ruled], &[&run(r#"u="sng""#, "   ")]), [(Kind::Text, Status::Changed, Some(2), Some(2))]);
}

/// A shape of a layout or master that moved says so in its `geometry`, and
/// everything else about its size beside that.
#[test]
fn a_table_of_a_master_that_moved_still_says_what_its_columns_are() {
    let master = |x: i64, width: i64| {
        let place = format!(r#"<p:xfrm><a:off x="{x}" y="0"/><a:ext cx="1828800" cy="370840"/></p:xfrm>"#);
        let shape = table(9, "Codes", &[&["Code", "Meaning"]]).replacen("<p:xfrm/>", &place, 1).replacen(
            r#"<a:gridCol w="914400"/>"#,
            &format!(r#"<a:gridCol w="{width}"/>"#),
            1,
        );
        let edit = [&shape, "</p:spTree>"].concat();
        pptdif::read_bytes(edited(&everything(), &[(MASTER, "</p:spTree>", &edit)])).unwrap()
    };
    let (a, b) = (master(0, 914_400), master(1_270_000, 1_828_800));
    assert_mirrors(&a, &b);
    let c = compare(&a, &b);
    let [object] = c.objects.as_slice() else { panic!("{:?}", c.objects) };
    let [property] = object.properties.as_slice() else { panic!("{object:?}") };
    let of_both = |name: &str| (property.base[name].to_string(), property.other[name].to_string());
    assert_eq!(of_both("columnWidths"), ("[72.0,72.0]".to_owned(), "[144.0,72.0]".to_owned()));
    let (from, to) = of_both("geometry");
    assert!(from.contains(r#""x":0.0"#) && to.contains(r#""x":100.0"#), "{property:?}");
    assert!(property.base.get("x").is_none(), "{property:?}");
}

#[test]
fn a_groups_own_fill_is_its_formatting() {
    assert_eq!(
        said_of(&[(PICTURES, "BDD7EE", "FF0000")]),
        [r#"format fill: "solidFill{srgbClr(val=BDD7EE){}}" => "solidFill{srgbClr(val=FF0000){}}""#]
    );
}

/// A group's members are drawn where its own frame and the one their
/// positions are in put them. Moving a group moves both.
#[test]
fn a_group_that_draws_its_members_elsewhere_says_so() {
    let frame = |x: i64, child_x: i64, child_width: i64| {
        format!(
            r#"<a:off x="{x}" y="3000000"/><a:ext cx="1000000" cy="200000"/><a:chOff x="{child_x}" y="0"/><a:chExt cx="{child_width}" cy="200000"/>"#
        )
    };
    let was = frame(3_000_000, 0, 1_000_000);
    let said = |to: String| said_of(&[(PICTURES, &was, &to)]);
    assert_eq!(said(frame(3_254_000, 254_000, 1_000_000)), ["geometry x: 236.22 => 256.22"]);
    // Less than the tolerance is no move, for the frame inside either.
    assert_eq!(said(frame(3_001_000, 1_000, 1_000_000)), [""; 0]);
    for (x, moved) in [(3_000_000, None), (3_254_000, Some("geometry x: 236.22 => 256.22"))] {
        let inside = |width: f64| format!(r#"{{"x":0.0,"y":0.0,"width":{width},"height":15.75}}"#);
        let scaled = format!("geometry childFrame: {} => {}", inside(78.74), inside(157.48));
        let expected: Vec<String> = moved.map(str::to_owned).into_iter().chain([scaled]).collect();
        assert_eq!(said(frame(x, 0, 2_000_000)), expected);
    }
}

#[test]
fn transitions_compare_by_effect_and_settings() {
    assert_eq!(
        said_of(&[(SHAPES, r#"<p:push dir="u"/>"#, "<p:fade/>")]),
        [r#"slide transition.effect: "push" => "fade""#, r#"slide transition.effect.dir: "u" => null"#]
    );
    let slide = |transition: &str| deck(vec![titled("").settings(transition)]);
    let faded = slide(r#"<p:transition spd="slow"><p:fade/></p:transition>"#);
    assert_eq!(said(&compare(&slide(""), &faded)), [r#"slide transition: null => "effect=fade, spd=slow""#]);
}

#[test]
fn animations_compare_by_what_they_do_and_to_which_shape() {
    let slide = |id: u32, timing: &str| deck(vec![titled(&text_shape(id, "Date", None, "9 May")).settings(timing)]);
    let faded = slide(3, &pptdif_fixtures::fade_in(3));
    assert_eq!(
        said(&compare(&slide(3, ""), &faded)),
        [r#"slide animations: [] => ["entrance: fade on Date, on click"]"#]
    );
    // The shape was saved with another id: the effect is on the same shape.
    assert_eq!(said(&compare(&faded, &slide(8, &pptdif_fixtures::fade_in(8)))), [""; 0]);
    assert_eq!(
        said(&compare(&faded, &slide(3, &pptdif_fixtures::fade_in(2)))),
        [r#"slide animations: ["entrance: fade on Date, on click"] => ["entrance: fade on Title 1, on click"]"#]
    );
    assert_eq!(
        said_of(&[(SHAPES, r#"dur="500""#, r#"dur="900""#)]),
        [r#"slide animations[1].animEffect.dur: "500" => "900""#]
    );
    // A timeline that holds no effect is no animation.
    let empty = r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"/></p:par></p:tnLst></p:timing>"#;
    let empty = slide(3, empty);
    assert!(empty.slides[0].page.animations.is_empty());
    assert_eq!(said(&compare(&slide(3, ""), &empty)), [""; 0]);
}

#[test]
fn alternative_text_and_a_resolved_comment_are_said() {
    assert_eq!(
        said_of(&[(SHAPES, "A round sign", "A square sign")]),
        [r#"shape altText: "A round sign" => "A square sign""#]
    );
    assert_eq!(
        said_of(&[("ppt/comments/modernComment_1.xml", r#"status="resolved" "#, "")]),
        ["comment resolved: true => false"]
    );
}

#[test]
fn a_tables_grid_and_its_cells_borders_and_margins_are_compared() {
    let grid = [
        (FRAMES, r#"<a:gridCol w="1828800"/>"#, r#"<a:gridCol w="2743200"/>"#),
        (FRAMES, r#"<a:tr h="370840">"#, r#"<a:tr h="741680">"#),
    ];
    assert_eq!(
        said_of(&grid),
        ["geometry columnWidths: [144.0,72.0] => [216.0,72.0]", "geometry rowHeights: [29.2,29.2] => [58.4,29.2]"]
    );
    // Within the tolerance a width is the same.
    assert_eq!(said_of(&[(FRAMES, r#"<a:gridCol w="1828800"/>"#, r#"<a:gridCol w="1828900"/>"#)]), [""; 0]);
    let border = |w: u32| format!("ln(w={w}){{solidFill{{srgbClr(val=808080){{}}}}prstDash(val=sysDash){{}}}}");
    let looks = [
        (FRAMES, r#"<a:lnL w="12700""#, r#"<a:lnL w="38100""#),
        (FRAMES, r#"marL="45720""#, r#"marL="0""#),
        (FRAMES, r#"vert="vert" anchor="ctr""#, r#"vert="vert270" anchor="b""#),
    ];
    assert_eq!(
        said_of(&looks),
        [
            r#"format anchor: "ctr" => "b""#.to_owned(),
            format!(r#"format borderLeft: "{}" => "{}""#, border(12700), border(38100)),
            r#"format direction: "vert" => "vert270""#.to_owned(),
            r#"format marginLeft: "45720" => "0""#.to_owned(),
        ]
    );
}

#[test]
fn colour_maps_and_hidden_master_shapes_are_said() {
    assert_eq!(
        said_of(&[(PICTURES, r#"bg1="dk1" tx1="lt1""#, r#"bg1="lt1" tx1="dk1""#)]),
        [r#"slide colorMap.bg1: "dk1" => "lt1""#, r#"slide colorMap.tx1: "lt1" => "dk1""#]
    );
    assert_eq!(said_of(&[(MASTER, r#"bg1="lt1""#, r#"bg1="lt2""#)]), [r#"master colorMap.bg1: "lt1" => "lt2""#]);
    assert_eq!(said_of(&[(PICTURES, r#" showMasterSp="0""#, "")]), [r#"slide masterShapes: "0" => "1""#]);
    assert_eq!(
        said_of(&[(LAYOUT, r#" showMasterSp="0""#, r#" showMasterSp="1""#)]),
        [r#"layout masterShapes: "0" => "1""#]
    );
}

#[test]
fn a_theme_is_compared_by_script_and_style() {
    let korean = r#"<a:font script="Hang" typeface="Nanum Gothic"/>"#;
    assert_eq!(
        said_of(&[(THEME, korean, r#"<a:font script="Hang" typeface="Batang"/>"#)]),
        [r#"theme majorFont.Hang: "Nanum Gothic" => "Batang""#]
    );
    let line = |w: u32| {
        format!(
            "ln(algn=ctr,cap=flat,cmpd=sng,w={w}){{solidFill{{schemeClr(val=phClr){{}}}}prstDash(val=solid){{}}miter(lim=800000){{}}}}"
        )
    };
    assert_eq!(
        said_of(&[(THEME, r#"<a:ln w="12700""#, r#"<a:ln w="25400""#)]),
        [format!(r#"theme lineStyle[2]: "{}" => "{}""#, line(12700), line(25400))]
    );
    // A shape takes this fill where its style says so.
    let fills = said_of(&[(THEME, r#"<a:lin ang="5400000" scaled="0"/>"#, r#"<a:lin ang="0" scaled="0"/>"#)]);
    assert!(fills.len() == 1 && fills[0].starts_with("theme fillStyle[2]: "), "{fills:?}");
    let effects = said_of(&[(THEME, r#"blurRad="57150""#, r#"blurRad="0""#)]);
    assert!(effects.len() == 1 && effects[0].starts_with("theme effectStyle[3]: "), "{effects:?}");
}

#[test]
fn a_recoloured_or_transparent_picture_is_a_picture_change() {
    assert_eq!(
        said_of(&[(PICTURES, r#"amt="80000""#, r#"amt="50000""#)]),
        [r#"picture alphaModFix.amt: "80000" => "50000""#]
    );
    let plain = deck(vec![titled(&picture(4, "Pier")).part("rIdImg", "image", "media/image1.png", b"a pier")]);
    let grey = picture(4, "Pier")
        .replace(r#"<a:blip r:embed="rIdImg"/>"#, r#"<a:blip r:embed="rIdImg"><a:grayscl/></a:blip>"#);
    let grey = deck(vec![titled(&grey).part("rIdImg", "image", "media/image1.png", b"a pier")]);
    let c = compare(&plain, &grey);
    assert_eq!((said(&c), of(&c, Kind::Picture).len()), (vec![r#"picture grayscl: null => "1""#.to_owned()], 1));
}

#[test]
fn effects_and_depth_are_formatting() {
    assert_eq!(
        said_of(&[(SHAPES, r#"rad="63500""#, r#"rad="127000""#)]),
        [r#"format effects.glow.rad: "63500" => "127000""#]
    );
    assert_eq!(
        said_of(&[(SHAPES, "perspectiveFront", "orthographicFront")]),
        [r#"format scene3d.camera.prst: "perspectiveFront" => "orthographicFront""#]
    );
}

#[test]
fn what_only_one_of_two_shapes_has_is_said() {
    let empty = |id: u32, name: &str, uri: &str| frame(id, name, uri, "");
    let slide = |shapes: &[String]| {
        titled(&shapes.concat())
            .part("rIdC", "chart", "charts/chart1.xml", chart_part(&["Q1"], &[("Spend", &[3.0])]).as_bytes())
            .part("rIdImg", "image", "media/image1.png", b"a pier")
    };
    let no_picture = picture(6, "Pier").replace(r#"<a:blip r:embed="rIdImg"/>"#, "");
    let full = deck(vec![slide(&[
        table(4, "Costs", &[&["Timber", "120"]]),
        chart_frame(5, "Spend", "rIdC"),
        picture(6, "Pier"),
    ])]);
    let gone = deck(vec![slide(&[empty(4, "Costs", uri::TABLE), empty(5, "Spend", uri::CHART), no_picture])]);
    let c = compare(&full, &gone);
    assert_mirrors(&full, &gone);
    let said = said(&c);
    assert!(said.iter().any(|s| s.starts_with("table table: ") && s.ends_with("=> null")), "{said:?}");
    assert!(said.iter().any(|s| s == "chart chart: \"barChart, 1 series\" => null"), "{said:?}");
    assert!(said.iter().any(|s| s.starts_with("picture image: ") && s.ends_with("=> null")), "{said:?}");
    // A shape that has no position any more.
    let placed = placed_box(7, "Note", "Mind the step", (12_700, 25_400, 127_000, 254_000), "");
    let start = placed.find("<a:xfrm>").unwrap();
    let end = placed.find("</a:xfrm>").unwrap() + "</a:xfrm>".len();
    let adrift = [&placed[..start], &placed[end..]].concat();
    let c = compare(&deck(vec![slide(&[placed])]), &deck(vec![slide(&[adrift])]));
    let position = r#"{"flipH":false,"flipV":false,"height":20.0,"rotation":0.0,"width":10.0,"x":1.0,"y":2.0}"#;
    let expected: serde_json::Value = serde_json::from_str(position).unwrap();
    let [change] = changes(&c)[..] else { panic!("{:?}", common::said(&c)) };
    let property = &change.properties[0];
    assert_eq!((change.kind, property.name.as_ref()), (Kind::Geometry, "geometry"));
    assert_eq!((&property.base, &property.other), (&expected, &serde_json::Value::Null));
}

#[test]
fn embedded_files_compare_by_what_is_in_them() {
    for (part, from, to, says) in [
        ("ppt/embeddings/Workbook1.xlsx", "a workbook", "A workbook", "shape object: "),
        ("ppt/media/media1.mp4", "a video", "A video", "shape media: "),
        ("ppt/ink/ink1.xml", "1 1, 2 2", "1 1, 3 3", "shape ink: "),
        ("ppt/diagrams/data1.xml", "Survey", "Digging", "shape diagram: "),
        // A note drawn in a chart, and the colours a chart was pasted with.
        ("ppt/drawings/drawing1.xml", "Estimate", "Guess", "chart drawing[1].text: "),
        ("ppt/theme/themeOverride1.xml", "102030", "302010", "format themeOverride.clrScheme.dk2.color: "),
    ] {
        let said = said_of(&[(part, from, to)]);
        assert!(said.len() == 1 && said[0].starts_with(says), "{said:?}");
    }
}

/// Another program writes the same XML with other spaces and quotes.
#[test]
fn a_part_written_another_way_is_the_same() {
    let edits = [
        ("ppt/charts/chart1.xml", "<c:plotArea>", "<c:plotArea >\n"),
        ("ppt/drawings/drawing1.xml", r#"name="Note""#, "name='Note' "),
        ("ppt/theme/themeOverride1.xml", "<a:clrScheme ", "<a:clrScheme  "),
        ("ppt/diagrams/data1.xml", "<dgm:ptLst>", "<dgm:ptLst\n>"),
        ("ppt/diagrams/layout1.xml", "<dgm:layoutDef ", "<dgm:layoutDef  "),
        ("ppt/ink/ink1.xml", "<trace>", "<trace >"),
    ];
    assert_eq!(said_of(&edits), [""; 0]);
}

/// Nothing but a relationship names these files, and relationships have no
/// order.
#[test]
fn every_file_of_a_kind_pptdif_does_not_know_is_compared() {
    const FILES: [&str; 2] = ["widgets/widget1.bin", "widgets/widget2.bin"];
    let with = |order: [usize; 2], contents: [&str; 2]| {
        let slide = order.iter().fold(titled(""), |slide, &n| {
            slide.part(&format!("rIdW{n}"), "widget", FILES[n], contents[n].as_bytes()).external(
                &format!("rIdS{n}"),
                "gadget",
                contents[n],
            )
        });
        read(&order.iter().fold(RawDeck::new().slide(slide), |deck, &n| deck.presentation_rel("widget", FILES[n])))
    };
    let base = with([0, 1], ["one", "two"]);
    assert_eq!(said(&compare(&base, &with([1, 0], ["one", "two"]))), [""; 0]);
    for (contents, files, addresses) in [
        (["ONE", "two"], "bin, 3 bytes, 1c0739bf; bin, 3 bytes, 74faa9ef", "ONE; two"),
        (["one", "TWO"], "bin, 3 bytes, 071558b4; bin, 3 bytes, 89ea8afa", "TWO; one"),
    ] {
        let other = with([0, 1], contents);
        assert_mirrors(&base, &other);
        let was = "bin, 3 bytes, 071558b4; bin, 3 bytes, 74faa9ef";
        assert_eq!(
            said(&compare(&base, &other)),
            [
                format!(r#"slide parts.gadget: "one; two" => "{addresses}""#),
                format!(r#"slide parts.widget: "{was}" => "{files}""#),
                format!(r#"deck parts.widget: "{was}" => "{files}""#),
            ]
        );
    }
}

/// What comparing.md says of these: how notes pages and handouts look, how
/// the show runs, prints, and is viewed, what other programs stored, who
/// edited what, the slide library, and what PowerPoint 2007 draws.
#[test]
fn parts_that_do_not_count_are_not_listed() {
    const KINDS: [&str; 13] = [
        "notesMaster",
        "handoutMaster",
        "presProps",
        "viewProps",
        "printerSettings",
        "tags",
        "customXml",
        "changesInfo",
        "revisionInfo",
        "slideUpdateInfo",
        "vmlDrawing",
        "chartStyle",
        "chartColorStyle",
    ];
    let with = |kind: &'static str, content: &str| {
        let slide = titled("").part("rIdW", kind, "other/part1.xml", content.as_bytes());
        read(&RawDeck::new().slide(slide).presentation_rel(kind, "other/part1.xml"))
    };
    for kind in KINDS {
        assert_eq!(said(&compare(&with(kind, "<a/>"), &with(kind, "<b/>"))), [""; 0], "{kind}");
    }
    assert_eq!(said(&compare(&with("widget", "<a/>"), &with("widget", "<b/>"))).len(), 2);
}

#[test]
fn a_changed_picture_or_master_shape_never_reads_the_same_on_both_sides() {
    let one = |bytes: &[u8]| deck(vec![titled(&picture(4, "Pier")).part("rIdImg", "image", "media/image1.png", bytes)]);
    assert_eq!(
        said(&compare(&one(b"a pier"), &one(b"a pear"))),
        [r#"picture image: "ppt/media/image1.png (6 bytes, da7df247)" => "ppt/media/image1.png (6 bytes, 28bd6e66)""#]
    );
    let band = said_of(&[(MASTER, "Harbour Co", "Harbour Ltd")]);
    assert_eq!(band.len(), 1);
    assert!(
        band[0].starts_with(r#"master shape: {"name":"Logo","#) && band[0].contains(r#""text":"Harbour Ltd""#),
        "{band:?}"
    );
}

#[test]
fn formatting_compares_where_a_changed_paragraph_still_says_the_same() {
    let slide = |runs: &str| {
        let body =
            placed_box(4, "Note", "TEXT", (0, 0, 900_000, 300_000), "").replace("<a:r><a:t>TEXT</a:t></a:r>", runs);
        deck(vec![titled(&body)])
    };
    let base = slide("<a:r><a:t>Revenue was 1,200 in the year to June</a:t></a:r>");
    let other =
        slide(r#"<a:r><a:t>Revenue was 1,300 in the </a:t></a:r><a:r><a:rPr b="1"/><a:t>year to June</a:t></a:r>"#);
    let c = compare(&base, &other);
    assert_mirrors(&base, &other);
    let [format] = of(&c, Kind::Format)[..] else { panic!("{:?}", said(&c)) };
    assert_eq!(format.base.as_ref().unwrap().text.as_deref(), Some("year to June"));
    assert_eq!((of(&c, Kind::Text).len(), said(&c)), (1, vec![r#"format bold: "0" => "1""#.to_owned()]));
}

#[test]
fn a_fields_own_paragraph_properties_say_nothing_about_the_paragraph() {
    let slide = |field: &str| {
        let body = placed_box(4, "Note", "TEXT", (0, 0, 900_000, 300_000), "").replace(
            "<a:r><a:t>TEXT</a:t></a:r>",
            &format!(r#"<a:r><a:t>Page </a:t></a:r><a:fld id="{{0}}" type="slidenum">{field}<a:t>3</a:t></a:fld>"#),
        );
        deck(vec![titled(&body)])
    };
    let written = slide(r#"<a:pPr algn="r"><a:lnSpc><a:spcPct val="150000"/></a:lnSpc><a:buChar char="-"/></a:pPr>"#);
    assert_eq!(said(&compare(&slide(""), &written)), [""; 0]);
    // The number typed in reads the same and is something else.
    let typed = deck(vec![titled(&placed_box(4, "Note", "Page 3", (0, 0, 900_000, 300_000), ""))]);
    assert_eq!(said(&compare(&typed, &slide(""))), [r#"text fields: "Page 3" => "Page [slidenum]""#]);
}

#[test]
fn a_group_inside_compares_with_its_own_settings() {
    let slide = |described: &str| {
        let members = placed_box(5, "North", "North", (0, 0, 400_000, 200_000), "");
        let group =
            group(4, "Labels", &members).replacen(r#"name="Labels""#, &format!(r#"name="Labels"{described}"#), 1);
        deck(vec![titled(&group)])
    };
    assert_eq!(
        said(&compare(&slide(""), &slide(r#" descr="Two labels""#))),
        [r#"shape altText: null => "Two labels""#]
    );
}

/// The deck without one of its files, which a relationship still names.
fn without(part: &str) -> Result<Presentation, pptdif::Error> {
    let mut members = members(&everything().to_bytes());
    let all = members.len();
    members.retain(|(name, _)| name != part);
    assert_eq!(members.len(), all - 1, "{part}");
    pptdif::read_bytes(stored(&members))
}

#[test]
fn a_missing_part_is_an_error_and_a_missing_picture_a_difference() {
    for part in [
        "ppt/charts/chart1.xml",
        "ppt/theme/theme1.xml",
        "ppt/slideLayouts/slideLayout2.xml",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/notesSlides/notesSlide4.xml",
        "ppt/comments/comment2.xml",
        "ppt/comments/modernComment_1.xml",
        "ppt/slides/slide3.xml",
    ] {
        let error = without(part).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidXml, "{part}: {error}");
        assert!(error.message.contains(part), "{part}: {error}");
    }
    let whole = read(&everything());
    for (part, says) in [
        ("ppt/media/media1.mp4", r#"shape media: "mp4, 7 bytes, 1910697a" => "media1.mp4, missing""#),
        ("ppt/embeddings/Workbook1.xlsx", r#"shape object: "xlsx, 10 bytes, 925c44ce" => "Workbook1.xlsx, missing""#),
        (
            "ppt/media/image1.png",
            r#"picture image: "ppt/media/image1.png (9 bytes, bebd564e)" => "ppt/media/image1.png (missing)""#,
        ),
    ] {
        let other = without(part).unwrap();
        assert!(said(&compare(&whole, &other)).iter().any(|s| s == says), "{:?}", said(&compare(&whole, &other)));
        assert_mirrors(&whole, &other);
    }
}

#[test]
fn runs_of_one_look_hold_it_once() {
    let line = r#"<a:p><a:r><a:rPr sz="1400" b="1"/><a:t>Paid</a:t></a:r><a:r><a:rPr b="1" sz="1400"/><a:t> in full</a:t></a:r></a:p>"#;
    let body = placed_box(4, "List", "TEXT", (0, 0, 900_000, 300_000), "")
        .replace("<a:p><a:r><a:t>TEXT</a:t></a:r></a:p>", &line.repeat(50));
    let read = read(&RawDeck::new().slide(RawSlide::new(1, &body)).slide(RawSlide::new(1, &body)));
    let runs: Vec<_> =
        read.slides.iter().flat_map(|s| s.shapes[0].text.iter().flatten()).flat_map(|p| &p.runs).collect();
    assert_eq!(runs.len(), 200);
    assert!(
        runs.iter().all(|r| Arc::ptr_eq(&r.format, &runs[0].format) && Arc::ptr_eq(&r.effective, &runs[0].effective))
    );
}
