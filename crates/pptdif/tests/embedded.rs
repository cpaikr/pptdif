//! What a comparison says about embedded objects and controls, whose
//! pictures PowerPoint writes in three ways, and about what the file names
//! by numbers of its own: the slide or section a zoom leads to, and the
//! custom show a link starts.

mod common;

use common::{assert_mirrors, assert_same, compare, count, deck, edited, read, said};
use pptdif::model::{Paragraph, Presentation};
use pptdif_fixtures::{RawDeck, RawSlide, everything, frame, members, placed_box, stored, text_shape, uri};

const PRESENTATION: &str = "ppt/presentation.xml";
const SHAPES: &str = "ppt/slides/slide1.xml";
const FRAMES: &str = "ppt/slides/slide3.xml";
const ZOOMS: &str = "ppt/slides/slide4.xml";
const DRAWING: &str = "ppt/drawings/vmlDrawing1.vml";

/// The deck that holds everything, with each of these edits made wherever a
/// part says the first text.
fn with(edits: &[(&str, &[(&str, &str)])]) -> Presentation {
    let mut members = members(&everything().to_bytes());
    for (part, edits) in edits {
        let (_, content) = members.iter_mut().find(|(name, _)| name == part).expect(part);
        let mut text = String::from_utf8(content.clone()).unwrap();
        for (from, to) in *edits {
            assert!(text.contains(from), "{part} doesn't say {from}");
            text = text.replace(from, to);
        }
        *content = text.into_bytes();
    }
    pptdif::read_bytes(stored(&members)).unwrap()
}

fn said_between(a: &Presentation, b: &Presentation) -> Vec<String> {
    assert_mirrors(a, b);
    said(&compare(a, b))
}

/// The text between two others, the first of them included.
fn between<'t>(text: &'t str, from: &str, to: &str) -> &'t str {
    let start = text.find(from).expect(from);
    &text[start..start + text[start..].find(to).expect(to)]
}

/// The picture of an object is all the slide shows of it, and of a linked
/// one all that changes: so it counts in each form PowerPoint writes.
#[test]
fn the_picture_of_an_object_and_of_a_control_is_compared() {
    let base = read(&everything());
    let sees = |part: &str| {
        let other = with(&[(part, &[("picture", "new picture")])]);
        let said = said_between(&base, &other);
        assert_eq!(said.len(), 1, "{part}: {said:?}");
        said[0].split(": ").next().unwrap().to_owned()
    };
    // In the fallback of a block for PowerPoint 2007, and in that program's
    // drawing alone.
    assert_eq!(sees("ppt/media/image2.emf"), "shape object.preview");
    assert_eq!(sees("ppt/media/image3.emf"), "shape object.preview");
    assert_eq!(sees("ppt/media/image4.wmf"), "slide cSld.controls.control.preview");

    let cropped = with(&[(
        FRAMES,
        &[(r#"<a:blip r:embed="rIdSheet"/>"#, r#"<a:blip r:embed="rIdSheet"/><a:srcRect l="5000"/>"#)],
    )]);
    assert_eq!(said_between(&base, &cropped), [r#"shape object.preview.srcRect: null => "l=5000""#]);
    let outlined = with(&[(
        FRAMES,
        &[(
            "</a:prstGeom></p:spPr></p:pic></p:oleObj>",
            r#"</a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></p:spPr></p:pic></p:oleObj>"#,
        )],
    )]);
    assert_eq!(
        said_between(&base, &outlined),
        [r#"shape object.preview.ln: null => "solidFill.color=srgbClr(val=FF0000){}, w=12700""#]
    );
}

/// PowerPoint 2007 wrote an object by itself and its picture into a drawing
/// of its own, and later versions write a block. Both say the same.
#[test]
fn an_object_is_the_same_in_each_form_it_is_written_in() {
    let base = read(&everything());
    let slide =
        String::from_utf8(members(&everything().to_bytes()).into_iter().find(|(n, _)| n == FRAMES).unwrap().1).unwrap();
    let object = &slide[slide.find("name=\"Workbook\"").unwrap()..];
    let block = [between(object, "<mc:AlternateContent", "</mc:AlternateContent>"), "</mc:AlternateContent>"].concat();
    let taken = between(&block, "<mc:Fallback>", "</mc:Fallback>").trim_start_matches("<mc:Fallback>").to_owned();
    let older = between(&block, "<p:oleObj", "</mc:Choice>").to_owned();
    assert!(taken.contains("rIdSheet") && !older.contains("rIdSheet"));
    // Without a fallback, the choice for PowerPoint 2007 is all there is.
    let choice_only = block.replace(between(&block, "<mc:Fallback>", "</mc:AlternateContent>"), "");
    for form in [&taken, &older, &choice_only] {
        let other = with(&[(FRAMES, &[(&block, form)])]);
        assert_eq!(said_between(&base, &other), [""; 0], "{form}");
    }
    // And another object in a block of that kind does not go unsaid.
    let other = with(&[(FRAMES, &[(&block, &choice_only.replace("Excel.Sheet.12", "Word.Document.12"))])]);
    assert_eq!(said_between(&base, &other), [r#"shape object.progId: "Excel.Sheet.12" => "Word.Document.12""#]);
}

/// A control is not in a frame: where it is, what it is called, and what it
/// shows are in its picture, or in the drawing for PowerPoint 2007.
#[test]
fn the_place_and_name_of_a_control_are_compared() {
    let base = read(&everything());
    let control = |from: &str, to: &str| said_between(&base, &with(&[(FRAMES, &[(from, to)])]));
    assert_eq!(
        control(r#"<a:off x="914400" y="914400"/>"#, r#"<a:off x="1828800" y="914400"/>"#),
        [r#"slide cSld.controls.control.geometry.x: "72" => "144""#]
    );
    assert_eq!(
        control(r#"name="TextBox1"/>"#, r#"name="TextBox1" descr="Region" hidden="1"/>"#),
        [
            r#"slide cSld.controls.control.altText: null => "Region""#,
            r#"slide cSld.controls.control.hidden: null => "1""#
        ]
    );
    assert_eq!(control(r#" name="TextBox1""#, r#" name="Region""#).len(), 1);

    let slide =
        String::from_utf8(members(&everything().to_bytes()).into_iter().find(|(n, _)| n == FRAMES).unwrap().1).unwrap();
    let block = between(&slide, "<p:controls>", "</p:controls>");
    let older = ["<p:controls>", between(block, "<p:control ", "</mc:Choice>")].concat();
    let older = |drawing: &[(&str, &str)]| with(&[(FRAMES, &[(block, &older)]), (DRAWING, drawing)]);
    assert_eq!(older(&[]).warnings.len(), 0);
    assert_eq!(said_between(&base, &older(&[])), [""; 0]);
    assert_eq!(
        said_between(&base, &older(&[("left:1in;top:72pt", "left:2in;top:90.5pt")])),
        [
            r#"slide cSld.controls.control.geometry.x: "72" => "144""#,
            r#"slide cSld.controls.control.geometry.y: "72" => "90.5""#
        ]
    );
}

/// A choice for the Mac's drawing, or two that are for other programs.
#[test]
fn a_choice_for_other_programs_is_passed_over() {
    let slide = |shapes: &str| deck(vec![RawSlide::new(1, shapes)]);
    let shape = |text: &str| text_shape(2, "Box", None, text);
    let block = |choices: &[(&str, &str)], fallback: &str| {
        let choices: Vec<String> = choices
            .iter()
            .map(|(requires, text)| {
                format!(r#"<mc:Choice xmlns:{requires}="urn:x" Requires="{requires}">{}</mc:Choice>"#, shape(text))
            })
            .collect();
        slide(&format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">{}<mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#,
            choices.concat()
        ))
    };
    let words = |deck: &Presentation| {
        deck.slides[0]
            .shapes
            .iter()
            .map(|s| s.text.iter().flatten().map(Paragraph::text).collect::<String>())
            .collect::<Vec<_>>()
    };
    assert_eq!(words(&block(&[("ma", "Mac"), ("p14", "Ours")], &shape("Others"))), ["Ours"]);
    assert_eq!(words(&block(&[("ma", "Mac"), ("v", "VML")], &shape("Others"))), ["Others"]);
    assert_eq!(words(&block(&[("p14", "Ours"), ("ma", "Mac")], &shape("Others"))), ["Ours"]);
    // Nothing else is there: the last of them stands for the block.
    assert_eq!(words(&block(&[("ma", "Mac")], "")), ["Mac"]);
}

/// What a control was set to is in a binary that its XML names.
#[test]
fn what_a_control_was_set_to_is_compared() {
    let base = read(&everything());
    let other = with(&[("ppt/activeX/activeX1.bin", &[("was set to", "is now set to")])]);
    let said = said_between(&base, &other);
    assert!(matches!(&said[..], [one] if one.starts_with("slide cSld.controls.control.id: \"xml, ")), "{said:?}");
}

/// A drawing for PowerPoint 2007 that cannot be read leaves an object
/// without its picture, which a warning says.
/// Frames, relationships, and slides may name one part again and again, and
/// a small file could take minutes. The reader gets three times the size of
/// all parts here, and takes up more than half of them twice: a chart for its
/// data and for the rest.
#[test]
fn a_part_that_is_named_often_is_read_once() {
    let mut deck = members(&everything().to_bytes());
    for (name, content) in &mut deck {
        let Ok(text) = std::str::from_utf8(content) else { continue };
        let mut text = text.to_owned();
        if name.starts_with("ppt/slides/_rels/") || name.starts_with("ppt/charts/_rels/") {
            let start = text.find("<Relationship ").unwrap();
            let end = text.rfind("</Relationships>").unwrap();
            let all = text[start..end].to_owned();
            let again: String = (0..40).map(|n| all.replace("Id=\"", &format!("Id=\"n{n}"))).collect();
            text.insert_str(end, &again);
        } else if name.starts_with("ppt/slides/") {
            let frames: String = text
                .split_inclusive("</p:graphicFrame>")
                .filter_map(|s| Some(&s[s.find("<p:graphicFrame>")?..]))
                .collect();
            text = text.replace("</p:spTree>", &format!("{}</p:spTree>", frames.repeat(40)));
        } else if text.starts_with('<') && !name.contains("[Content_Types]") {
            let end = text.rfind("</").unwrap_or(text.len());
            text.insert_str(end, &format!("<!--{}-->", "x".repeat(100_000)));
        }
        *content = text.into_bytes();
    }
    let mut limits = pptdif::Limits::default();
    limits.package.max_total_bytes = 3 * deck.iter().map(|(_, content)| content.len() as u64).sum::<u64>();
    let deck = pptdif::read_bytes_with(stored(&deck), &limits).unwrap();
    assert!(deck.slides.iter().any(|s| s.shapes.len() > 200));
}

#[test]
fn a_damaged_drawing_is_a_warning() {
    let raw = everything();
    assert_eq!(read(&raw).warnings, []);
    let broken =
        pptdif::read_bytes(edited(&raw, &[("ppt/drawings/vmlDrawing1.vml", "</v:shape>", "</v:shap>")])).unwrap();
    assert!(broken.warnings.iter().any(|w| w.message.contains("vmlDrawing1.vml")), "{:?}", broken.warnings);
    assert_same(&broken);
}

/// Slides are numbered in the file, and a zoom names one by its number.
#[test]
fn a_zoom_compares_by_the_slide_and_the_section_it_leads_to() {
    let base = read(&everything());
    let leads = with(&[(ZOOMS, &[(r#"sldId="257" cId"#, r#"sldId="258" cId"#)])]);
    assert_eq!(said_between(&base, &leads), [r#"shape graphicData.sldZm.sldZmObj.sldId: "slide 2" => "slide 3""#]);
    // Numbered anew, it leads to the same slide.
    let numbered = [
        (PRESENTATION, &[(r#"id="257""#, r#"id="300""#)][..]),
        (ZOOMS, &[(r#"sldId="257" cId"#, r#"sldId="300" cId"#)]),
    ];
    assert_eq!(said_between(&base, &with(&numbered)), [""; 0]);
    // And the same number may come to be another slide's.
    let exchanged = with(&[(
        PRESENTATION,
        &[(r#"id="257""#, r#"id="X""#), (r#"id="258""#, r#"id="257""#), (r#"id="X""#, r#"id="258""#)],
    )]);
    assert_eq!(said_between(&base, &exchanged), [r#"shape graphicData.sldZm.sldZmObj.sldId: "slide 2" => "slide 3""#]);

    let (works, money) = ("{00000000-0000-0000-0000-000000000000}", "{00000000-0000-0000-0000-000000000001}");
    let new = "{12345678-0000-0000-0000-00000000ABCD}";
    let numbered = [(PRESENTATION, &[(money, new)][..]), (ZOOMS, &[(money, &new.to_lowercase())])];
    assert_eq!(said_between(&base, &with(&numbered)), [""; 0]);
    let exchanged = with(&[(PRESENTATION, &[(works, "X"), (money, works), ("X", money)])]);
    assert_eq!(
        said_between(&base, &exchanged),
        [
            r#"shape graphicData.sectionZm.sectionZmObj.sectionId: "section \"Money\"" => "section \"Works\"""#,
            r#"shape graphicData.summaryZm.summaryZmObj.sectionId: "section \"Works\"" => "section \"Money\"""#,
            r#"shape graphicData.summaryZm.summaryZmObj[2].sectionId: "section \"Money\"" => "section \"Works\"""#,
        ]
    );
}

/// A link that starts a custom show names it by its number.
#[test]
fn a_link_to_a_custom_show_compares_by_the_show() {
    let shows = |shows: &[(&str, u32)], action: u32| {
        let list: Vec<String> = shows
            .iter()
            .map(|(name, id)| {
                format!(r#"<p:custShow name="{name}" id="{id}"><p:sldLst><p:sld r:id="rId2"/></p:sldLst></p:custShow>"#)
            })
            .collect();
        let shape = text_shape(2, "Box", None, "Go").replace(
            r#"name="Box"/>"#,
            &format!(r#"name="Box"><a:hlinkClick r:id="" action="ppaction://customshow?id={action}&amp;return=true"/></p:cNvPr>"#),
        );
        read(
            &RawDeck::new()
                .slide(RawSlide::new(1, &shape))
                .presentation_xml(&format!("<p:custShowLst>{}</p:custShowLst>", list.concat())),
        )
    };
    let base = shows(&[("Short", 0), ("Long", 1)], 0);
    assert_eq!(said_between(&base, &shows(&[("Short", 1), ("Long", 0)], 1)), [""; 0]);
    assert_eq!(
        said_between(&base, &shows(&[("Short", 1), ("Long", 0)], 0)),
        [r#"shape link: "custom show \"Short\", return=true" => "custom show \"Long\", return=true""#]
    );
    // One the deck doesn't have stays as the file has it.
    assert_eq!(
        said_between(&base, &shows(&[("Short", 0), ("Long", 1)], 7)),
        [r#"shape link: "custom show \"Short\", return=true" => "ppaction://customshow?id=7&return=true""#]
    );
    let here = with(&[(SHAPES, &[("customshow?id=0", "customshow?id=3")])]);
    assert_eq!(count(&compare(&read(&everything()), &here)), 1);
}

/// That something is there is not the value `1`, which a file may give it.
#[test]
fn what_is_only_there_reads_apart_from_a_value() {
    let odd = |inner: &str| {
        let shape = placed_box(2, "Box", "Go", (0, 0, 914_400, 914_400), "");
        let own = format!(r#"<a:extLst><a:ext uri="{{0}}">{inner}</a:ext></a:extLst></p:spPr>"#);
        deck(vec![RawSlide::new(1, &shape.replace("</p:spPr>", &own))])
    };
    let said_of = |a: &str, b: &str| said_between(&odd(a), &odd(b));
    assert_eq!(said_of("", "<a:odd/>"), [r#"format odd: null => "1""#]);
    assert_eq!(said_of("<a:odd/>", r#"<a:odd val="1"/>"#), [r#"format odd: "1 (without a value)" => "1""#]);
    assert_eq!(
        said_of(r#"<a:odd val="1"><a:in x="2"/></a:odd>"#, r#"<a:odd><a:in x="2"/></a:odd>"#),
        [r#"format odd: "1" => null"#]
    );
    assert_eq!(said_of("", r#"<a:odd a="1" b="none"/>"#), [r#"format odd: null => "a=1, b=none""#]);
    assert_eq!(
        said_of("<a:oddLst/>", "<a:oddLst>none</a:oddLst>"),
        [r#"format oddLst: "none (an empty list)" => "none""#]
    );
}

/// The password to change a deck is there or not, and another or not. Its
/// hash is nobody's business.
#[test]
fn a_password_to_modify_is_said_without_its_hash() {
    let base = read(&everything());
    let verifier = r#"<p:modifyVerifier algorithmName="SHA-512" hashData="AAAA" saltData="BBBB" spinValue="100000"/>"#;
    let without = with(&[(PRESENTATION, &[(verifier, "")])]);
    let said = said_between(&without, &base);
    assert!(matches!(&said[..], [one] if one.starts_with(r#"deck passwordToModify: null => "set, "#)), "{said:?}");
    let another = said_between(&base, &with(&[(PRESENTATION, &[("AAAA", "CCCC")])]));
    assert!(matches!(&another[..], [one] if !one.contains("CCCC") && !one.contains("null")), "{another:?}");
}

/// Objects of a deck without any drawing, or with one that says nothing.
#[test]
fn an_object_without_a_picture_has_none() {
    let object = |inner: &str| {
        let ole = format!(
            r#"<p:oleObj spid="_x0000_s9" name="Sheet" r:id="rIdOle" progId="Excel.Sheet.12"><p:embed/>{inner}</p:oleObj>"#
        );
        deck(vec![RawSlide::new(1, &frame(4, "Object", uri::OLE, &ole)).part(
            "rIdOle",
            "package",
            "embeddings/a.xlsx",
            b"x",
        )])
    };
    assert_same(&object(""));
    let pictured = object(r#"<p:pic><p:blipFill><a:blip r:embed="rIdNone"/></p:blipFill><p:spPr/></p:pic>"#);
    assert_eq!(said_between(&object(""), &pictured).len(), 1);
}
