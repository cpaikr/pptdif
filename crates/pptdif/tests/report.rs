//! The HTML report: self-contained, drawn from the comparison, escaped.

mod common;

use common::{compare, deck, edited, read, saved};
use pptdif::diff::{Comparison, Kind};
use pptdif::html::{Images, NoImage, SlideImage, TableLayout, render};
use pptdif::model::Presentation;
use pptdif_fixtures::{RawSlide, content_slide, everything, paragraphs_shape, placed_box, smartart, text_shape};

const INCH: i64 = 914_400;

/// The report reads in the later deck's order: an added slide where it was
/// added, a removed one after the slide it followed, under its old number.
#[test]
fn slides_read_in_the_later_decks_order() {
    let slide = |title: &str| content_slide(title, &[&format!("{title} text that only this slide has")]);
    let a = deck(vec![slide("Cover"), slide("Risks"), slide("Costs"), slide("Appendix")]);
    let b = deck(vec![slide("Cover"), slide("Costs"), slide("Sensitivity"), slide("Appendix")]);
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    let nav = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
    let titles = ["Cover", "Risks", "Costs", "Sensitivity", "Appendix"];
    for place in [nav, &html[html.find("id=\"pairs\"").unwrap()..]] {
        let at: Vec<usize> = titles.iter().map(|t| place.find(t).unwrap()).collect();
        assert!(at.is_sorted(), "{at:?}");
    }
    assert!(nav.contains(r#"<span class="no">이전 2</span><span class="t">Risks"#), "{nav}");
    assert!(nav.contains(r#"<span class="no">3</span><span class="t">Sensitivity"#), "{nav}");
    // The differences are numbered in the same order.
    let data = &html[html.find(r#"id="diffs">"#).unwrap()..];
    assert!(data.find(r#""status":"removed""#).unwrap() < data.find(r#""status":"added""#).unwrap());
}

/// Removed slides that lead the deck or follow one another keep their order.
#[test]
fn removed_slides_keep_their_places() {
    let slide = |title: &str| content_slide(title, &[&format!("{title} text that only this slide has")]);
    let a = deck(["Alpha", "Bravo", "Cost", "Delta", "Echo", "Final"].map(slide).to_vec());
    let b = deck(["Final", "Cost"].map(slide).to_vec());
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    let nav = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
    let numbers: Vec<&str> = nav.split(r#"class="no">"#).skip(1).map(|s| &s[..s.find('<').unwrap()]).collect();
    assert_eq!(numbers, ["이전 1", "이전 2", "1", "2", "이전 4", "이전 5"]);
}

/// What was not compared, or not as closely as the rest, is said in Korean,
/// above the slides and with whose it is.
#[test]
fn notices_are_for_the_reader() {
    let (mut a, b) = pair();
    let mut c = compare(&a, &b);
    let notices = |c: &Comparison, a: &Presentation| -> Vec<String> {
        let html = render(c, a, &b, None);
        let parts = html.split(r#"<p class="warn">"#).skip(1);
        parts.map(|p| p[..p.find("</p>").unwrap()].to_owned()).collect()
    };
    assert_eq!(notices(&c, &a), [""; 0]);
    a.unread = vec!["ppt/media/<1>.mp4".to_owned(), "ppt/media/media2.mp4".to_owned()];
    (c.fell_back, c.tables_by_text) = (true, true);
    let said = notices(&c, &a);
    let unread =
        "이전 파일(a.pptx)에 읽지 못해 비교하지 못한 내용이 있습니다: ppt/media/&lt;1&gt;.mp4, ppt/media/media2.mp4";
    assert_eq!(said[0], unread);
    assert!(said[1].contains("가까운 위치끼리") && said[2].contains("아주 큰 표는"), "{said:?}");
}

/// Slides that PowerPoint gave no image of are drawn as shapes and text, and
/// named; the reason is in the tooltip.
#[test]
fn slides_without_an_image_are_named() {
    let slide = |n: usize, word: &str| content_slide(&format!("Title {n}"), &[&format!("{word} figures of year {n}")]);
    let of = |word: &str| deck((1..=5).map(|n| slide(n, if n == 2 { "Same" } else { word })).collect());
    let (a, b) = (of("Old"), of("New"));
    let c = compare(&a, &b);
    assert_eq!(Images::wanted(&c), [[1, 3, 4, 5]; 2]);
    let image = || SlideImage { uri: "data:image/png;base64,AAAA".to_owned(), ..SlideImage::default() };
    let notice = |images: &Images| {
        let html = render(&c, &a, &b, Some(images));
        html.split_once(r#"<p class="warn" title=""#).map(|(_, rest)| rest[..rest.find("</p>").unwrap()].to_owned())
    };
    // Only what somebody else said stays as it is.
    let said = || "said".to_owned();
    for (why, korean) in [
        (NoImage::NotWindows, "슬라이드 그림은 Windows에서"),
        (NoImage::NoPowerPoint, "이 컴퓨터에 PowerPoint가 설치되어"),
        (NoImage::TooLong(std::time::Duration::from_secs(300)), "PowerPoint가 300초 안에"),
        (NoImage::Busy, "PowerPoint가 다른 작업 중이거나 대화 상자가 열려 있어"),
        (NoImage::NoCopy(said()), "PowerPoint로 열 사본을 만들지 못했습니다: said\""),
        (NoImage::NoPowerShell(said()), "PowerShell을 실행하지 못했습니다: said\""),
    ] {
        let said = notice(&Images { why: Some(why), ..Images::default() }).unwrap();
        assert!(said.starts_with(korean), "{said}");
    }
    let mut images = Images { why: Some(NoImage::Refused("It is <damaged>".to_owned())), ..Images::default() };
    let none = "PowerPoint가 그림을 만들지 못했습니다: It is &lt;damaged&gt;\">PowerPoint로 슬라이드 그림을 만들지 못해 도형과 글자만으로 나타냈습니다.";
    assert_eq!(notice(&images).unwrap(), none);
    images.other = [1, 3, 4, 5].map(|n| (n, image())).into();
    images.base.insert(1, image());
    let some = "\">PowerPoint로 그림을 만들지 못한 슬라이드는 도형과 글자만으로 나타냈습니다 (이전 3-5).";
    assert!(notice(&images).unwrap().ends_with(some));
    images.base = images.other.clone();
    assert_eq!(notice(&images), None);
}

/// The page's data on its differences.
fn differences(html: &str) -> serde_json::Value {
    let start = r#"id="diffs">"#;
    let data = &html[html.find(start).unwrap() + start.len()..];
    serde_json::from_str(&data[..data.find("</script>").unwrap()]).unwrap()
}

/// The names of the properties that changed, as the page has them.
fn labels(html: &str) -> std::collections::BTreeSet<String> {
    let differences = differences(html);
    let props = differences.as_array().unwrap().iter().filter_map(|d| d["props"].as_array()).flatten();
    props.map(|p| p[0].as_str().unwrap().to_owned()).collect()
}

fn pair() -> (Presentation, Presentation) {
    let a = deck(vec![
        content_slide("Plan <draft>", &["Order the timber railings this week", "Book the crane"]),
        RawSlide::new(
            1,
            &[
                text_shape(2, "Title 1", Some(("title", 0)), "Site"),
                placed_box(5, "Note", "Gate", (INCH, INCH, INCH, INCH), ""),
            ]
            .concat(),
        ),
    ]);
    let b = deck(vec![
        content_slide("Plan <draft>", &["Order the steel railings this week", "Book the crane"]),
        RawSlide::new(
            1,
            &[
                text_shape(2, "Title 1", Some(("title", 0)), "Site"),
                placed_box(5, "Note", "Gate", (3 * INCH, INCH, INCH, INCH), ""),
            ]
            .concat(),
        ),
        content_slide("Next steps", &["Inspect"]),
    ]);
    (a, b)
}

#[test]
fn the_report_is_one_self_contained_document() {
    let (a, b) = pair();
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    assert!(html.starts_with("<!doctype html>") && html.ends_with("</html>\n"));
    for external in ["src=\"http", "href=\"http", "url(http", "<link", "@import"] {
        assert!(!html.contains(external), "{external}");
    }
    // Every slide pair appears by id, and every change is in the page's data.
    for pair in &c.slides {
        assert!(html.contains(&format!("id=\"{}\"", pair.id)));
        for change in &pair.changes {
            assert!(html.contains(&format!("\"id\":\"{}\"", change.id)), "{}", change.id);
        }
    }
    // The keys that step through the changes are named beside the slides.
    assert!(html.contains("<kbd>Shift</kbd> + <kbd>J</kbd></dt><dd>다음 변경 슬라이드</dd>"));
    // What only keys do beside a keyboard has buttons for a phone.
    for id in ["prevslide", "nextslide", "prevhit", "nexthit"] {
        assert!(html.contains(&format!(r#"<button type="button" id="{id}" aria-label=""#)), "{id}");
    }
    // Each toggle names its key; formatting, position and size start
    // hidden, and their differences say so for the toggle to show them.
    for (id, key) in [("only", 'O'), ("expand", 'E'), ("drawn", 'H'), ("fmtck", 'F')] {
        assert!(
            html.contains(&format!("id=\"{id}\""))
                && html.contains(&format!("<kbd aria-hidden=\"true\">{key}</kbd></label>"))
        );
    }
    assert!(html.contains(r#"id="fmtck" aria-keyshortcuts"#));
    assert!(html.contains("서식, 위치/크기 변경 표시 (F)"));
    assert!(html.contains(r#""format":false"#));
    // The marks start drawn, and the keys that step through them are told
    // apart, to rest while the marks are off.
    assert!(html.contains(r#"id="drawn" checked"#));
    assert_eq!(html.matches(r#"<dt class="step">"#).count(), 5);
    assert!(html.contains(r#"<dt class="step"><kbd>C</kbd></dt><dd>차이 설명 복사</dd>"#));
    // The card holds buttons once pinned, so it is no tooltip.
    assert!(html.contains(r#"<div id="tip" role="group" aria-label="차이 설명" hidden></div>"#));
    // Changed slides alone are shown at first; unchanged ones stay a
    // switch away, and nothing is unfolded.
    assert!(html.contains(r#"id="only" checked"#));
    assert!(!html.contains(r#"id="expand" checked"#));
    // A slide's count sits apart for the page to lower while formatting,
    // position and size are hidden.
    assert!(html.contains(r#"<span class="n"><span class="c">"#));
    // Slide text is escaped; changed words are marked where they sit.
    assert!(html.contains("Plan &lt;draft&gt;") && !html.contains("Plan <draft>"));
    assert!(html.contains("<mark>steel</mark>") && html.contains("<mark>timber</mark>"));
    // The added slide's missing side is its empty frame, marked as the
    // counterpart of the slide on the other side.
    assert_eq!(html.matches(r#"class="slide none d""#).count(), 1);
    // The separate change list is gone: differences are on the slides.
    assert!(!html.contains("class=\"change "));
    // The moved box is marked on both sides as one difference; the edited
    // bullet's paragraph is marked on both sides as another.
    let data = &html[html.find(r#"id="diffs">"#).unwrap()..];
    let diffs: serde_json::Value =
        serde_json::from_str(&data[data.find('>').unwrap() + 1..data.find("</script>").unwrap()]).unwrap();
    // Every difference has a place on the page.
    for n in 0..diffs.as_array().unwrap().len() {
        let n = n.to_string();
        assert!(
            html.split("data-d=\"").skip(1).any(|s| s[..s.find('"').unwrap()].split(' ').any(|x| x == n)),
            "difference {n} is not drawn"
        );
    }
    let geometry = diffs.as_array().unwrap().iter().position(|d| d["id"] == "p2:geometry:s5:s5").unwrap();
    assert_eq!(html.matches(&format!(r#"data-d="{geometry}" data-s="changed""#)).count(), 2);
    let text = diffs.as_array().unwrap().iter().position(|d| d["kind"] == "텍스트").unwrap();
    assert_eq!(html.matches(r#"class="para d" "#).count(), 2);
    assert!(html.contains(&format!(r#"data-d="{text}""#)));
    // The card's text: the sentence once, its changed word in place.
    assert_eq!(
        diffs[text]["merged"],
        serde_json::json!([
            ["same", "Order the "],
            ["old", "timber"],
            ["new", "steel"],
            ["same", " railings this week"]
        ])
    );
    // A change without texts has none.
    assert!(diffs[geometry]["merged"].is_null());
}

/// A copied difference says which slide it is on, in both decks where the
/// numbers differ, and carries both texts in full where the card cuts them.
#[test]
fn a_difference_can_be_copied_on_its_own() {
    let long = "This sentence stays as it was. ".repeat(12);
    let body = |word: &str| format!("Order the {word} railings. {}", long.trim_end());
    let a = deck(vec![
        content_slide("Plan", &["Site opens in March"]),
        content_slide("Railings", &[&body("timber")]),
        content_slide("Dropped", &["Only the earlier deck has this"]),
    ]);
    let b = deck(vec![
        content_slide("Summary", &["Only the later deck has this"]),
        content_slide("Plan", &["Site opens in March"]),
        content_slide("Railings", &[&body("steel")]),
    ]);
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    let data = &html[html.find(r#"id="diffs">"#).unwrap()..];
    let diffs: serde_json::Value =
        serde_json::from_str(&data[data.find('>').unwrap() + 1..data.find("</script>").unwrap()]).unwrap();
    let places: Vec<&str> = diffs.as_array().unwrap().iter().map(|d| d["place"].as_str().unwrap()).collect();
    assert_eq!(places, ["슬라이드 1", "슬라이드 3 (이전 2)", "이전 슬라이드 3"]);
    assert!(diffs[1]["merged"].to_string().contains('…'), "{}", diffs[1]);
    assert_eq!(diffs[1]["base"]["text"], body("timber"));
    assert_eq!(diffs[1]["other"]["text"], body("steel"));
}

#[test]
fn a_text_only_its_format_changed_is_shown_once() {
    let slide = |properties: &str| {
        let run = format!("<a:r>{properties}<a:t>Order the railings</a:t></a:r>");
        deck(vec![RawSlide::new(1, &paragraphs_shape(3, "Body", Some(("body", 1)), &[&run]))])
    };
    let (a, b) = (slide(""), slide(r#"<a:rPr b="1"/>"#));
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    assert!(html.contains(r#""merged":[["same","Order the railings"]]"#));
}

/// Properties have Korean names, and so has the deck. What the file alone has
/// a name for keeps that one.
#[test]
fn properties_and_the_deck_have_korean_names() {
    let raw = everything();
    let a = read(&raw);
    let edits = [
        ("ppt/presentation.xml", r#"cx="12192000""#, r#"cx="9144000""#),
        ("ppt/slides/slide1.xml", r#"descr="A round sign""#, r#"descr="A square sign""#),
        ("ppt/slides/slide1.xml", r#"numCol="2""#, r#"numCol="3""#),
        ("ppt/slides/slide1.xml", r#"prst="perspectiveFront""#, r#"prst="orthographicFront""#),
    ];
    let b = pptdif::read_bytes(edited(&raw, &edits)).unwrap();
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    for name in ["프레젠테이션", "슬라이드 크기", "대체 텍스트", "글상자 단 수", "3차원 장면 camera"]
    {
        assert!(html.contains(name), "{name}");
    }
    let c = compare(&a, &saved("powerpoint-saved.pptx"));
    let labels = labels(&render(&c, &a, &saved("powerpoint-saved.pptx"), None));
    let own_terms: Vec<&String> = labels.iter().filter(|l| l.starts_with(|c: char| c.is_ascii())).collect();
    assert_eq!(own_terms, ["hf", "kinsoku", "showSpecialPlsOnTitleSld"]);
}

/// The text of a `SmartArt` is drawn in its frame, box by box, and marked like
/// any other.
#[test]
fn smartart_is_drawn_as_its_text() {
    const DATA: &str = "ppt/diagrams/data1.xml";
    let edits = [
        (DATA, "Runs the port", "Runs the old port"),
        (DATA, "00AAFF", "0055FF"),
        (DATA, r#"custScaleX="150000""#, r#"custScaleX="50000""#),
        (DATA, r#"<a:ln w="12700"/>"#, r#"<a:ln w="38100"/>"#),
        (DATA, "layout/orgChart1", "layout/hierarchy1"),
        (DATA, "colors/accent1_2", "colors/accent2_1"),
    ];
    let (a, b) = (read(&smartart()), pptdif::read_bytes(edited(&smartart(), &edits)).unwrap());
    let html = render(&compare(&a, &b), &a, &b, None);
    let boxes = html.split(r#"class="shape k-diagram"#).skip(1).filter_map(|shape| shape.split("</div>").next());
    let people: Vec<&str> = boxes.filter(|shape| shape.contains("Harbour master")).collect();
    assert!(people.len() == 2 && people.iter().all(|shape| shape.contains(">Clerk</p>")), "{html}");
    assert!(people[0].contains(">Runs the port</p>"), "{}", people[0]);
    assert!(people[1].contains(">Runs the <mark>old </mark>port</p>"), "{}", people[1]);
    let labels: Vec<String> = labels(&html).into_iter().collect();
    let expected =
        ["SmartArt 레이아웃", "SmartArt 색", "상자 rootText 너비 배율", "상자 윗상자와의 연결선 선", "상자 채우기"];
    assert_eq!(labels, expected);
}

/// A box without a text says that it is one, on the slide and in the card, but
/// only where it differs.
#[test]
fn an_empty_box_reads_as_one() {
    const DATA: &str = "ppt/diagrams/data1.xml";
    let shown = |from: &str, to: &str| {
        let (a, b) = (read(&smartart()), pptdif::read_bytes(edited(&smartart(), &[(DATA, from, to)])).unwrap());
        let html = render(&compare(&a, &b), &a, &b, None);
        (html.matches(">(빈 상자)</p>").count(), differences(&html)[0].clone())
    };
    let (drawn, card) = shown(r#"custScaleX="150000""#, r#"custScaleX="50000""#);
    assert_eq!((drawn, &card["merged"]), (2, &serde_json::json!([["same", "(빈 상자)"]])), "{card}");
    let (drawn, card) = shown("<a:t>Riggers</a:t>", "<a:t></a:t>");
    assert_eq!((drawn, &card["base"]["text"], &card["other"]["text"]), (1, &"Riggers".into(), &"(빈 상자)".into()));
}

/// A renamed shape or another layout is formatting in the report, unless
/// something else about the shape or slide changed with it.
#[test]
fn a_new_name_or_layout_alone_is_formatting() {
    let slide = || deck(vec![RawSlide::new(1, &text_shape(2, "Title 3", Some(("title", 0)), "Scope"))]);
    let formats = |edit: fn(&mut pptdif::model::Slide)| -> Vec<bool> {
        let (a, mut b) = (slide(), slide());
        edit(&mut b.slides[0]);
        let c = compare(&a, &b);
        assert!(c.slides[0].changes.iter().all(|c| matches!(c.kind, Kind::Slide | Kind::Shape)), "{c:?}");
        let html = render(&c, &a, &b, None);
        differences(&html).as_array().unwrap().iter().map(|d| d["format"].as_bool().unwrap()).collect()
    };
    assert_eq!(formats(|s| s.shapes[0].name = "Title 1".into()), [true]);
    assert_eq!(formats(|s| s.layout = Some("Basic".into())), [true]);
    assert_eq!(
        formats(|s| {
            s.shapes[0].name = "Title 1".into();
            s.shapes[0].hidden = true;
        }),
        [false]
    );
    assert_eq!(
        formats(|s| {
            s.layout = Some("Basic".into());
            s.hidden = true;
        }),
        [false]
    );
}

#[test]
fn table_cells_are_drawn_and_marked_on_the_slide() {
    let table =
        |value: &str| RawSlide::new(1, &pptdif_fixtures::table(4, "Table 1", &[&["Unit", "A"], &["Value", value]]));
    let (a, b) = (deck(vec![table("81")]), deck(vec![table("941")]));
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    // One cell differs: it is a marked grid cell on each side, and the
    // data carries both values for the card.
    assert_eq!(html.matches(r#"class="cell d""#).count(), 2, "{html}");
    assert!(html.contains("grid-area:2/2/span 1/span 1"));
    assert!(html.contains(r#""text":"81""#) && html.contains(r#""text":"941""#));
    // Both values are numbers, so the card also gets their difference.
    assert!(html.contains(r#""dif":{"text":"+860","pct":"+1,061.7%"}"#), "{html}");
}

#[test]
fn reflowed_table_uses_the_image_bounds_and_tracks_only_on_the_measured_side() {
    let slide = |rows: &[&[&str]]| RawSlide::new(1, &pptdif_fixtures::table(4, "Stock", rows));
    let a = deck(vec![slide(&[&["Item", "Qty"], &["Total", "5"]])]);
    let b = deck(vec![slide(&[&["Item", "Qty"], &["Beans", "2"], &["Total", "7"]])]);
    let layout = TableLayout {
        x: 1_219_200,
        y: 685_800,
        cx: 6_096_000,
        cy: 2_743_200,
        widths: vec![4_000_000, 2_096_000],
        heights: vec![700_000, 1_343_200, 700_000],
    };
    let image = SlideImage { uri: "data:image/png;base64,AAAA".to_owned(), tables: [(4, layout)].into() };
    let mut images = Images::default();
    // The same shape id on the earlier slide has fewer rows. Reject
    // mismatched measurements as a unit, including the outer rectangle.
    images.base.insert(1, image.clone());
    images.other.insert(1, image);
    for (left, right) in [(&a, &b), (&b, &a)] {
        let c = compare(left, right);
        let html = render(&c, left, right, Some(&images));
        assert_eq!(html.matches("left:10.000%;top:10.000%;width:50.000%;height:40.000%").count(), 1);
        assert_eq!(
            html.matches("grid-template-columns:4000000fr 2096000fr;grid-template-rows:700000fr 1343200fr 700000fr")
                .count(),
            1
        );
        assert!(html.contains("grid-template-rows:370840fr 370840fr\""));
        assert!(html.contains(r#"class="cell d" style="grid-area:3/2/"#));
        let plain = render(&c, left, right, None);
        assert!(plain.contains("grid-template-rows:370840fr 370840fr 370840fr"));
    }
}

/// A table whose data cells have no counterpart is one difference on each
/// side, while the comparison still lists its rows and columns.
#[test]
fn a_replaced_table_is_one_difference() {
    let slide = |name: &str, rows: &[&[&str]]| {
        RawSlide::new(
            1,
            &[text_shape(2, "Title 1", Some(("title", 0)), "Lease terms"), pptdif_fixtures::table(4, name, rows)]
                .concat(),
        )
    };
    let a = deck(vec![slide(
        "Old terms",
        &[
            &["Item", "Before", "After"],
            &["Notice", "30 days", "60 days"],
            &["Renewal", "None", "Once"],
            &["Deposit", "5", "7"],
        ],
    )]);
    let b = deck(vec![slide(
        "New terms",
        &[
            &["Item", "Details"],
            &["Tenant", "A bakery"],
            &["Notice", "Two months"],
            &["Renewal", "One time"],
            &["Deposit", "Seven"],
        ],
    )]);
    for (x, y, rows) in
        [(&a, &b, ("열 2개 삭제", "행 1개, 열 1개 추가")), (&b, &a, ("행 1개, 열 1개 삭제", "열 2개 추가"))]
    {
        let c = compare(x, y);
        let pair = &c.slides[0];
        assert!(pair.table_pairs[0].replaced, "{pair:?}");
        assert_eq!(pair.changes.iter().filter(|c| c.kind == Kind::Table).count(), 4);
        let html = render(&c, x, y, None);
        assert!(!html.contains(r#"class="cell d""#), "{html}");
        assert_eq!(html.matches(r#""label":"전체 교체""#).count(), 1);
        assert_eq!(html.matches("k-table d").count(), 2, "{html}");
        assert!(html.contains(rows.0) && html.contains(rows.1), "{html}");
        // The new name joins the replacement; the title did not change.
        assert!(html.contains(r#"["이름","#) && html.contains(r#"<span class="c">1</span>"#), "{html}");

        // Without the table changes there is nothing to fold.
        let only = |kind| {
            let mut c = c.clone();
            c.slides[0].changes.retain(|c| c.kind == kind);
            render(&c, x, y, None)
        };
        assert!(!only(Kind::Shape).contains("전체 교체") && only(Kind::Table).contains("전체 교체"));
    }
}

/// One corresponding data cell, or rows missing on one side only, is an edit.
#[test]
fn an_edited_table_is_not_replaced() {
    let slide = |rows: &[&[&str]]| RawSlide::new(1, &pptdif_fixtures::table(4, "Table 1", rows));
    let old = deck(vec![slide(&[&["Item", "2024", "2025"], &["Rent", "10", "11"], &["Power", "3", "4"]])]);
    for new in [
        slide(&[&["Item", "2024", "2025"], &["Rent", "10", "12"], &["Water", "8", "9"]]),
        slide(&[&["Item", "2024", "2025"]]),
    ] {
        let new = deck(vec![new]);
        let c = compare(&old, &new);
        assert!(c.slides.iter().flat_map(|p| &p.table_pairs).all(|t| !t.replaced));
        assert!(!render(&c, &old, &new, None).contains("전체 교체"));
    }
}

#[test]
fn only_texts_that_are_each_one_number_get_a_difference() {
    let slide = |paragraphs: &[&str]| {
        let shapes = [
            text_shape(2, "Title 1", Some(("title", 0)), "Results"),
            paragraphs_shape(3, "Body", Some(("body", 1)), paragraphs),
        ];
        deck(vec![RawSlide::new(1, &shapes.concat())])
    };
    let (a, b) = (slide(&["12.5%", "매출 1,200억원", "(200)", "0"]), slide(&["14.0%", "매출 1,300억원", "△150", "12"]));
    let c = compare(&a, &b);
    let html = render(&c, &a, &b, None);
    // A percentage's difference is in points; a number in a sentence has
    // none; an accounting negative reads as one; a base of 0 has no rate.
    assert!(html.contains(r#""dif":{"text":"+1.5%p","pct":"+12.0%"}"#), "{html}");
    assert!(html.contains(r#""dif":{"text":"+50","pct":"+25.0%"}"#));
    assert!(html.contains(r#""dif":{"text":"+12"}"#));
    assert_eq!(html.matches(r#""dif":{"#).count(), 3);
}

#[test]
fn slide_images_are_drawn_under_the_outlines() {
    let (a, b) = pair();
    let c = compare(&a, &b);
    let mut images = Images::default();
    images.base.insert(2, SlideImage { uri: "data:image/png;base64,AAAA".to_owned(), ..SlideImage::default() });
    let html = render(&c, &a, &b, Some(&images));
    assert!(html.contains("background-image:url('data:image/png;base64,AAAA')"));
    assert!(html.contains("slide imaged"));
}

#[test]
fn a_deck_against_itself_reports_no_changes() {
    let (a, _) = pair();
    let c = compare(&a, &a);
    let html = render(&c, &a, &a, None);
    assert!(!html.contains("data-d="));
    // The keys still work the search and the panel.
    assert!(html.contains(r#"class="keys""#));
    assert!(html.contains("pair same") && html.contains("차이 없음"));
    // With no changed slide to show, the unchanged ones are not hidden.
    assert!(html.contains(r#"id="only" aria-keyshortcuts"#));
}

#[test]
fn group_members_are_placed_through_their_group() {
    // A group at x = 2 in, 4 in wide, whose child frame is 0..2 in: a member
    // at child x = 1 in lands at slide x = 4 in (one third of 12 in).
    let member = placed_box(5, "Member", "m", (INCH, 0, INCH, INCH), "");
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="Pair"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{}" y="0"/><a:ext cx="{}" cy="{INCH}"/><a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{INCH}"/></a:xfrm></p:grpSpPr>{member}</p:grpSp>"#,
        2 * INCH,
        4 * INCH,
        2 * INCH
    );
    let d = deck(vec![RawSlide::new(1, &group)]);
    let c = compare(&d, &d);
    let html = render(&c, &d, &d, None);
    // The slide is 13.333 in wide: 4 in is 30%.
    assert!(html.contains(r#"title="Member""#));
    assert!(
        html.contains("left:30.000%"),
        "{}",
        &html[html.find("Member").unwrap() - 200..html.find("Member").unwrap()]
    );
}
