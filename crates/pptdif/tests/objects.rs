//! What a slide holds beyond text: geometry, formatting, pictures, tables,
//! charts, arrangement, comments, and the deck's sections.

mod common;

use common::{assert_mirrors, assert_same, changes, compare, deck, of, said};
use pptdif::diff::{self, Change, Kind, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{
    RawDeck, RawSlide, chart_frame, chart_part, content_slide, group, paragraphs_shape, picture_of, placed_box, table,
    text_shape,
};

fn one(shapes: &str) -> RawSlide {
    RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Site plan"), shapes.to_owned()].concat())
}

const INCH: i64 = 914_400;

#[test]
fn a_moved_box_is_a_geometry_change_beyond_the_tolerance() {
    let at = |x: i64| deck(vec![one(&placed_box(5, "Note", "North gate", (x, INCH, 2 * INCH, INCH), ""))]);
    let c = compare(&at(INCH), &at(INCH + 254_000));
    let g = of(&c, Kind::Geometry);
    assert_eq!(g.len(), 1, "{:?}", changes(&c));
    assert_eq!(g[0].properties[0].name, "x");
    assert_eq!((g[0].properties[0].base.as_f64(), g[0].properties[0].other.as_f64()), (Some(72.0), Some(92.0)));
    // Within half a point: no change.
    assert!(changes(&compare(&at(INCH), &at(INCH + 3_000))).is_empty());
}

#[test]
fn bold_on_one_word_is_one_format_change_on_that_word() {
    let plain = paragraphs_shape(3, "Body", Some(("body", 1)), &["Order the railings"]);
    let bold = paragraphs_shape(
        3,
        "Body",
        Some(("body", 1)),
        &["<a:r><a:t>Order the </a:t></a:r><a:r><a:rPr b=\"1\"/><a:t>railings</a:t></a:r>"],
    );
    let c = compare(&deck(vec![one(&plain)]), &deck(vec![one(&bold)]));
    let f = of(&c, Kind::Format);
    assert_eq!(f.len(), 1, "{:?}", changes(&c));
    assert_eq!(f[0].base.as_ref().unwrap().text.as_deref(), Some("railings"));
    assert_eq!(f[0].properties[0].name, "bold");
    assert_eq!(f[0].properties[0].other, "1");
    assert!(of(&c, Kind::Text).is_empty());
}

#[test]
fn paragraph_alignment_and_shape_fill_are_format_changes() {
    let left = paragraphs_shape(3, "Body", Some(("body", 1)), &["<a:pPr algn=\"l\"/><a:r><a:t>Phase one</a:t></a:r>"]);
    let centre =
        paragraphs_shape(3, "Body", Some(("body", 1)), &["<a:pPr algn=\"ctr\"/><a:r><a:t>Phase one</a:t></a:r>"]);
    let fill = |rgb: &str| {
        placed_box(
            5,
            "Badge",
            "New",
            (0, 0, INCH, INCH),
            &format!("<a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill>"),
        )
    };
    let a = deck(vec![one(&[left, fill("FF0000")].concat())]);
    let b = deck(vec![one(&[centre, fill("00FF00")].concat())]);
    let names: Vec<_> = of(&compare(&a, &b), Kind::Format).iter().map(|c| c.properties[0].name.clone()).collect();
    assert_eq!(names, ["align", "fill"]);
}

/// A fraction has the element name of a chart's formula, which doesn't count.
#[test]
fn an_equation_compares_with_its_fractions() {
    let fraction = |bar: &str, below: &str| {
        let xml = format!(
            r#"<a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:f><m:fPr><m:type m:val="{bar}"/></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>{below}</m:t></m:r></m:den></m:f></m:oMath></a14:m>"#
        );
        deck(vec![one(&paragraphs_shape(3, "Body", Some(("body", 1)), &[&xml]))])
    };
    let base = fraction("bar", "b");
    assert_eq!(base.slides[0].shapes[1].text.as_ref().unwrap()[0].text(), "ab");
    assert_eq!(of(&compare(&base, &fraction("bar", "c")), Kind::Text).len(), 1);
    let c = compare(&base, &fraction("lin", "b"));
    assert_eq!((of(&c, Kind::Text).len(), of(&c, Kind::Format).len()), (0, 1), "{:?}", changes(&c));
}

#[test]
fn a_namespace_declared_on_a_fill_is_no_formatting() {
    let fill = |declared: &str| {
        let colour = r#"<a:srgbClr val="FF0000"/>"#;
        let xml = format!("<a:gradFill{declared}><a:gsLst><a:gs pos=\"0\">{colour}</a:gs></a:gsLst></a:gradFill>");
        deck(vec![one(&placed_box(5, "Badge", "New", (0, 0, INCH, INCH), &xml))])
    };
    let c = compare(&fill(""), &fill(r#" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main""#));
    assert!(changes(&c).is_empty(), "{:?}", changes(&c));
}

#[test]
fn a_replaced_image_is_a_picture_change_and_a_renamed_part_is_not() {
    let slide = |name: &str, bytes: &[u8]| one(&picture_of(4, "Photo", "rIdP")).part("rIdP", "image", name, bytes);
    let a = deck(vec![slide("media/image1.png", b"first image")]);
    let same_bytes = deck(vec![slide("media/image7.png", b"first image")]);
    let other_bytes = deck(vec![slide("media/image1.png", b"second image")]);
    assert!(changes(&compare(&a, &same_bytes)).is_empty());
    let c = compare(&a, &other_bytes);
    let p = of(&c, Kind::Picture);
    assert_eq!((p.len(), &*p[0].properties[0].name), (1, "image"));
}

#[test]
fn tables_report_cells_rows_and_columns() {
    let base: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "120"], &["Steel", "80"]];
    let t = |rows: &[&[&str]]| deck(vec![one(&table(6, "Table 5", rows))]);

    let edited: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "140"], &["Steel", "80"]];
    let c = compare(&t(base), &t(edited));
    let cells = of(&c, Kind::Table);
    assert_eq!(cells.len(), 1, "{:?}", changes(&c));
    let side = cells[0].other.as_ref().unwrap();
    assert_eq!((side.row, side.column, side.text.as_deref()), (Some(2), Some(2), Some("140")));

    let row_added: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "120"], &["Glass", "60"], &["Steel", "80"]];
    let c = compare(&t(base), &t(row_added));
    let rows = of(&c, Kind::Table);
    assert_eq!(rows.len(), 1, "{:?}", changes(&c));
    assert_eq!((rows[0].status, rows[0].other.as_ref().unwrap().row), (Status::OnlyOther, Some(3)));

    let column_added: &[&[&str]] =
        &[&["Item", "Supplier", "Cost"], &["Timber", "Mill", "120"], &["Steel", "Forge", "80"]];
    let c = compare(&t(base), &t(column_added));
    let cols = of(&c, Kind::Table);
    assert_eq!(cols.len(), 1, "{:?}", changes(&c));
    assert_eq!((cols[0].status, cols[0].other.as_ref().unwrap().column), (Status::OnlyOther, Some(2)));
}

#[test]
fn a_table_pasted_again_with_new_figures_pairs_by_its_labels() {
    let base: &[&[&str]] =
        &[&["", "2026", "2027"], &["Timber", "10", "20"], &["Steel", "30", "40"], &["Total", "40", "60"]];
    let other: &[&[&str]] = &[
        &["", "2026", "2027"],
        &["Timber", "11", "21"],
        &["Steel", "31", "41"],
        &["Glass", "5", "6"],
        &["Total", "47", "68"],
    ];
    // Another id and name, and no figure in common.
    let a = deck(vec![one(&table(10, "Table 9", base))]);
    let b = deck(vec![one(&table(6, "Table 5", other))]);
    for (c, added) in [(compare(&a, &b), Status::OnlyOther), (compare(&b, &a), Status::OnlyBase)] {
        assert!(of(&c, Kind::Shape).iter().all(|x| x.status == Status::Changed), "{:?}", changes(&c));
        let cells = of(&c, Kind::Table);
        assert_eq!(cells.iter().filter(|x| x.status == Status::Changed).count(), 6, "{:?}", changes(&c));
        assert_eq!(cells.iter().filter(|x| x.status == added).count(), 1, "{:?}", changes(&c));
    }
}

#[test]
fn of_tables_with_the_same_labels_the_closest_pair() {
    let t = |id: u32, name: &str, v: [&str; 6]| {
        let rows: &[&[&str]] =
            &[&["", "2026", "2027"], &["Timber", v[0], v[1]], &["Steel", v[2], v[3]], &["Glass", v[4], v[5]]];
        table(id, name, rows)
    };
    let north = t(10, "North", ["10", "20", "30", "40", "15", "25"]);
    let south = t(11, "South", ["50", "60", "70", "80", "55", "65"]);
    // Pasted again in the other order, each keeping one figure: too few
    // for content alone to pair them.
    let south_again = t(20, "Table 1", ["51", "61", "71", "80", "56", "66"]);
    let north_again = t(21, "Table 2", ["10", "22", "32", "42", "17", "27"]);
    let c = compare(&deck(vec![one(&[north, south].concat())]), &deck(vec![one(&[south_again, north_again].concat())]));
    let mut pairs: Vec<(String, String)> = of(&c, Kind::Table)
        .iter()
        .map(|x| {
            let name = |s: &Option<diff::Side>| s.as_ref().unwrap().shape.as_ref().unwrap().name.clone();
            (name(&x.base), name(&x.other))
        })
        .collect();
    pairs.sort();
    pairs.dedup();
    assert_eq!(pairs, [("North".into(), "Table 2".into()), ("South".into(), "Table 1".into())]);
}

#[test]
fn tables_sharing_only_headings_row_markers_or_a_total_stay_apart() {
    let unpaired = |x: &[&[&str]], y: &[&[&str]]| {
        let c = compare(&deck(vec![one(&table(10, "Table 9", x))]), &deck(vec![one(&table(6, "Table 5", y))]));
        let statuses: Vec<Status> = of(&c, Kind::Shape).iter().map(|x| x.status).collect();
        assert!(of(&c, Kind::Table).is_empty(), "{:?}", changes(&c));
        assert!(statuses.contains(&Status::OnlyBase) && statuses.contains(&Status::OnlyOther), "{:?}", changes(&c));
    };
    unpaired(
        &[&["", "2026", "2027", "2028"], &["Timber", "10", "20", "30"]],
        &[&["", "2026", "2027", "2028"], &["Wages", "7", "8", "9"]],
    );
    unpaired(
        &[&["No.", "Name", "Cost"], &["1", "Timber", "10"], &["2", "Steel", "20"]],
        &[&["No.", "Name", "Cost"], &["1", "Wages", "7"], &["2", "Rent", "8"]],
    );
    // No row but the total has a name.
    unpaired(
        &[&["No.", "2026", "2027"], &["1", "10", "20"], &["2", "30", "50"], &["Total", "40", "70"]],
        &[&["No.", "2026", "2027"], &["1", "11", "21"], &["2", "31", "51"], &["Total", "42", "72"]],
    );
    for (first, second) in [("1", "2"), ("A", "B"), ("가.", "나.")] {
        unpaired(
            &[&["No.", "Name", "Cost"], &[first, "Timber", "10"], &[second, "Steel", "20"], &["Total", "", "30"]],
            &[&["No.", "Name", "Cost"], &[first, "Wages", "7"], &[second, "Rent", "8"], &["Total", "", "15"]],
        );
    }
}

#[test]
fn a_charts_number_format_is_no_change_of_its_data() {
    let slide = |format: &str| {
        let part = chart_part(&["Q1", "Q2"], &[("Revenue", &[10.0, 12.0])])
            .replace("<c:numCache>", &format!("<c:numCache><c:formatCode>{format}</c:formatCode>"));
        one(&chart_frame(7, "Chart 6", "rIdC")).part("rIdC", "chart", "charts/chart1.xml", part.as_bytes())
    };
    let (a, b) = (deck(vec![slide("0.0")]), deck(vec![slide("0.00")]));
    assert_eq!(chart_of(&a).series[0].format_code.as_deref(), Some("0.0"));
    let c = compare(&a, &b);
    let names: Vec<_> = changes(&c).iter().flat_map(|c| c.properties.iter().map(|p| p.name.clone())).collect();
    assert_eq!((changes(&c)[0].kind, names), (Kind::Chart, vec!["numberFormat".into()]));
}

#[test]
fn empty_chart_points_the_file_only_declares_are_bounded() {
    let part = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:ser><c:val><c:numRef><c:numCache><c:ptCount val="COUNT"/></c:numCache></c:numRef></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;
    let read = |count: &str| {
        let slide = one(&chart_frame(7, "Chart 6", "rIdC")).part(
            "rIdC",
            "chart",
            "charts/chart1.xml",
            part.replace("COUNT", count).as_bytes(),
        );
        pptdif::read_bytes(RawDeck::new().slide(slide).to_bytes())
    };
    assert_eq!(chart_of(&read("5000").unwrap()).series[0].values.len(), 5000);
    assert_eq!(read("2000000").unwrap_err().code, pptdif::ErrorCode::InvalidArchive);
}

#[test]
fn chart_series_values_and_additions_are_reported() {
    let slide = |series: &[(&str, &[f64])]| {
        one(&chart_frame(7, "Chart 6", "rIdC")).part(
            "rIdC",
            "chart",
            "charts/chart1.xml",
            chart_part(&["Q1", "Q2"], series).as_bytes(),
        )
    };
    let a = deck(vec![slide(&[("Revenue", &[10.0, 12.0])])]);
    let b = deck(vec![slide(&[("Revenue", &[10.0, 15.0]), ("Cost", &[8.0, 9.0])])]);
    let c = compare(&a, &b);
    let ch = of(&c, Kind::Chart);
    assert_eq!(ch.len(), 2, "{:?}", changes(&c));
    let added = ch.iter().find(|x| x.status == Status::OnlyOther).unwrap();
    assert_eq!(added.other.as_ref().unwrap().text.as_deref(), Some("Cost"));
    let edited = ch.iter().find(|x| x.status == Status::Changed).unwrap();
    assert_eq!(edited.properties[0].name, "values");
}

#[test]
fn stacking_and_grouping_are_shape_changes() {
    let (b1, b2) = (
        placed_box(5, "Back", "one", (0, 0, INCH, INCH), ""),
        placed_box(6, "Front", "two", (2 * INCH, 0, INCH, INCH), ""),
    );
    let a = deck(vec![one(&[b1.clone(), b2.clone()].concat())]);
    let swapped = deck(vec![one(&[b2.clone(), b1.clone()].concat())]);
    let z: Vec<_> = of(&compare(&a, &swapped), Kind::Shape).iter().map(|c| c.properties[0].name.clone()).collect();
    assert_eq!(z, ["zOrder"]);
    let grouped = deck(vec![one(&group(9, "Pair", &[b1, b2].concat()))]);
    let c = compare(&a, &grouped);
    let g = of(&c, Kind::Shape);
    assert_eq!(g.len(), 2, "{:?}", changes(&c));
    assert!(g.iter().all(|x| x.properties[0].name == "group"));
}

#[test]
fn comments_are_compared_by_text_and_author() {
    let authors = r#"<p:cmAuthorLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cmAuthor id="0" name="Reviewer" initials="R" lastIdx="2" clrIdx="0"/></p:cmAuthorLst>"#;
    let with = |slide: RawSlide| {
        let raw = RawDeck::new()
            .slide(slide)
            .text_part("ppt/commentAuthors.xml", authors)
            .presentation_rel("commentAuthors", "commentAuthors.xml");
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let a = with(content_slide("Plan", &["One"]).comments(1));
    assert_eq!(a.slides[0].comments[0].author.as_deref(), Some("Reviewer"));
    let b = with(content_slide("Plan", &["One"]).comments(2));
    let c = compare(&a, &b);
    let cm = of(&c, Kind::Comment);
    assert_eq!(cm.len(), 1, "{:?}", changes(&c));
    assert_eq!(cm[0].other.as_ref().unwrap().text.as_deref(), Some("Reviewer: Comment 1"));
}

#[test]
fn sections_report_renames_and_moved_slides() {
    let slides = || (0..3).map(|i| content_slide(["One", "Two", "Three"][i], &["x"])).collect::<Vec<_>>();
    let build = |sections: &[(&str, &[usize])]| {
        let raw = sections
            .iter()
            .fold(slides().into_iter().fold(RawDeck::new(), RawDeck::slide), |d, (n, s)| d.section(n, s));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let a = build(&[("Intro", &[0]), ("Body", &[1, 2])]);
    let moved = build(&[("Intro", &[0, 1]), ("Body", &[2])]);
    let c = compare(&a, &moved);
    assert_eq!(c.objects.len(), 2, "{:?}", c.objects);
    assert!(c.objects.iter().all(|o| o.status == Status::Changed && o.properties[0].name == "slides"));
    let renamed = build(&[("Opening", &[0]), ("Body", &[1, 2])]);
    let c = compare(&a, &renamed);
    assert_eq!((c.objects.len(), c.objects[0].status), (1, Status::Changed), "{:?}", c.objects);
    let name = &c.objects[0].properties[0];
    assert_eq!((&*name.name, &name.base, &name.other), ("name", &"Intro".into(), &"Opening".into()));
    // One that has none of its slides is another.
    let another = build(&[("Opening", &[1]), ("Body", &[0, 2])]);
    let statuses: Vec<Status> = compare(&a, &another).objects.iter().map(|o| o.status).collect();
    assert_eq!(statuses, [Status::OnlyBase, Status::Changed, Status::OnlyOther]);
}

#[test]
fn object_changes_mirror_when_the_decks_swap() {
    let base: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "120"]];
    let other: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "125"], &["Steel", "80"]];
    let a = deck(vec![one(&[table(6, "T", base), placed_box(5, "N", "gate", (0, 0, INCH, INCH), "")].concat())]);
    let b = deck(vec![one(&[table(6, "T", other), placed_box(5, "N", "gate", (INCH, 0, INCH, INCH), "")].concat())]);
    let (ab, ba) = (compare(&a, &b), compare(&b, &a));
    let describe = |c: &Change, swap: bool| {
        let (x, y) = if swap { (&c.other, &c.base) } else { (&c.base, &c.other) };
        format!(
            "{:?} {:?} {:?}",
            c.kind,
            x.as_ref().map(|s| (s.row, s.column, s.text.clone())),
            y.as_ref().map(|s| (s.row, s.column, s.text.clone()))
        )
    };
    let mut f: Vec<String> = changes(&ab).iter().map(|c| describe(c, false)).collect();
    let mut r: Vec<String> = changes(&ba).iter().map(|c| describe(c, true)).collect();
    f.sort();
    r.sort();
    assert_eq!(f, r);
}

#[test]
fn sections_sharing_a_name_pair_in_order_with_distinct_ids() {
    let slides = || (0..3).map(|i| content_slide(["One", "Two", "Three"][i], &["x"])).collect::<Vec<_>>();
    let raw = [("S", &[0usize][..]), ("S", &[1][..]), ("S", &[2][..])]
        .iter()
        .fold(slides().into_iter().fold(RawDeck::new(), RawDeck::slide), |d, (n, s)| d.section(n, s));
    let d = pptdif::read_bytes(raw.to_bytes()).unwrap();
    assert!(compare(&d, &d).objects.is_empty());
}

fn chart_deck(xml: &str) -> Presentation {
    deck(vec![one(&chart_frame(7, "Chart 6", "rIdC")).part("rIdC", "chart", "charts/chart1.xml", xml.as_bytes())])
}

fn chart_of(d: &Presentation) -> &pptdif::model::Chart {
    d.slides[0].shapes[1].chart.as_ref().unwrap()
}

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart""#;

#[test]
fn a_linked_chart_title_reads_its_text_not_its_formula() {
    let xml = format!(
        r#"<c:chartSpace {C}><c:chart><c:title><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>Revenue</c:v></c:pt></c:strCache></c:strRef></c:tx></c:title><c:plotArea><c:barChart/></c:plotArea></c:chart></c:chartSpace>"#
    );
    assert_eq!(chart_of(&chart_deck(&xml)).title.as_deref(), Some("Revenue"));
}

#[test]
fn axis_titles_and_data_labels_do_not_rename_a_series() {
    let label = r#"<c:dLbls><c:dLbl><c:idx val="0"/><c:tx><c:rich><a:p xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:r><a:t>Label</a:t></a:r></a:p></c:rich></c:tx></c:dLbl></c:dLbls>"#;
    let axis = r#"<c:valAx><c:title><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>Axis</c:v></c:pt></c:strCache></c:strRef></c:tx></c:title></c:valAx>"#;
    let xml = format!(
        r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:ser><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>S1</c:v></c:pt></c:strCache></c:strRef></c:tx>{label}<c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart>{axis}</c:plotArea></c:chart></c:chartSpace>"#
    );
    let d = chart_deck(&xml);
    let series = &chart_of(&d).series;
    assert_eq!((series.len(), series[0].name.as_deref()), (1, Some("S1")));
    assert_eq!(series[0].values, [Some(1.0)]);
}

#[test]
fn chart_padding_counts_against_the_record_budget() {
    let xml = format!(
        r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:ser><c:val><c:numRef><c:numCache><c:pt idx="5000"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#
    );
    let raw = RawDeck::new().slide(one(&chart_frame(7, "Chart 6", "rIdC")).part(
        "rIdC",
        "chart",
        "charts/chart1.xml",
        xml.as_bytes(),
    ));
    let limits = pptdif::Limits { max_records: 1000, ..pptdif::Limits::default() };
    assert_eq!(pptdif::read_bytes_with(raw.to_bytes(), &limits).unwrap_err().code, pptdif::ErrorCode::InvalidArchive);
}

#[test]
fn multi_level_categories_join_their_levels() {
    let xml = format!(
        r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:ser><c:cat><c:multiLvlStrRef><c:multiLvlStrCache><c:lvl><c:pt idx="0"><c:v>Q1</c:v></c:pt></c:lvl><c:lvl><c:pt idx="0"><c:v>2026</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#
    );
    assert_eq!(*chart_of(&chart_deck(&xml)).series[0].categories, ["Q1 / 2026"]);
}

#[test]
fn a_moved_paragraph_still_compares_its_formatting() {
    let p = |bold: &str| {
        paragraphs_shape(
            3,
            "Body",
            Some(("body", 1)),
            &[
                "<a:r><a:t>First line</a:t></a:r>",
                &format!("<a:r>{bold}<a:t>Second line</a:t></a:r>"),
                "<a:r><a:t>Third line</a:t></a:r>",
            ],
        )
    };
    let moved = paragraphs_shape(
        3,
        "Body",
        Some(("body", 1)),
        &[
            "<a:r><a:rPr b=\"1\"/><a:t>Second line</a:t></a:r>",
            "<a:r><a:t>First line</a:t></a:r>",
            "<a:r><a:t>Third line</a:t></a:r>",
        ],
    );
    let c = compare(&deck(vec![one(&p(""))]), &deck(vec![one(&moved)]));
    assert_eq!(of(&c, Kind::Format).len(), 1, "{:?}", changes(&c));
}

#[test]
fn a_renamed_shape_that_moved_back_is_one_shape_change() {
    let b = |id: u32, name: &str, x: i64| placed_box(id, name, name, (x * INCH, 0, INCH, INCH), "");
    let (one_, two, three) = (b(5, "One", 0), b(6, "Two", 2), b(7, "Three", 4));
    let renamed = three.replace("name=\"Three\"", "name=\"Last\"");
    let a = deck(vec![one(&[one_.clone(), two.clone(), three].concat())]);
    let other = deck(vec![one(&[renamed, one_, two].concat())]);
    let c = compare(&a, &other);
    let shape = of(&c, Kind::Shape);
    assert_eq!(shape.len(), 1, "{shape:?}");
    let names: Vec<&str> = shape[0].properties.iter().map(|p| p.name.as_ref()).collect();
    assert_eq!(names, ["name", "zOrder"]);
}

#[test]
fn moving_between_groups_of_one_name_is_a_group_change() {
    let b1 = placed_box(5, "Box", "one", (0, 0, INCH, INCH), "");
    let a = deck(vec![one(&[group(10, "Pair", &b1), group(11, "Pair", "")].concat())]);
    let b = deck(vec![one(&[group(10, "Pair", ""), group(11, "Pair", &b1)].concat())]);
    let c = compare(&a, &b);
    let g = of(&c, Kind::Shape);
    assert_eq!(g.len(), 1, "{g:?}");
    assert_eq!(g[0].properties[0].name, "group");
}

#[test]
fn a_ragged_table_too_large_to_compare_falls_back() {
    let wide: Vec<&str> = vec!["h"; 1500];
    let one_cell: &[&str] = &["x"];
    let mut rows: Vec<&[&str]> = vec![&wide];
    rows.extend(std::iter::repeat_n(one_cell, 1000));
    let d = deck(vec![one(&table(6, "T", &rows))]);
    let c = compare(&d, &d);
    assert!(c.tables_by_text && !c.fell_back);
}

#[test]
fn a_group_moved_as_a_unit_is_a_geometry_change() {
    let member = placed_box(5, "Box", "one", (0, 0, INCH, INCH), "");
    let at = |x: i64| {
        format!(
            r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9" name="Pair"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="{INCH}" cy="{INCH}"/><a:chOff x="0" y="0"/><a:chExt cx="{INCH}" cy="{INCH}"/></a:xfrm></p:grpSpPr>{member}</p:grpSp>"#
        )
    };
    let c = compare(&deck(vec![one(&at(0))]), &deck(vec![one(&at(2 * INCH))]));
    let g = of(&c, Kind::Geometry);
    assert_eq!(g.len(), 1, "{:?}", changes(&c));
    assert_eq!(g[0].base.as_ref().unwrap().shape.as_ref().unwrap().name, "Pair");
}

#[test]
fn linked_pictures_compare_by_their_target() {
    let rels = |url: &str| {
        RawSlide::new(1, &picture_of(4, "Photo", "rIdL").replace(r#"r:embed="rIdL""#, r#"r:link="rIdL""#))
            .external("rIdL", "image", url)
    };
    let a = deck(vec![rels("http://example.com/a.png")]);
    let b = deck(vec![rels("http://example.com/b.png")]);
    let c = compare(&a, &b);
    assert_eq!(of(&c, Kind::Picture).len(), 1, "{:?}", changes(&c));
    assert!(changes(&compare(&a, &a)).is_empty());
}

#[test]
fn merged_cells_and_moved_rows_are_table_changes_and_cell_formatting_is_format() {
    let base: &[&[&str]] = &[&["Item", "Cost"], &["Timber", "120"], &["Steel", "80"], &["Glass", "60"]];
    let moved: &[&[&str]] = &[&["Item", "Cost"], &["Glass", "60"], &["Timber", "120"], &["Steel", "80"]];
    let t = |rows: &[&[&str]]| deck(vec![one(&table(6, "T", rows))]);
    let c = compare(&t(base), &t(moved));
    let m: Vec<&Change> = of(&c, Kind::Table).into_iter().filter(|c| c.status == Status::Moved).collect();
    assert_eq!(m.len(), 1, "{:?}", changes(&c));

    let merged =
        table(6, "T", base).replacen("<a:tc>", r#"<a:tc hMerge="1">"#, 2).replacen(r#"<a:tc hMerge="1">"#, "<a:tc>", 1);
    let c = compare(&t(base), &deck(vec![one(&merged)]));
    let props: Vec<&str> =
        of(&c, Kind::Table).iter().flat_map(|c| c.properties.iter().map(|p| p.name.as_ref())).collect();
    assert_eq!(props, ["merged"], "{:?}", changes(&c));

    // Merged to the right or downwards: the cell that spans says which, and
    // one that spans more than there is says so too.
    let spanning = |attribute: &str| {
        let cells = table(6, "T", base).replacen("<a:tc>", &format!("<a:tc {attribute}>"), 1);
        deck(vec![one(&cells)])
    };
    let (plain, right, down) = (t(base), spanning(r#"gridSpan="2""#), spanning(r#"rowSpan="2""#));
    assert_eq!(said(&compare(&plain, &right)), [r#"table span: {"columns":1,"rows":1} => {"columns":2,"rows":1}"#]);
    assert_eq!(said(&compare(&right, &down)), [r#"table span: {"columns":2,"rows":1} => {"columns":1,"rows":2}"#]);
    assert_mirrors(&right, &down);

    let bold = table(6, "T", base).replacen("<a:r><a:t>Timber", r#"<a:r><a:rPr b="1"/><a:t>Timber"#, 1);
    let c = compare(&t(base), &deck(vec![one(&bold)]));
    // A cell's formatting is a format change located at the cell, so it can
    // be hidden with the rest of the formatting.
    assert!(of(&c, Kind::Table).is_empty(), "{:?}", changes(&c));
    let f = of(&c, Kind::Format);
    assert_eq!(f.len(), 1, "{:?}", changes(&c));
    let at = f[0].base.as_ref().unwrap();
    assert_eq!((&*f[0].properties[0].name, at.row, at.column.is_some()), ("bold", Some(2), true));
}

#[test]
fn a_cells_own_list_style_formats_its_text() {
    let base = table(6, "T", &[&["Item", "Cost"], &["Timber", "120"]]);
    let list = r#"<a:lstStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="3200" b="1"/></a:lvl1pPr></a:lstStyle>"#;
    let bare = base.replace("<a:lstStyle/>", "");
    let styled = bare.replacen("<a:bodyPr/>", &format!("<a:bodyPr/>{list}"), 1);
    let (a, b) = (deck(vec![one(&bare)]), deck(vec![one(&styled)]));
    let expected = [r#"format align: "l" => "ctr""#, r#"format bold: null => "1""#, r#"format size: null => "32pt""#];
    assert_eq!(said(&compare(&a, &b)), expected);
    assert_mirrors(&a, &b);
    let first = of(&compare(&a, &b), Kind::Format)[0].base.clone().unwrap();
    assert_eq!((first.row, first.column), (Some(1), Some(1)));
}

/// Copies that python-pptx made share their ids and names: nothing but
/// their order tells them apart.
#[test]
fn copies_that_share_id_and_name_pair_in_order() {
    let member = |id: u32, text: &str| placed_box(id, "In", text, (0, 0, INCH, INCH), "");
    let grouped = |x: i64, more: &str, shapes: &str| {
        let own = format!(
            r#"<p:grpSpPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="{INCH}" cy="{INCH}"/><a:chOff x="0" y="0"/><a:chExt cx="{INCH}" cy="{INCH}"/></a:xfrm></p:grpSpPr>"#
        );
        let named = group(9, "Pair", shapes).replacen(r#"name="Pair""#, &format!(r#"name="Pair"{more}"#), 1);
        named.replacen("<p:grpSpPr/>", &own, 1)
    };
    let two = |second: &str| deck(vec![one(&[&grouped(0, "", &member(5, "one")), second].concat())]);
    let a = two(&grouped(0, "", &member(5, "two")));
    assert_same(&a);
    let b = two(&grouped(INCH, r#" descr="Copy""#, &member(5, "two")));
    let c = compare(&a, &b);
    assert_eq!(said(&c), [r#"shape altText: null => "Copy""#, "geometry x: 0.0 => 72.0"]);
    assert!(changes(&c).iter().all(|c| c.base.as_ref().unwrap().shape.as_ref().unwrap().name == "Pair"));
    assert_mirrors(&a, &b);

    // Lines hold nothing to tell them by.
    let line = |y: i64| {
        format!(
            r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="7" name="Line"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="0" y="{y}"/><a:ext cx="{INCH}" cy="0"/></a:xfrm></p:spPr></p:cxnSp>"#
        )
    };
    let lines = |ys: &[i64]| deck(vec![one(&ys.iter().map(|&y| line(y)).collect::<String>())]);
    let a = lines(&[0, INCH]);
    assert_same(&a);
    assert_eq!(said(&compare(&a, &lines(&[0, 2 * INCH]))), ["geometry y: 72.0 => 144.0"]);
    let c = compare(&a, &lines(&[0, INCH, 2 * INCH]));
    let found: Vec<(Kind, Status)> = changes(&c).iter().map(|c| (c.kind, c.status)).collect();
    assert_eq!(found, [(Kind::Shape, Status::OnlyOther)]);
}

/// A shape that went from one of two groups of a name to the other: only
/// their place tells them apart.
#[test]
fn a_shape_that_changed_between_copies_of_a_group_says_so() {
    let [first, second] = [5, 6].map(|id| placed_box(id, &format!("In {id}"), "one", (0, 0, INCH, INCH), ""));
    let groups = |a: &str, b: &str| deck(vec![one(&[group(9, "Pair", a), group(9, "Pair", b)].concat())]);
    let c = compare(&groups(&[first.clone(), second.clone()].concat(), ""), &groups(&first, &second));
    assert_eq!(said(&c), [r#"shape group: "Pair (group 1 of the slide)" => "Pair (group 2 of the slide)""#]);
}

#[test]
fn a_group_with_nothing_in_it_is_added_or_removed_itself() {
    let (a, b) = (deck(vec![one("")]), deck(vec![one(&group(9, "Pair", &group(10, "Inner", "")))]));
    let c = compare(&a, &b);
    let found: Vec<(Kind, Status, &str)> = changes(&c)
        .iter()
        .map(|c| (c.kind, c.status, c.other.as_ref().unwrap().shape.as_ref().unwrap().name.as_str()))
        .collect();
    assert_eq!(found, [(Kind::Shape, Status::OnlyOther, "Pair"), (Kind::Shape, Status::OnlyOther, "Inner")]);
    assert_mirrors(&a, &b);
}

#[test]
fn a_changed_freeform_path_is_an_outline_change() {
    let free = |x: i64| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="Free"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:custGeom><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="{x}" y="100"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:sp>"#
        )
    };
    let c = compare(&deck(vec![one(&free(50))]), &deck(vec![one(&free(80))]));
    let f = of(&c, Kind::Format);
    assert_eq!((f.len(), &*f[0].properties[0].name), (1, "outline"));
}

#[test]
fn series_names_written_directly_and_series_order_are_read() {
    let ser = |name: &str| {
        format!(
            r#"<c:ser><c:tx><c:v>{name}</c:v></c:tx><c:val><c:numRef><c:numCache><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser>"#
        )
    };
    let xml = |names: &[&str]| {
        let body: String = names.iter().map(|n| ser(n)).collect();
        format!(
            "<c:chartSpace {C}><c:chart><c:plotArea><c:barChart>{body}</c:barChart></c:plotArea></c:chart></c:chartSpace>"
        )
    };
    let a = chart_deck(&xml(&["North", "South", "East"]));
    let s = &chart_of(&a).series;
    assert_eq!(s[0].name.as_deref(), Some("North"));
    // `ptCount` counts a trailing empty point.
    assert_eq!(s[0].values, [Some(1.0), None]);
    let b = chart_deck(&xml(&["East", "North", "South"]));
    let c = compare(&a, &b);
    let order: Vec<&str> =
        of(&c, Kind::Chart).iter().flat_map(|c| c.properties.iter().map(|p| p.name.as_ref())).collect();
    assert_eq!(order, ["order"], "{:?}", changes(&c));
}

#[test]
fn paragraph_spacing_and_indentation_are_formatting() {
    let p = |attrs: &str, inner: &str| {
        paragraphs_shape(
            3,
            "Body",
            Some(("body", 1)),
            &[&format!("<a:pPr{attrs}>{inner}</a:pPr><a:r><a:t>Phase one</a:t></a:r>")],
        )
    };
    let a = deck(vec![one(&p("", ""))]);
    let b = deck(vec![one(&p(r#" marL="457200""#, r#"<a:spcAft><a:spcPts val="600"/></a:spcAft>"#))]);
    let names: Vec<_> =
        of(&compare(&a, &b), Kind::Format).iter().flat_map(|c| c.properties.iter().map(|p| p.name.clone())).collect();
    assert_eq!(names, ["marginLeft", "spaceAfter"]);
}

#[test]
fn deck_level_changes_share_the_limit() {
    let slides = || (0..3).map(|i| content_slide(["One", "Two", "Three"][i], &["x"])).collect::<Vec<_>>();
    let build = |sections: &[(&str, &[usize])]| {
        let raw = sections
            .iter()
            .fold(slides().into_iter().fold(RawDeck::new(), RawDeck::slide), |d, (n, s)| d.section(n, s));
        pptdif::read_bytes(raw.to_bytes()).unwrap()
    };
    let c = compare(&build(&[("A", &[0]), ("B", &[1]), ("C", &[2])]), &build(&[("X", &[0]), ("Y", &[1]), ("Z", &[2])]));
    let listing = diff::listing(&c, &diff::Filter { limit: 2, ..diff::Filter::default() });
    assert_eq!((listing.listed, listing.objects.len()), (2, 2));
    assert_eq!(listing.omitted["objects"]["section"], 1);
}

#[test]
fn the_text_view_shows_table_rows_and_chart_series() {
    let slide =
        one(&[table(6, "Costs", &[&["Item", "Cost"], &["Steel", "95"]]), chart_frame(7, "Chart 6", "rIdC")].concat())
            .part(
                "rIdC",
                "chart",
                "charts/chart1.xml",
                chart_part(&["Q1", "Q2"], &[("Spend", &[10.0, 14.0])]).as_bytes(),
            );
    let d = deck(vec![slide]);
    let listing = pptdif::views::text("d.pptx", &d, None);
    let lines: Vec<&str> =
        listing.slides[0].shapes.iter().flat_map(|s| s.paragraphs.iter().map(|p| p.text.as_str())).collect();
    assert_eq!(lines, ["Site plan", "Item | Cost", "Steel | 95", "Spend: Q1 10, Q2 14"]);
}

/// A slide's two-by-two table with this `a:tblPr` and second-row,
/// second-column `a:tcPr`, in a deck that names one table style.
fn styled(table_pr: &str, cell_pr: &str, figure: &str) -> Presentation {
    let mut xml = table(4, "Table 3", &[&["Item", "Cost"], &["Timber", figure]]).replace("<a:tblPr/>", table_pr);
    let last = xml.rfind("<a:tcPr/>").unwrap();
    xml.replace_range(last..last + "<a:tcPr/>".len(), cell_pr);
    let raw = RawDeck::new()
        .text_part(
            "ppt/tableStyles.xml",
            r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{AA}"><a:tblStyle styleId="{AA}" styleName="Plain"><a:wholeTbl/></a:tblStyle></a:tblStyleLst>"#,
        )
        .presentation_rel("tableStyles", "tableStyles.xml")
        .slide(one(&xml));
    pptdif::read_bytes(raw.to_bytes()).unwrap()
}

#[test]
fn a_tables_style_and_options_are_one_change_on_the_table() {
    let a = styled(r#"<a:tblPr firstRow="1"><a:tableStyleId>{aa}</a:tableStyleId></a:tblPr>"#, "<a:tcPr/>", "120");
    let b = styled(r#"<a:tblPr bandRow="1"><a:tableStyleId>{BB}</a:tableStyleId></a:tblPr>"#, "<a:tcPr/>", "120");
    let c = compare(&a, &b);
    let t = of(&c, Kind::Table);
    assert_eq!((t.len(), changes(&c).len()), (1, 1), "{:?}", changes(&c));
    let side = t[0].other.as_ref().unwrap();
    assert_eq!((side.row, side.column), (None, None));
    let props: Vec<(&str, String, String)> =
        t[0].properties.iter().map(|p| (p.name.as_ref(), p.base.to_string(), p.other.to_string())).collect();
    // A style the deck does not define shows its id.
    assert_eq!(
        props,
        [
            ("style", "\"Plain\"".to_owned(), "\"{BB}\"".to_owned()),
            ("firstRow", "true".to_owned(), "false".to_owned()),
            ("bandRow", "false".to_owned(), "true".to_owned()),
        ]
    );
}

#[test]
fn a_cells_own_fill_is_a_change_on_that_cell() {
    let yellow = r#"<a:tcPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill></a:tcPr>"#;
    let a = styled("<a:tblPr/>", "<a:tcPr/>", "120");
    for (figure, changed_text) in [("120", false), ("130", true)] {
        let c = compare(&a, &styled("<a:tblPr/>", yellow, figure));
        // The fill is formatting; a changed figure is a table change apart.
        let t = of(&c, Kind::Table);
        assert_eq!(t.len(), usize::from(changed_text), "{:?}", changes(&c));
        assert!(t.iter().all(|t| t.properties.is_empty()), "{:?}", changes(&c));
        let f = of(&c, Kind::Format);
        assert_eq!(f.len(), 1, "{:?}", changes(&c));
        let (base, other) = (f[0].base.as_ref().unwrap(), f[0].other.as_ref().unwrap());
        assert_eq!((other.row, other.column, other.paragraph), (Some(2), Some(2), None));
        assert_eq!(base.text != other.text, changed_text);
        assert_eq!(f[0].properties.len(), 1);
        assert_eq!((&*f[0].properties[0].name, f[0].properties[0].base.is_null()), ("fill", true));
    }
}

#[test]
fn a_picture_fill_compares_by_its_image() {
    let read = |rid: &str, name: &str, bytes: &[u8]| {
        let fill = format!(r#"<a:blipFill><a:blip r:embed="{rid}"/><a:stretch/></a:blipFill>"#);
        let slide = one(&placed_box(5, "Panel", "New", (0, 0, INCH, INCH), &fill)).part(rid, "image", name, bytes);
        deck(vec![slide])
    };
    let a = read("rId7", "media/image1.png", b"one");
    assert!(changes(&compare(&a, &read("rId9", "media/image4.png", b"one"))).is_empty());
    let c = compare(&a, &read("rId7", "media/image1.png", b"two"));
    assert_eq!(of(&c, Kind::Format)[0].properties[0].name, "fill", "{:?}", changes(&c));
}

/// A box with this fill and line of its own (`own`) and this `p:style`.
fn styled_box(own: &str, style: &str, text: &str) -> Presentation {
    let xml = placed_box(5, "Badge", text, (0, 0, INCH, INCH), own)
        .replace("</p:spPr>", &format!("</p:spPr><p:style>{style}</p:style>"));
    deck(vec![one(&xml)])
}

fn style(index: u32, colour: &str) -> String {
    ["lnRef", "fillRef", "effectRef"]
        .map(|r| {
            // The gallery's plain styles give no effect but still colour it.
            let index = if r == "effectRef" { 0 } else { index };
            format!(r#"<a:{r} idx="{index}"><a:schemeClr val="{colour}"/></a:{r}>"#)
        })
        .concat()
}

#[test]
fn another_shape_style_is_one_format_change_on_the_shape() {
    let names = |a: &Presentation, b: &Presentation| {
        let c = compare(a, b);
        let found: Vec<Vec<_>> =
            of(&c, Kind::Format).iter().map(|x| x.properties.iter().map(|p| p.name.clone()).collect()).collect();
        assert_eq!(found.len(), changes(&c).len());
        found
    };
    let a = styled_box("", &style(1, "accent1"), "New");
    assert_eq!(names(&a, &styled_box("", &style(1, "accent2"), "New")), [["lineStyle", "fillStyle"]]);
    // A fill and a full line of the shape's own hide the style's.
    let own = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#;
    let hidden = |colour: &str| styled_box(own, &style(1, colour), "New");
    assert!(names(&hidden("accent1"), &hidden("accent2")).is_empty());
    // A line that writes no width takes the style's.
    let thin = r#"<a:noFill/><a:ln><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#;
    let (x, y) = (styled_box(thin, &style(1, "accent1"), "New"), styled_box(thin, &style(2, "accent1"), "New"));
    assert_eq!(names(&x, &y), [["lineStyle"]]);
    // The font shows only on text.
    let font = |colour: &str| {
        let font = format!(r#"<a:fontRef idx="minor"><a:schemeClr val="{colour}"/></a:fontRef>"#);
        styled_box("", &font, "New")
    };
    assert_eq!(names(&font("lt1"), &font("dk1")), [["fontStyle"]]);
    let effect = |index: u32| styled_box("", &format!(r#"<a:effectRef idx="{index}"/>"#), "New");
    assert_eq!(names(&effect(0), &effect(2)), [["effectStyle"]]);
    // A connector has nothing to fill.
    let connector = |colour: &str| {
        let xml = format!(
            r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="6" name="Link"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr/><p:style><a:fillRef idx="1"><a:schemeClr val="{colour}"/></a:fillRef></p:style></p:cxnSp>"#
        );
        deck(vec![one(&xml)])
    };
    assert!(names(&connector("accent1"), &connector("accent2")).is_empty());
}
