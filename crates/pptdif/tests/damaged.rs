//! Decks whose parts are damaged. A part that is empty, is another kind of
//! part, or goes on after its end reads as less than the deck holds, and a
//! comparison would report the rest as removed; so it is refused.

use pptdif::model::Presentation;
use pptdif::{Error, ErrorCode, read_bytes};
use pptdif_fixtures::{
    Edit, NAMESPACES, RawDeck, RawSlide, chart_frame, chart_part, charts, content_slide, everything, picture,
    renamed_member, smartart, table, text_shape,
};

const P188: &str = "http://schemas.microsoft.com/office/powerpoint/2018/8/main";

/// Every part the reader opens, one of each kind, by member name.
const PARTS: [&str; 15] = [
    "[Content_Types].xml",
    "_rels/.rels",
    "ppt/presentation.xml",
    "ppt/_rels/presentation.xml.rels",
    "ppt/commentAuthors.xml",
    "ppt/authors.xml",
    "ppt/tableStyles.xml",
    "ppt/theme/theme1.xml",
    "ppt/slideMasters/slideMaster1.xml",
    "ppt/slideLayouts/slideLayout2.xml",
    "ppt/slides/slide1.xml",
    "ppt/notesSlides/notesSlide1.xml",
    "ppt/comments/comment1.xml",
    "ppt/comments/modernComment2.xml",
    "ppt/charts/chart1.xml",
];

type Deck = fn() -> RawDeck;

/// Those that only the decks with more in them have.
const MORE_PARTS: [(&str, Deck); 5] = [
    ("ppt/charts/combined.xml", charts),
    ("ppt/charts/waterfall.xml", charts),
    ("ppt/drawings/drawing1.xml", charts),
    ("ppt/theme/themeOverride1.xml", everything),
    ("ppt/diagrams/data1.xml", smartart),
];

/// A deck with all of [`PARTS`].
fn whole() -> RawDeck {
    let main = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let chart = chart_part(&["Q1", "Q2"], &[("Spend", &[10.0, 12.0])]);
    let modern = format!(
        r#"<p188:cmLst xmlns:p188="{P188}" xmlns:a="{main}"><p188:cm id="{{1}}" authorId="{{A}}"><p188:txBody><a:bodyPr/><a:p><a:r><a:t>Agreed?</a:t></a:r></a:p></p188:txBody></p188:cm></p188:cmLst>"#
    );
    RawDeck::new()
        .slide(
            RawSlide::new(
                1,
                &[
                    text_shape(2, "Title 1", Some(("title", 0)), "Budget"),
                    table(3, "Costs", &[&["Item", "Cost"], &["Timber", "120"]]),
                    chart_frame(4, "Spend", "rIdC"),
                ]
                .concat(),
            )
            .notes("Speak slowly")
            .comments(1)
            .part("rIdC", "chart", "charts/chart1.xml", chart.as_bytes()),
        )
        .slide(content_slide("Risks", &["Weather"]).part(
            "rIdM",
            "comments",
            "comments/modernComment2.xml",
            modern.as_bytes(),
        ))
        .presentation_rel("commentAuthors", "commentAuthors.xml")
        .text_part(
            "ppt/commentAuthors.xml",
            r#"<p:cmAuthorLst xmlns:p="p"><p:cmAuthor id="0" name="Reviewer"/></p:cmAuthorLst>"#,
        )
        .presentation_rel("authors", "authors.xml")
        .text_part(
            "ppt/authors.xml",
            &format!(
                r#"<p188:authorLst xmlns:p188="{P188}"><p188:author id="{{A}}" name="Planner"/></p188:authorLst>"#
            ),
        )
        .presentation_rel("tableStyles", "tableStyles.xml")
        .text_part(
            "ppt/tableStyles.xml",
            &format!(
                r#"<a:tblStyleLst xmlns:a="{main}"><a:tblStyle styleId="{{1}}" styleName="Plain"/></a:tblStyleLst>"#
            ),
        )
}

fn read(deck: &RawDeck) -> Result<Presentation, Error> {
    read_bytes(deck.to_bytes())
}

#[test]
fn a_whole_deck_reads() {
    let deck = read(&whole()).unwrap();
    assert_eq!(deck.slides.len(), 2);
    let authors: Vec<_> = deck.slides.iter().map(|s| s.comments[0].author.as_deref()).collect();
    assert_eq!(authors, [Some("Reviewer"), Some("Planner")]);
    assert_eq!(deck.slides[0].notes.as_ref().map(Vec::len), Some(1));
    assert!(deck.slides[0].shapes[2].chart.is_some());
}

#[test]
fn a_part_that_is_empty_foreign_or_goes_on_is_refused() {
    let damages: [(&str, Edit); 6] = [
        ("empty", |_| String::new()),
        ("blank", |_| "<?xml version=\"1.0\"?>\n".to_owned()),
        ("foreign", |_| "<html><body>Sign in</body></html>".to_owned()),
        ("a second root", |xml| format!("{xml}{xml}")),
        ("another root after", |xml| format!("{xml}<x/>")),
        ("cut short", |xml| xml[..xml.len() - 3].to_owned()),
    ];
    let mut wrong = Vec::new();
    let parts = PARTS.map(|part| (part, whole as Deck)).into_iter().chain(MORE_PARTS);
    for (part, deck) in parts {
        for (damage, edit) in damages {
            match read(&deck().edit_part(part, edit)) {
                Err(e) if e.code == ErrorCode::InvalidXml => {}
                Err(e) => wrong.push(format!("{part}, {damage}: {:?} {e}", e.code)),
                Ok(deck) => wrong.push(format!("{part}, {damage}: read as {} slides", deck.slides.len())),
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn members_of_one_name_that_differ_are_refused() {
    let deck = |text: &str| {
        let slide = format!("<p:sld {NAMESPACES}><p:cSld><p:spTree>{text}</p:spTree></p:cSld></p:sld>");
        let deck = RawDeck::new().slide(content_slide("Agenda", &["Scope"])).text_part("ppt/slides/slideX.xml", &slide);
        read_bytes(renamed_member(deck.to_bytes(), "ppt/slides/slideX.xml", "ppt/slides/slide1.xml"))
    };
    // Which of the two PowerPoint shows is not known, so neither is what changed.
    let err = deck(&text_shape(2, "Title 1", Some(("title", 0)), "Budget")).unwrap_err();
    assert_eq!((err.code, err.message.contains("slide1.xml")), (ErrorCode::InvalidArchive, true), "{err}");
}

#[test]
fn relationships_of_one_id_are_refused() {
    let picture = picture(4, "Photo");
    let slide = RawSlide::new(1, &picture).part("rIdImg", "image", "media/image1.png", b"one").part(
        "rIdImg",
        "image",
        "media/image2.png",
        b"two",
    );
    let err = read(&RawDeck::new().slide(slide)).map(|deck| deck.slides.len()).unwrap_err();
    assert_eq!((err.code, err.message.contains("rIdImg")), (ErrorCode::InvalidXml, true), "{err}");
}
