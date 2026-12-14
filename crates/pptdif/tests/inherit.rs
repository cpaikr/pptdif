//! Inheritance: what slides take from layouts, masters, the theme, and the
//! presentation's default style, and how changes to those are reported.

use pptdif::diff::{self, Change, CompareOptions, Comparison, Kind, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{RawDeck, RawSlide, font_scheme, paragraphs_shape, placed_box, placeholder_def, text_shape};

const INCH: i64 = 914_400;

/// A deck whose content layout places the title at `title_at` (inches)
/// and whose master sets titles to `title_size` hundredths of a point, in
/// the theme's minor font `minor`.
fn deck_with(title_at: i64, title_size: u32, minor: &str, slide: RawSlide) -> Presentation {
    let layout = placeholder_def(2, "Title 1", ("title", 0), (title_at * INCH, INCH / 2, 8 * INCH, INCH), "");
    let styles = format!(
        r#"<p:titleStyle><a:lvl1pPr algn="l"><a:defRPr sz="{title_size}"><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2800"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr><a:lvl2pPr><a:defRPr sz="2400"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl2pPr></p:bodyStyle><p:otherStyle/>"#
    );
    let master = placeholder_def(2, "Title Placeholder 1", ("title", 0), (INCH, INCH / 2, 8 * INCH, INCH), "");
    let raw = RawDeck::new()
        .layout_shapes(1, &layout)
        .master(&master, &styles)
        .theme("Plain", &font_scheme("Georgia", minor))
        .presentation_xml(r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr sz="1800"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:defaultTextStyle>"#)
        .slide(slide);
    pptdif::read_bytes(raw.to_bytes()).unwrap()
}

fn title(text: &str) -> String {
    // A placeholder that writes no geometry and no size.
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

fn slide(extra: &str) -> RawSlide {
    RawSlide::new(1, &[title("Harbour"), extra.to_owned()].concat())
}

fn compare(a: &Presentation, b: &Presentation) -> Comparison {
    diff::compare("a.pptx", a, "b.pptx", b, CompareOptions::default())
}

fn changes(c: &Comparison) -> Vec<&Change> {
    c.slides.iter().flat_map(|p| &p.changes).collect()
}

#[test]
fn a_placeholder_takes_geometry_size_and_font_from_its_layout_master_and_theme() {
    let d = deck_with(2, 4400, "Calibri", slide(""));
    let t = &d.slides[0].shapes[0];
    assert!(t.geometry.is_none());
    assert_eq!(t.effective_geometry.map(|g| g.x), Some(2 * INCH));
    let run = &t.text.as_ref().unwrap()[0].runs[0].effective;
    assert_eq!(run.get("size").map(String::as_str), Some("44pt"));
    assert_eq!(run.get("font").map(String::as_str), Some("Georgia"));
    assert_eq!(t.text.as_ref().unwrap()[0].effective.get("align").map(String::as_str), Some("l"));
}

#[test]
fn a_text_box_takes_the_default_style() {
    let d = deck_with(2, 4400, "Calibri", slide(&placed_box(5, "Note", "Gate", (0, 0, INCH, INCH), "")));
    let run = &d.slides[0].shapes[1].text.as_ref().unwrap()[0].runs[0].effective;
    assert_eq!(
        (run.get("size").map(String::as_str), run.get("font").map(String::as_str)),
        (Some("18pt"), Some("Calibri"))
    );
}

#[test]
fn a_moved_layout_placeholder_is_one_layout_change_not_a_slide_change() {
    let (a, b) = (deck_with(2, 4400, "Calibri", slide("")), deck_with(3, 4400, "Calibri", slide("")));
    let c = compare(&a, &b);
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    let kinds: Vec<(Kind, Status)> = c.objects.iter().map(|o| (o.kind, o.status)).collect();
    assert_eq!(kinds, [(Kind::Layout, Status::Changed)]);
    assert_eq!(c.objects[0].properties[0].name, "placeholder");
}

#[test]
fn a_master_style_change_is_one_master_change() {
    let (a, b) = (deck_with(2, 4400, "Calibri", slide("")), deck_with(2, 4000, "Calibri", slide("")));
    let c = compare(&a, &b);
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(c.objects.len(), 1);
    assert_eq!((c.objects[0].kind, c.objects[0].properties[0].name), (Kind::Master, "titleStyle"));
}

#[test]
fn a_theme_font_change_is_one_theme_change() {
    let (a, b) = (deck_with(2, 4400, "Calibri", slide("")), deck_with(2, 4400, "Arial", slide("")));
    let c = compare(&a, &b);
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(c.objects.len(), 1);
    assert_eq!((c.objects[0].kind, c.objects[0].properties[0].name), (Kind::Theme, "minorFont"));
}

#[test]
fn writing_the_inherited_value_is_no_change_and_overriding_it_is_one() {
    let body = |run: &str| paragraphs_shape(3, "Body", Some(("body", 1)), &[run]);
    let plain = deck_with(2, 4400, "Calibri", slide(&body("<a:r><a:t>Order railings</a:t></a:r>")));
    let same = deck_with(2, 4400, "Calibri", slide(&body(r#"<a:r><a:rPr sz="2800"/><a:t>Order railings</a:t></a:r>"#)));
    assert!(changes(&compare(&plain, &same)).is_empty());
    let bigger =
        deck_with(2, 4400, "Calibri", slide(&body(r#"<a:r><a:rPr sz="3200"/><a:t>Order railings</a:t></a:r>"#)));
    let c = compare(&plain, &bigger);
    let f: Vec<&Change> = changes(&c).into_iter().filter(|c| c.kind == Kind::Format).collect();
    assert_eq!(f.len(), 1, "{:?}", changes(&c));
    let p = &f[0].properties[0];
    assert_eq!((p.name, p.base.as_str(), p.other.as_str()), ("size", Some("28pt"), Some("32pt")));
}

#[test]
fn a_slide_that_moves_its_placeholder_off_the_layout_is_a_geometry_change() {
    let moved = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:t>Harbour</a:t></a:r></a:p></p:txBody></p:sp>"#,
        4 * INCH,
        INCH / 2,
        8 * INCH,
        INCH
    );
    let a = deck_with(2, 4400, "Calibri", slide(""));
    let b = deck_with(2, 4400, "Calibri", RawSlide::new(1, &moved));
    let c = compare(&a, &b);
    let g: Vec<&Change> = changes(&c).into_iter().filter(|c| c.kind == Kind::Geometry).collect();
    assert_eq!(g.len(), 1, "{:?}", changes(&c));
    assert_eq!((g[0].properties[0].base.as_f64(), g[0].properties[0].other.as_f64()), (Some(144.0), Some(288.0)));
    let _ = text_shape;
}

fn objects_of(c: &Comparison) -> Vec<(Kind, &str)> {
    c.objects.iter().flat_map(|o| o.properties.iter().map(move |p| (o.kind, p.name))).collect()
}

#[test]
fn a_default_style_change_is_one_change() {
    let with = |sz: u32| {
        let raw = RawDeck::new()
            .presentation_xml(&format!(
                r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr sz="{sz}"/></a:lvl1pPr></p:defaultTextStyle>"#
            ))
            .slide(RawSlide::new(1, &placed_box(5, "Note", "Gate", (0, 0, INCH, INCH), "")));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let (a, b) = (with(1800), with(3600));
    assert_eq!(
        b.slides[0].shapes[0].text.as_ref().unwrap()[0].runs[0].effective.get("size").map(String::as_str),
        Some("36pt")
    );
    let c = compare(&a, &b);
    assert!(changes(&c).is_empty());
    assert_eq!(objects_of(&c), [(Kind::Master, "defaultTextStyle")]);
}

#[test]
fn a_default_paragraph_style_underlies_every_level() {
    let raw = RawDeck::new()
        .presentation_xml(r#"<p:defaultTextStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr><a:lvl1pPr algn="r"><a:defRPr sz="2000"/></a:lvl1pPr></p:defaultTextStyle>"#)
        .slide(RawSlide::new(1, &placed_box(5, "Note", "Gate", (0, 0, INCH, INCH), "")));
    let d = pptdif::read_bytes(raw.to_bytes()).unwrap();
    let level = &d.template.default_style[3];
    // Level 4 has only what defPPr gives, and defPPr sets no size.
    assert!(!level.run.contains_key("size"));
    assert_eq!(d.template.default_style[0].paragraph.get("align").map(String::as_str), Some("r"));
}

#[test]
fn repeated_layout_placeholders_pair_the_same_way_both_ways() {
    let two = format!(
        "{}{}",
        placeholder_def(2, "Title 1", ("title", 0), (0, 0, INCH, INCH), ""),
        placeholder_def(3, "Title 2", ("title", 0), (INCH, 0, INCH, INCH), "")
    );
    let with =
        |shapes: &str| pptdif::read_bytes(RawDeck::new().layout_shapes(1, shapes).slide(slide("")).to_bytes()).unwrap();
    let (a, b) = (with(&two), with(&placeholder_def(2, "Title 1", ("title", 0), (0, 0, INCH, INCH), "")));
    let one_sided = |c: &Comparison| {
        c.objects.iter().flat_map(|o| &o.properties).filter(|p| p.base.is_null() != p.other.is_null()).count()
    };
    assert_eq!((one_sided(&compare(&a, &b)), one_sided(&compare(&b, &a))), (1, 1));
}

#[test]
fn a_placeholder_named_only_by_index_takes_its_layouts_type() {
    let footer = placeholder_def(11, "Footer 1", ("ftr", 11), (0, 6 * INCH, 4 * INCH, INCH / 2), "");
    let styles = r#"<p:titleStyle/><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2800"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1200"/></a:lvl1pPr></p:otherStyle>"#;
    let on_slide = r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Footer"/><p:cNvSpPr/><p:nvPr><p:ph idx="11"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>Draft</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let raw = RawDeck::new().layout_shapes(1, &footer).master("", styles).slide(RawSlide::new(1, on_slide));
    let d = pptdif::read_bytes(raw.to_bytes()).unwrap();
    let run = &d.slides[0].shapes[0].text.as_ref().unwrap()[0].runs[0].effective;
    assert_eq!(run.get("size").map(String::as_str), Some("12pt"));
}

#[test]
fn a_slide_moved_to_another_layout_reports_what_it_now_inherits() {
    let layouts = |deck: RawDeck| {
        deck.layout_shapes(0, &placeholder_def(2, "Title 1", ("title", 0), (0, 0, 8 * INCH, INCH), ""))
            .layout_shapes(1, &placeholder_def(2, "Title 1", ("title", 0), (0, 3 * INCH, 8 * INCH, INCH), ""))
    };
    let on = |layout: usize| {
        let raw = layouts(RawDeck::new()).slide(RawSlide::new(layout, &title("Harbour")));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let c = compare(&on(0), &on(1));
    let kinds: Vec<Kind> = changes(&c).iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [Kind::Slide, Kind::Geometry], "{:?}", changes(&c));
    assert!(c.objects.is_empty());
}

#[test]
fn a_logo_on_the_master_is_a_master_change() {
    let with = |logo: &str| pptdif::read_bytes(RawDeck::new().master(logo, "").slide(slide("")).to_bytes()).unwrap();
    let c = compare(&with(""), &with(&placed_box(9, "Logo", "Harbour Co", (0, 0, INCH, INCH), "")));
    assert_eq!(objects_of(&c), [(Kind::Master, "shapes")]);
}

#[test]
fn a_slide_moved_between_two_layouts_of_one_name_is_reported() {
    let on = |layout: usize| {
        let raw = RawDeck::new()
            .layout_names(&["Content", "Content"])
            .layout_shapes(0, &placeholder_def(2, "Title 1", ("title", 0), (0, 0, 8 * INCH, INCH), ""))
            .layout_shapes(1, &placeholder_def(2, "Title 1", ("title", 0), (0, 3 * INCH, 8 * INCH, INCH), ""))
            .slide(RawSlide::new(layout, &title("Harbour")));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let c = compare(&on(0), &on(1));
    let kinds: Vec<Kind> = changes(&c).iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [Kind::Slide, Kind::Geometry], "{:?}", changes(&c));
    assert_eq!(changes(&c)[0].properties[0].name, "layout");
}

#[test]
fn a_banner_on_a_layout_is_a_layout_change() {
    let with = |banner: &str| {
        let raw = RawDeck::new().layout_shapes(1, banner).slide(slide(""));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let c = compare(&with(""), &with(&placed_box(9, "Banner", "Draft", (0, 0, INCH, INCH), "")));
    assert_eq!(objects_of(&c), [(Kind::Layout, "shapes")]);
}

#[test]
fn an_explicit_index_zero_takes_the_layouts_index_zero() {
    let layout = placeholder_def(5, "Body 0", ("body", 0), (2 * INCH, 2 * INCH, INCH, INCH), "");
    let on_slide = r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Body"/><p:cNvSpPr/><p:nvPr><p:ph idx="0"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let d = pptdif::read_bytes(RawDeck::new().layout_shapes(1, &layout).slide(RawSlide::new(1, on_slide)).to_bytes())
        .unwrap();
    assert_eq!(d.slides[0].shapes[0].effective_geometry.map(|g| g.x), Some(2 * INCH));
}

#[test]
fn a_template_nudge_within_the_tolerance_is_no_change() {
    let at = |y: i64| {
        let raw = RawDeck::new()
            .layout_shapes(1, &placeholder_def(2, "Title 1", ("title", 0), (0, y, 8 * INCH, INCH), ""))
            .slide(slide(""));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    assert!(compare(&at(INCH), &at(INCH + 3_000)).objects.is_empty());
}

#[test]
fn bullet_fonts_and_complex_theme_fonts_are_template_changes() {
    let styles = |font: &str| {
        format!(
            r#"<p:titleStyle/><p:bodyStyle><a:lvl1pPr><a:buFont typeface="{font}"/><a:buChar char="•"/></a:lvl1pPr></p:bodyStyle><p:otherStyle/>"#
        )
    };
    let with =
        |font: &str| pptdif::read_bytes(RawDeck::new().master("", &styles(font)).slide(slide("")).to_bytes()).unwrap();
    assert_eq!(objects_of(&compare(&with("Arial"), &with("Wingdings"))), [(Kind::Master, "bodyStyle")]);

    let theme = |cs: &str| {
        let fonts = format!(
            r#"<a:fontScheme name="F"><a:majorFont><a:latin typeface="Georgia"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface="{cs}"/></a:minorFont></a:fontScheme>"#
        );
        pptdif::read_bytes(RawDeck::new().theme("T", &fonts).slide(slide("")).to_bytes()).unwrap()
    };
    assert_eq!(objects_of(&compare(&theme("Arial"), &theme("Tahoma"))), [(Kind::Theme, "minorFontComplex")]);
}

/// A deck whose master body placeholder writes `master` in its shape
/// properties, its layout's `layout`, and its slide's `slide`.
fn filled(master: &str, layout: &str, slide: &str) -> Presentation {
    let body = |sp_pr: &str| {
        placeholder_def(3, "Body 2", ("body", 1), (INCH, INCH, INCH, INCH), "")
            .replace("</a:xfrm></p:spPr>", &format!("</a:xfrm>{sp_pr}</p:spPr>"))
    };
    let on_slide = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Body 2"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr>{slide}</p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:t>Phase one</a:t></a:r></a:p></p:txBody></p:sp>"#
    );
    let raw = RawDeck::new()
        .master(&body(master), "")
        .layout_shapes(1, &body(layout))
        .slide(RawSlide::new(1, &[title("Harbour"), on_slide].concat()));
    pptdif::read_bytes(raw.to_bytes()).unwrap()
}

fn solid(rgb: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#)
}

#[test]
fn a_layouts_fill_is_one_layout_change_and_an_override_shows_it() {
    let (red, blue) = (solid("FF0000"), solid("0000FF"));
    let a = filled("", &red, "");
    let c = compare(&a, &filled("", &blue, ""));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
    assert_eq!(c.objects.iter().map(|o| o.kind).collect::<Vec<_>>(), [Kind::Layout]);
    assert_eq!(c.objects[0].properties[0].other["fill"], "solidFill{srgbClr(val=0000FF){}}");
    // Writing the inherited fill changes nothing.
    assert!(changes(&compare(&a, &filled("", &red, &red))).is_empty());
    let c = compare(&a, &filled("", &red, &blue));
    let p = &changes(&c)[0].properties[0];
    assert_eq!((p.name, p.base.as_str()), ("fill", Some("solidFill{srgbClr(val=FF0000){}}")));
}

#[test]
fn a_line_inherits_the_parts_it_does_not_write() {
    let master = format!(r#"<a:ln w="38100">{}<a:prstDash val="dash"/></a:ln>"#, solid("FF0000"));
    let a = filled(&master, "", "");
    let c = compare(&a, &filled(&master, "", &format!("<a:ln>{}</a:ln>", solid("0000FF"))));
    let p = &changes(&c)[0].properties[0];
    assert_eq!(p.name, "line");
    assert_eq!(p.base, "ln(w=38100){solidFill{srgbClr(val=FF0000){}}prstDash(val=dash){}}");
    assert_eq!(p.other, "ln(w=38100){solidFill{srgbClr(val=0000FF){}}prstDash(val=dash){}}");
    // Restating one part of it changes nothing.
    assert!(changes(&compare(&a, &filled(&master, "", r#"<a:ln w="38100"/>"#))).is_empty());
}

#[test]
fn a_paragraphs_default_format_sits_between_its_runs_and_the_list_style() {
    let read = |default: &str, run: &str| {
        let text = format!("<a:pPr>{default}</a:pPr><a:r>{run}<a:t>Phase one</a:t></a:r>");
        let body = paragraphs_shape(3, "Body", Some(("body", 1)), &[&text, "<a:r><a:t>Phase two</a:t></a:r>"]);
        deck_with(2, 4400, "Calibri", RawSlide::new(1, &[title("Harbour"), body].concat()))
    };
    let size = |d: &Presentation, p: usize| {
        d.slides[0].shapes[1].text.as_ref().unwrap()[p].runs[0].effective.get("size").cloned().unwrap()
    };
    let default = r#"<a:defRPr sz="4000"/>"#;
    let d = read(default, "");
    assert_eq!((size(&d, 0), size(&d, 1)), ("40pt".to_owned(), "28pt".to_owned()));
    assert_eq!(size(&read(default, r#"<a:rPr sz="2000"/>"#), 0), "20pt");
    let c = compare(&read("", ""), &d);
    let found = changes(&c);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].kind, found[0].properties[0].name), (Kind::Format, "size"));
}

#[test]
fn a_line_drawn_on_neither_side_is_no_change() {
    let wide = |w: u32| format!(r#"<a:ln w="{w}"><a:noFill/></a:ln>"#);
    assert!(changes(&compare(&filled("", "", &wide(38100)), &filled("", "", &wide(12700)))).is_empty());
}

#[test]
fn a_sketched_outline_is_a_line_change() {
    let sketched = format!(r#"<a:ln>{}<a:extLst><a:ext uri="{{S}}"/></a:extLst></a:ln>"#, solid("FF0000"));
    let c = compare(&filled("", "", &format!("<a:ln>{}</a:ln>", solid("FF0000"))), &filled("", "", &sketched));
    assert_eq!(changes(&c).iter().map(|x| x.properties[0].name).collect::<Vec<_>>(), ["line"]);
}

#[test]
fn an_overlong_fill_is_kept_and_compared_as_its_hash() {
    let gradient = |last: &str| {
        let stops = r#"<a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs>"#.repeat(200);
        format!(r#"<a:gradFill><a:gsLst>{stops}<a:gs pos="{last}"/></a:gsLst></a:gradFill>"#)
    };
    let (a, b) = (filled("", "", &gradient("1")), filled("", "", &gradient("2")));
    assert!(a.slides[0].shapes[1].effective_fill.as_ref().unwrap().len() < 64);
    assert!(changes(&compare(&a, &a)).is_empty());
    assert_eq!(changes(&compare(&a, &b)).len(), 1);
}

#[test]
fn a_style_replaces_the_fill_a_placeholder_inherited() {
    let plain = filled("", &solid("00FF00"), "");
    let style = r#"</p:spPr><p:style><a:fillRef idx="1"><a:schemeClr val="lt1"/></a:fillRef></p:style><p:spPr>"#;
    // `filled` closes the properties it is given; the second, empty pair
    // left after the style changes nothing.
    let c = compare(&plain, &filled("", &solid("00FF00"), style));
    let found = changes(&c);
    assert_eq!(found.len(), 1, "{found:?}");
    let props: Vec<(&str, bool, bool)> =
        found[0].properties.iter().map(|p| (p.name, p.base.is_null(), p.other.is_null())).collect();
    assert_eq!(props, [("fill", false, true), ("fillStyle", true, false)]);
}
