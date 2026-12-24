//! What a comparison says about charts: what one reads off them as chart
//! changes, looks as formatting, each on the chart or the series it is about.

mod common;

use std::time::{Duration, Instant};

use common::{assert_mirrors, assert_same, changes, compare, deck, edited, of, read, said, saved};
use pptdif::diff::{Change, Comparison, Kind, Status};
use pptdif::model::{Chart, Presentation};
use pptdif::{ErrorCode, Limits, read_bytes, read_bytes_with, views};
use pptdif_fixtures::{RawDeck, RawSlide, chart_frame, chart_part, charts, members, newer_chart_frame, stored};

const COMBINED: &str = "ppt/charts/combined.xml";
const POINTS: &str = "ppt/charts/points.xml";
const DEEP: &str = "ppt/charts/deep.xml";
const SLICES: &str = "ppt/charts/slices.xml";
const WATERFALL: &str = "ppt/charts/waterfall.xml";
const OTHERS: &str = "ppt/charts/others.xml";
const DRAWING: &str = "ppt/drawings/drawing1.xml";
const SAVED: &str = "ppt/charts/chart1.xml";

/// `chart [Timber] values: [1.0] => [2.0]`, with the series a change is on.
fn lines(c: &Comparison) -> Vec<String> {
    let on = |c: &Change| {
        let name = |side: &Option<pptdif::diff::Side>| side.as_ref().and_then(|s| s.text.clone());
        let name = name(&c.base).or_else(|| name(&c.other));
        name.map_or_else(String::new, |name| format!(" [{name}]"))
    };
    let one = |c: &Change| -> Vec<String> {
        let start = format!("{}{}", c.kind.as_str(), on(c));
        if c.properties.is_empty() {
            return vec![format!("{start} {:?}", c.status)];
        }
        c.properties.iter().map(|p| format!("{start} {}: {} => {}", p.name, p.base, p.other)).collect()
    };
    changes(c).into_iter().flat_map(one).collect()
}

/// What is said of an edit to the deck of charts, each of its edits the first
/// place in a part that says one text and now says another.
fn said_of(edits: &[(&str, &str, &str)]) -> Vec<String> {
    let base = read(&charts());
    let other = read_bytes(edited(&charts(), edits)).unwrap();
    assert_mirrors(&base, &other);
    lines(&compare(&base, &other))
}

/// The same for the chart that PowerPoint saved.
fn said_of_saved(edits: &[(&str, &str, bool)]) -> Vec<String> {
    let (base, other) = (saved("powerpoint-saved.pptx"), read_bytes(saved_with(edits)).unwrap());
    assert_mirrors(&base, &other);
    lines(&compare(&base, &other))
}

/// The deck that PowerPoint saved with other texts in its chart, at the first
/// place or everywhere.
fn saved_with(edits: &[(&str, &str, bool)]) -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/powerpoint/powerpoint-saved.pptx");
    let mut all = members(&std::fs::read(path).unwrap());
    let (_, chart) = all.iter_mut().find(|(name, _)| name == SAVED).unwrap();
    let mut xml = String::from_utf8(std::mem::take(chart)).unwrap();
    for (from, to, everywhere) in edits {
        assert!(xml.contains(from), "{from}");
        xml = if *everywhere { xml.replace(from, to) } else { xml.replacen(from, to, 1) };
    }
    *chart = xml.into_bytes();
    stored(&all)
}

const NAMESPACE: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A deck of one chart with this inside `c:chart`.
fn charted(inside: &str) -> Presentation {
    let xml = format!("<c:chartSpace {NAMESPACE}><c:chart>{inside}</c:chart></c:chartSpace>");
    of_part(&xml)
}

fn of_part(xml: &str) -> Presentation {
    read(&RawDeck::new().slide(slide_of(xml)))
}

fn slide_of(xml: &str) -> RawSlide {
    RawSlide::new(1, &chart_frame(7, "Spend", "rIdC")).part("rIdC", "chart", "charts/chart1.xml", xml.as_bytes())
}

fn chart_of(d: &Presentation) -> &Chart {
    d.slides[0].shapes[0].chart.as_ref().unwrap()
}

fn series(name: &str, order: usize, categories: &str, values: &[f64]) -> String {
    let points = |all: &mut dyn Iterator<Item = String>| -> String {
        all.enumerate().map(|(n, v)| format!(r#"<c:pt idx="{n}"><c:v>{v}</c:v></c:pt>"#)).collect::<Vec<_>>().concat()
    };
    format!(
        r#"<c:ser><c:idx val="{order}"/><c:order val="{order}"/><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{}</c:numCache></c:numRef></c:val></c:ser>"#,
        points(&mut categories.split(' ').map(str::to_owned)),
        points(&mut values.iter().map(f64::to_string)),
    )
}

#[test]
fn a_deck_of_charts_says_nothing_of_itself() {
    let deck = read(&charts());
    assert_same(&deck);
    assert_mirrors(&deck, &saved("powerpoint-saved.pptx"));
    assert!(deck.unread.is_empty(), "{:?}", deck.unread);
}

/// Everything here was once a hash of the chart, or went unsaid where its
/// figures changed too.
#[test]
fn what_one_reads_off_a_chart_is_a_chart_change() {
    for (part, from, to, expected) in [
        (
            COMBINED,
            "Use of materials",
            "Materials used",
            r#"chart title: "Use of materials\n(tonnes)" => "Materials used\n(tonnes)""#,
        ),
        (COMBINED, ">Month<", ">Period<", r#"chart categoryAxis.title: "Month" => "Period""#),
        (
            COMBINED,
            r#"grouping val="clustered""#,
            r#"grouping val="stacked""#,
            r#"chart grouping: "clustered" => "stacked""#,
        ),
        (COMBINED, r#"barDir val="col""#, r#"barDir val="bar""#, r#"chart direction: "col" => "bar""#),
        (COMBINED, r#"<c:max val="40"/>"#, r#"<c:max val="60.0"/>"#, r#"chart valueAxis.max: "40" => "60""#),
        (COMBINED, r#"<c:max val="1"/>"#, r#"<c:max val="0.8"/>"#, r#"chart secondaryValueAxis.max: "1" => "0.8""#),
        (
            COMBINED,
            r##"numFmt formatCode="#,##0""##,
            r#"numFmt formatCode="0""#,
            r##"chart valueAxis.numberFormat: "#,##0" => "0""##,
        ),
        (
            COMBINED,
            r##"numFmt formatCode="#,##0""##,
            r#"numFmt formatCode="0%""#,
            r##"chart valueAxis.numberFormat: "#,##0" => "0%""##,
        ),
        (
            COMBINED,
            r#"<c:idx val="1"/><c:delete val="1"/></c:legendEntry>"#,
            r#"<c:idx val="1"/><c:delete val="0"/></c:legendEntry>"#,
            r#"chart legend.entry[2].hidden: "1" => "0""#,
        ),
        (COMBINED, "<c:v>12</c:v>", "<c:v>14</c:v>", "chart [Timber] values: [12.0,18.0,15.0] => [14.0,18.0,15.0]"),
        (COMBINED, "#N/A", "25", r##"chart [Steel] values: [30.0,"#N/A",20.0] => [30.0,25.0,20.0]"##),
        (COMBINED, "<c:v>Timber<", "<c:v>Wood<", r#"chart [Timber] name: "Timber" => "Wood""#),
        (
            COMBINED,
            "<a:t>Storm: ",
            "<a:t>Gale: ",
            r#"chart [Timber] labels.point[2].text: "Storm: [VALUE]" => "Gale: [VALUE]""#,
        ),
        (
            COMBINED,
            r#"trendlineType val="poly""#,
            r#"trendlineType val="linear""#,
            r#"chart [Timber] trendline.trendlineType: "poly" => "linear""#,
        ),
        (COMBINED, r#"<c:val val="1.5"/>"#, r#"<c:val val="2.5"/>"#, r#"chart [Timber] errorBars.val: "1.5" => "2.5""#),
        (
            COMBINED,
            r##"idx="1" formatCode="#,##0.0""##,
            r#"idx="1" formatCode="0""#,
            r##"chart [Timber] point[2].numberFormat: "#,##0.0" => "0""##,
        ),
        (DRAWING, "February", "March", r#"chart drawing[1].text: "Floods in February" => "Floods in March""#),
        (POINTS, "<c:v>0.1</c:v>", "<c:v>0.7</c:v>", r#"chart [Soil] xErrorBars.plus: "0.1; 0.2" => "0.7; 0.2""#),
        (POINTS, "<c:v>20</c:v>", "<c:v>30</c:v>", r#"chart [Wells north] sizes: "10; 20" => "10; 30""#),
        (
            POINTS,
            "<c:formatCode>0</c:formatCode>",
            "<c:formatCode>0.0</c:formatCode>",
            r#"chart [Wells north] sizes.numberFormat: "0" => "0.0""#,
        ),
        (POINTS, ">Depth<", ">Height<", r#"chart categoryAxis.title: "Depth" => "Height""#),
        (POINTS, ">Load<", ">Weight<", r#"chart valueAxis.title: "Load" => "Weight""#),
        (
            SLICES,
            r#"secondPiePt val="1""#,
            r#"secondPiePt val="0""#,
            r#"chart plot[2].custSplit.secondPiePt: "1" => "0""#,
        ),
        (WATERFALL, ">90<", ">95<", "chart [Budget] values: [120.0,-30.0,90.0] => [120.0,-30.0,95.0]"),
        (
            WATERFALL,
            ">Repairs<",
            ">Dredging<",
            r#"chart [Budget] categories: ["Opening","Repairs","Closing"] => ["Opening","Dredging","Closing"]"#,
        ),
        (WATERFALL, "From year to year", "Two years", r#"chart title: "From year to year" => "Two years""#),
        (WATERFALL, r#"<cx:idx val="2"/>"#, "", r#"chart [Budget] layoutPr.subtotals: "1, 3" => "1""#),
        (
            WATERFALL,
            r#"idx="2"/></cx:dataLabels>"#,
            r#"idx="1"/></cx:dataLabels>"#,
            r#"chart [Budget] labels.point[2]: null => "shows=nothing""#,
        ),
        (OTHERS, r#"binSize val="2""#, r#"binSize val="5""#, r#"chart layoutPr.binning.binSize: "2" => "5""#),
        (OTHERS, ">42<", ">43<", r#"chart data[9].val: "42; 17" => "43; 17""#),
        (
            "ppt/charts/_rels/others.xml.rels",
            "https://harbour",
            "https://quay",
            r#"chart workbook: "https://harbour.example/species.xlsx" => "https://quay.example/species.xlsx""#,
        ),
    ] {
        let said = said_of(&[(part, from, to)]);
        assert_eq!(said.first().map(String::as_str), Some(expected), "{said:?}");
        assert!(said.iter().all(|s| s.starts_with("chart")), "{said:?}");
        // A label that moves to another point is gone from the first.
        assert_eq!(said.len(), if expected.contains("labels.point[2]: null") { 2 } else { 1 }, "{said:?}");
    }
}

#[test]
fn looks_alone_are_formatting() {
    for (part, from, to, expected) in [
        (
            COMBINED,
            "405060",
            "604050",
            r#"format [Timber] fill: "solidFill{srgbClr(val=405060){}}" => "solidFill{srgbClr(val=604050){}}""#,
        ),
        (
            COMBINED,
            "C00000",
            "00C000",
            r#"format [Timber] point[3].fill: "solidFill{srgbClr(val=C00000){}}" => "solidFill{srgbClr(val=00C000){}}""#,
        ),
        (COMBINED, r#"legendPos val="r""#, r#"legendPos val="t""#, r#"format legend.position: "r" => "t""#),
        (
            COMBINED,
            r#"symbol val="diamond""#,
            r#"symbol val="circle""#,
            r#"format [Hours] marker.symbol: "diamond" => "circle""#,
        ),
        (COMBINED, r#"gapWidth val="80""#, r#"gapWidth val="90%""#, r#"format gapWidth: "80" => "90""#),
        (COMBINED, r#"style val="10""#, r#"style val="11""#, r#"format style: "10" => "11""#),
        (
            COMBINED,
            r#"<a:defRPr sz="900" b="1"/>"#,
            r#"<a:defRPr sz="1000" b="1"/>"#,
            r#"format [Timber] labels.text.size: "9pt" => "10pt""#,
        ),
        (
            COMBINED,
            r#"sz="1000" b="1"/><a:t>(t"#,
            r#"sz="1000" b="0"/><a:t>(t"#,
            r#"format title.text[2].bold: "1" => "0""#,
        ),
        (
            DRAWING,
            "FFFFCC",
            "CCFFFF",
            r#"format drawing[1].fill: "solidFill{srgbClr(val=FFFFCC){}}" => "solidFill{srgbClr(val=CCFFFF){}}""#,
        ),
        (DEEP, r#"rotX val="20""#, r#"rotX val="25""#, r#"format view3D.rotX: "20" => "25""#),
        (WATERFALL, r#"gapWidth="0.5""#, r#"gapWidth="0.7""#, r#"format categoryAxis.gapWidth: "0.5" => "0.7""#),
    ] {
        assert_eq!(said_of(&[(part, from, to)]), [expected]);
    }
}

/// PowerPoint's own chart, edited the way its commands do.
#[test]
fn the_saved_chart_says_what_changed() {
    assert_eq!(
        said_of_saved(&[("<c:v>Category 2</c:v>", "<c:v>Category Two</c:v>", true)]),
        [
            r#"chart categories: ["Category 1","Category 2","Category 3","Category 4"] => ["Category 1","Category Two","Category 3","Category 4"]"#
        ]
    );
    assert_eq!(
        said_of_saved(&[(r#"<c:showVal val="0"/>"#, r#"<c:showVal val="1"/>"#, false)]),
        [r#"chart labels: null => "shows=value""#]
    );
    // The figures change, and so does the scale: both are said.
    assert_eq!(
        said_of_saved(&[
            ("<c:v>4.3</c:v>", "<c:v>9.3</c:v>", false),
            (
                r#"<c:valAx><c:axId val="493153263"/><c:scaling><c:orientation val="minMax"/>"#,
                r#"<c:valAx><c:axId val="493153263"/><c:scaling><c:orientation val="minMax"/><c:max val="10"/>"#,
                false
            ),
        ]),
        [r#"chart valueAxis.max: null => "10""#, "chart [Series 1] values: [4.3,2.5,3.5,4.5] => [9.3,2.5,3.5,4.5]",]
    );
}

/// A series that is drawn as a line now keeps its name, wherever the file
/// puts it.
#[test]
fn a_series_pairs_across_the_plots_of_a_combined_chart() {
    let all = [("Timber", 0), ("Steel", 1), ("Hours", 2)];
    let with_line = |line: &[&str], axes: [u32; 2]| {
        let in_plot = |of_line: bool| -> String {
            let own = all.iter().filter(|(name, _)| line.contains(name) == of_line);
            own.map(|(name, n)| series(name, *n, "Q1 Q2", &[1.0, 2.0])).collect::<Vec<_>>().concat()
        };
        let lines = match line {
            [] => String::new(),
            _ => format!(
                r#"<c:lineChart><c:grouping val="standard"/>{}<c:axId val="{}"/><c:axId val="{}"/></c:lineChart>"#,
                in_plot(true),
                axes[0],
                axes[1]
            ),
        };
        let axis = |kind: &str, id: u32| format!(r#"<c:{kind}><c:axId val="{id}"/></c:{kind}>"#);
        let second = if axes[0] == 1 { String::new() } else { axis("catAx", 3) + &axis("valAx", 4) };
        charted(&format!(
            r#"<c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}<c:axId val="1"/><c:axId val="2"/></c:barChart>{lines}{}{}{second}</c:plotArea>"#,
            in_plot(false),
            axis("catAx", 1),
            axis("valAx", 2),
        ))
    };
    let said = |a: &Presentation, b: &Presentation| {
        assert_mirrors(a, b);
        lines(&compare(a, b))
    };
    let (bars, hours, steel) = (with_line(&[], [1, 2]), with_line(&["Hours"], [1, 2]), with_line(&["Steel"], [1, 2]));
    assert_eq!(
        said(&bars, &hours),
        [
            r#"chart kinds: ["barChart"] => ["barChart","lineChart"]"#,
            r#"chart [Hours] kind: "barChart" => "lineChart""#,
        ]
    );
    assert_eq!(
        said(&hours, &steel),
        [r#"chart [Steel] kind: "barChart" => "lineChart""#, r#"chart [Hours] kind: "lineChart" => "barChart""#,]
    );
    let on_second = with_line(&["Hours"], [3, 4]);
    assert_eq!(
        said(&hours, &on_second),
        [
            r#"chart secondaryCategoryAxis: null => "type=category""#,
            r#"chart secondaryValueAxis: null => "1""#,
            "chart [Hours] secondaryAxis: false => true",
        ]
    );
    // All series of a chart that turns into a line chart say so once, with
    // what only bars have.
    let all_lines = charted(&format!(
        r#"<c:plotArea><c:lineChart><c:grouping val="standard"/>{}<c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/></c:valAx></c:plotArea>"#,
        all.iter().map(|(name, n)| series(name, *n, "Q1 Q2", &[1.0, 2.0])).collect::<Vec<_>>().concat()
    ));
    assert_eq!(said(&bars, &all_lines), [r#"chart kinds: ["barChart"] => ["lineChart"]"#]);
}

/// A chart of one plot, with the axes that PowerPoint gives it, and `scale`
/// and `more` in the axis of the values.
fn of_kind(kind: &str, settings: &str, scale: &str, more: &str) -> Presentation {
    let along = match kind {
        "scatterChart" => {
            r#"<c:valAx><c:axId val="1"/><c:delete val="0"/><c:axPos val="b"/><c:crossBetween val="midCat"/></c:valAx>"#
        }
        "dates" => {
            r#"<c:dateAx><c:axId val="1"/><c:delete val="0"/><c:axPos val="b"/><c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="months"/></c:dateAx>"#
        }
        _ => {
            r#"<c:catAx><c:axId val="1"/><c:delete val="0"/><c:axPos val="b"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#
        }
    };
    let axes = match kind {
        "pieChart" => String::new(),
        _ => format!(
            r#"{along}<c:valAx><c:axId val="2"/><c:scaling>{scale}</c:scaling><c:delete val="0"/><c:axPos val="l"/>{more}<c:crossBetween val="between"/></c:valAx>"#
        ),
    };
    let kind = if kind == "dates" { "barChart" } else { kind };
    charted(&format!(
        r#"<c:plotArea><c:{kind}>{settings}{}<c:axId val="1"/><c:axId val="2"/></c:{kind}>{axes}</c:plotArea>"#,
        series("Timber", 0, "Q1 Q2", &[1.0, 2.0])
    ))
}

const BARS: &str = r#"<c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:gapWidth val="80"/><c:overlap val="-20"/>"#;
const LINES: &str = r#"<c:grouping val="standard"/><c:varyColors val="0"/><c:marker val="1"/>"#;

/// A line has no gaps, and a pie has no axes: that is said with the kind.
#[test]
fn what_another_kind_of_chart_cannot_have_follows_from_the_kind() {
    let bars = of_kind("barChart", BARS, "", "");
    let kinds = |other: &str| format!(r#"chart kinds: ["barChart"] => ["{other}"]"#);
    let solid = r#"<c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:gapWidth val="80"/><c:gapDepth val="50"/><c:shape val="box"/>"#;
    let points = r#"<c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>"#;
    for (kind, settings, more) in [
        ("lineChart", LINES, None),
        ("areaChart", r#"<c:grouping val="standard"/><c:varyColors val="0"/><c:dropLines/>"#, None),
        ("bar3DChart", solid, None),
        ("pieChart", r#"<c:varyColors val="0"/><c:firstSliceAng val="90"/>"#, None),
        // Its other axis goes by values too.
        ("scatterChart", points, None),
        // Each can have this, so it isn't the kind that tells.
        (
            "lineChart",
            r#"<c:grouping val="stacked"/><c:varyColors val="0"/>"#,
            Some(r#"chart grouping: "clustered" => "stacked""#),
        ),
        (
            "areaChart",
            r#"<c:grouping val="standard"/><c:varyColors val="1"/>"#,
            Some(r#"format varyColors: "0" => "1""#),
        ),
    ] {
        let other = of_kind(kind, settings, "", "");
        assert_mirrors(&bars, &other);
        let expected: Vec<String> = std::iter::once(kinds(kind)).chain(more.map(str::to_owned)).collect();
        assert_eq!(lines(&compare(&bars, &other)), expected);
    }
    // A pie shows no trend and no table of its figures, which a line can.
    let with = |kind: &str, trend: &str, table: &str| {
        let series = series("Timber", 0, "Q1 Q2", &[1.0, 2.0]).replace("<c:cat>", &format!("{trend}<c:cat>"));
        charted(&format!("<c:plotArea><c:{kind}>{series}</c:{kind}>{table}</c:plotArea>"))
    };
    let trend = r#"<c:trendline><c:trendlineType val="linear"/></c:trendline><c:errBars><c:errValType val="stdErr"/></c:errBars>"#;
    let base = with("barChart", trend, "<c:dTable/>");
    assert_eq!(lines(&compare(&base, &with("pieChart", "", ""))), [kinds("pieChart")]);
    assert_eq!(lines(&compare(&base, &with("lineChart", "", ""))).len(), 4);
    // An axis of dates has other settings than one of categories.
    let dates = of_kind("dates", BARS, "", "");
    assert_mirrors(&bars, &dates);
    assert_eq!(lines(&compare(&bars, &dates)), [r#"chart categoryAxis.type: "category" => "date""#,]);
}

/// Whoever turns bars into a line may fix the scale at the same time.
#[test]
fn what_changed_together_with_the_kind_is_said() {
    let title = "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Tonnes</a:t></a:r></a:p></c:rich></c:tx></c:title>";
    let percent = r#"<c:numFmt formatCode="0%" sourceLinked="0"/>"#;
    for (kind, settings) in [
        ("lineChart", LINES),
        ("scatterChart", r#"<c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>"#),
        ("bar3DChart", BARS),
        ("radarChart", r#"<c:radarStyle val="marker"/><c:varyColors val="0"/>"#),
    ] {
        for (scale, more, expected) in [
            (r#"<c:max val="10"/>"#, "", r#"chart valueAxis.max: null => "10""#),
            (r#"<c:min val="2"/>"#, "", r#"chart valueAxis.min: null => "2""#),
            ("", title, r#"chart valueAxis.title: null => "Tonnes""#),
            ("", percent, r#"chart valueAxis.numberFormat: null => "0%, sourceLinked=0""#),
            ("", "<c:majorGridlines/>", r#"format valueAxis.majorGridlines: null => "1""#),
        ] {
            let kinds = format!(r#"chart kinds: ["barChart"] => ["{kind}"]"#);
            let (base, other) = (of_kind("barChart", BARS, "", ""), of_kind(kind, settings, scale, more));
            assert_mirrors(&base, &other);
            assert_eq!(lines(&compare(&base, &other)), [kinds.as_str(), expected], "{kind}");
            // And what was taken off with it.
            let (base, other) = (of_kind("barChart", BARS, scale, more), of_kind(kind, settings, "", ""));
            let (name, value) = expected.split_once(": null => ").unwrap();
            let gone = format!("{name}: {value} => null");
            assert_eq!(lines(&compare(&base, &other)), [kinds, gone], "{kind}");
        }
    }
    // The newer kinds alike.
    let newer = |kind: &str, scale: &str| {
        let axes = format!(
            r#"</cx:plotAreaRegion><cx:axis id="0"><cx:catScaling/></cx:axis><cx:axis id="1"><cx:valScaling{scale}/></cx:axis>"#
        );
        let chart = newer_chart("", &format!(r#"<cx:series layoutId="{kind}"/>"#));
        read(&RawDeck::new().slide(newer_slide(&chart.replace("</cx:plotAreaRegion>", &axes))))
    };
    let (base, other) = (newer("waterfall", ""), newer("boxWhisker", r#" max="200""#));
    assert_mirrors(&base, &other);
    assert_eq!(
        lines(&compare(&base, &other)),
        [r#"chart kinds: ["waterfall"] => ["boxWhisker"]"#, r#"chart valueAxis.max: null => "200""#]
    );
}

/// In a chart of several plots each compares with the one of its kind,
/// wherever that is.
#[test]
fn the_plots_of_a_combined_chart_compare_by_their_kind() {
    let with = |plots: &[(&str, &str)]| {
        let plots: Vec<String> =
            plots.iter().map(|(kind, settings)| format!("<c:{kind}>{settings}</c:{kind}>")).collect();
        charted(&format!("<c:plotArea>{}</c:plotArea>", plots.concat()))
    };
    let said = |a: &[(&str, &str)], b: &[(&str, &str)]| {
        let (a, b) = (with(a), with(b));
        assert_mirrors(&a, &b);
        lines(&compare(&a, &b))
    };
    let wide = BARS.replace(r#"gapWidth val="80""#, r#"gapWidth val="200""#);
    let area = ("areaChart", r#"<c:grouping val="standard"/><c:varyColors val="1"/>"#);
    let wider = r#"gapWidth: "80" => "200""#;
    for (base, other) in [
        (vec![("barChart", BARS)], vec![area, ("barChart", wide.as_str())]),
        (vec![("barChart", BARS), ("lineChart", LINES)], vec![area, ("barChart", wide.as_str()), ("lineChart", LINES)]),
    ] {
        let said = said(&base, &other);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("chart kinds: ") && said[1].ends_with(wider), "{said:?}");
    }
    // The k-th of two of a kind with the k-th.
    let two = [("barChart", BARS), ("barChart", BARS)];
    assert_eq!(said(&two, &[("barChart", BARS), ("barChart", &wide)]), [format!("format plot[2].{wider}")]);
}

/// A title is told once, whatever else it says, and what differs in one that
/// both have goes by its own name.
#[test]
fn a_title_is_said_once() {
    let words = |words: &str, looks: &str, overlay: &str| {
        format!(
            "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r>{looks}<a:t>{words}</a:t></a:r></a:p></c:rich></c:tx>{overlay}</c:title>"
        )
    };
    let (large, over) = (r#"<a:rPr sz="1400"/>"#, r#"<c:overlay val="0"/>"#);
    let plot = format!("<c:plotArea><c:barChart>{}</c:barChart></c:plotArea>", series("Timber", 0, "Q1", &[1.0]));
    let said = |a: &str, b: &str| {
        let (a, b) = (charted(&format!("{a}{plot}")), charted(&format!("{b}{plot}")));
        assert_mirrors(&a, &b);
        lines(&compare(&a, &b))
    };
    let (bare, full, automatic) =
        (words("Sales", "", ""), words("Sales", large, over), format!("<c:title>{over}</c:title>"));
    assert_eq!(said("", &bare), [r#"chart title: null => "Sales""#]);
    assert_eq!(said("", &full), [r#"chart title: null => "Sales""#]);
    assert_eq!(said("", &automatic), [r#"chart title: null => "automatic=1, overlay=0""#]);
    assert_eq!(said(&full, &words("Costs", large, over)), [r#"chart title: "Sales" => "Costs""#]);
    // The chart shows the name of its series from then on.
    assert_eq!(
        said(&words("Sales", "", over), &automatic),
        [r#"chart title: "Sales" => null"#, r#"chart title.automatic: null => "1""#]
    );
    assert_eq!(
        said(&bare, &full),
        [r#"format title.overlay: null => "0""#, r#"format title.text: null => "size=14pt""#]
    );
    // A newer chart writes what goes without saying.
    let (start, end) = ("<cx:title", "</cx:title>");
    let deck = charts();
    let xml = members(&deck.to_bytes()).into_iter().find(|(name, _)| name == WATERFALL).unwrap().1;
    let xml = std::str::from_utf8(&xml).unwrap();
    let own = &xml[xml.find(start).unwrap()..xml.find(end).unwrap() + end.len()];
    assert_eq!(said_of(&[(WATERFALL, own, "")]), [r#"chart title: "From year to year" => null"#]);
}

/// `c:order` ranks the series, and the file may hold them in any order.
#[test]
fn the_order_of_series_is_their_rank() {
    let bars = |all: &[(&str, usize)]| {
        let all: Vec<String> = all.iter().map(|(name, order)| series(name, *order, "Q1", &[1.0])).collect();
        charted(&format!("<c:plotArea><c:barChart>{}</c:barChart></c:plotArea>", all.concat()))
    };
    let base = bars(&[("North", 0), ("South", 1), ("East", 2)]);
    let same = bars(&[("East", 7), ("North", 1), ("South", 4)]);
    assert_eq!(lines(&compare(&base, &same)), [""; 0]);
    let moved = bars(&[("North", 1), ("South", 2), ("East", 0)]);
    assert_mirrors(&base, &moved);
    assert_eq!(lines(&compare(&base, &moved)), ["chart [East] order: 3 => 1"]);
    let fewer = bars(&[("North", 0), ("South", 1)]);
    assert_eq!(lines(&compare(&base, &fewer)), ["chart [East] values: [1.0] => null"]);
    let c = compare(&fewer, &base);
    let [added] = of(&c, Kind::Chart)[..] else { panic!("{:?}", changes(&c)) };
    assert_eq!((added.status, added.other.as_ref().unwrap().text.as_deref()), (Status::OnlyOther, Some("East")));
}

/// A series that comes or goes says what it adds to the chart.
#[test]
fn a_series_that_only_one_side_has_brings_its_figures() {
    let axes = r#"<c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/></c:valAx><c:catAx><c:axId val="3"/></c:catAx><c:valAx><c:axId val="4"/></c:valAx>"#;
    let with = |more: &[String], lines: &str| {
        let line = match lines {
            "" => String::new(),
            lines => format!(r#"<c:lineChart>{lines}<c:axId val="3"/><c:axId val="4"/></c:lineChart>"#),
        };
        charted(&format!(
            r#"<c:plotArea><c:barChart>{}{}<c:axId val="1"/><c:axId val="2"/></c:barChart>{line}{axes}</c:plotArea>"#,
            series("Timber", 0, "Q1 Q2", &[1.0, 2.0]),
            more.concat()
        ))
    };
    let said = |a: &Presentation, b: &Presentation| {
        assert_mirrors(a, b);
        lines(&compare(a, b))
    };
    let base = with(&[], "");
    // Its categories are those of the others, so they say nothing.
    let steel = series("Steel", 1, "Q1 Q2", &[3.0, 4.0]);
    assert_eq!(said(&base, &with(std::slice::from_ref(&steel), "")), ["chart [Steel] values: null => [3.0,4.0]"]);
    let own = series("Steel", 1, "North South", &[3.0, 4.0]);
    assert_eq!(
        said(&base, &with(&[own], "")),
        [r#"chart [Steel] categories: null => ["North","South"]"#, "chart [Steel] values: null => [3.0,4.0]"]
    );
    let on_second = said(&base, &with(&[], &steel));
    assert_eq!(
        on_second[on_second.len() - 3..],
        [
            r#"chart [Steel] kind: null => "lineChart""#,
            "chart [Steel] secondaryAxis: null => true",
            "chart [Steel] values: null => [3.0,4.0]",
        ]
    );
    // The first series of a chart brings the categories of the chart.
    let titled = |series: &str| {
        let title =
            "<c:title><c:tx><c:rich><a:p><a:r><a:t>Use of materials</a:t></a:r></a:p></c:rich></c:tx></c:title>";
        charted(&format!("{title}<c:plotArea><c:barChart>{series}</c:barChart></c:plotArea>"))
    };
    let (none, some) = (titled(""), titled(&format!("{steel}{}", steel.replace("Steel", "Sand"))));
    assert_eq!(
        said(&none, &some),
        [
            r#"chart categories: null => ["Q1","Q2"]"#,
            "chart [Steel] values: null => [3.0,4.0]",
            "chart [Sand] values: null => [3.0,4.0]",
        ]
    );
    let unnamed = titled("<c:ser><c:tx><c:v>Steel</c:v></c:tx><c:val><c:numRef/></c:val></c:ser>");
    assert_eq!(said(&none, &unnamed), ["chart [Steel] OnlyOther"], "it has no categories to name");
}

/// PowerPoint keeps a series that is filtered out in an extension.
#[test]
fn hiding_a_series_says_that_it_is_hidden() {
    let hours = |hidden: bool| {
        let own = series("Hours", 1, "Q1 Q2", &[3.0, 4.0]);
        let own = if hidden {
            format!(
                r#"<c:extLst><c:ext uri="{{02D57815-91ED-43cb-92C2-25804820EDAC}}" xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"><c15:filteredBarSeries>{}</c15:filteredBarSeries></c:ext></c:extLst>"#,
                own.replace("c:ser>", "c15:ser>")
            )
        } else {
            own
        };
        charted(&format!(
            "<c:plotArea><c:barChart>{}{own}</c:barChart></c:plotArea>",
            series("Costs", 0, "Q1 Q2", &[1.0, 2.0])
        ))
    };
    let (shown, hidden) = (hours(false), hours(true));
    assert_mirrors(&shown, &hidden);
    assert_eq!(lines(&compare(&shown, &hidden)), ["chart [Hours] hidden: false => true"]);
    // The newer charts have a flag for it.
    let first = r#"<cx:series layoutId="waterfall" "#;
    assert_eq!(
        said_of(&[(WATERFALL, first, r#"<cx:series layoutId="waterfall" hidden="true" "#)]),
        ["chart [Budget] hidden: false => true"]
    );
}

#[test]
fn categories_are_one_change_where_all_series_share_them() {
    let two = |first: &str, second: &str| {
        charted(&format!(
            "<c:plotArea><c:barChart>{}{}</c:barChart></c:plotArea>",
            series("North", 0, first, &[1.0, 2.0]),
            series("South", 1, second, &[3.0, 4.0])
        ))
    };
    let base = two("Q1 Q2", "Q1 Q2");
    let renamed = two("Q1 Q3", "Q1 Q3");
    assert_mirrors(&base, &renamed);
    assert_eq!(lines(&compare(&base, &renamed)), [r#"chart categories: ["Q1","Q2"] => ["Q1","Q3"]"#]);
    let apart = two("Q1 Q2", "Q1 Q3");
    assert_mirrors(&base, &apart);
    assert_eq!(lines(&compare(&base, &apart)), [r#"chart [South] categories: ["Q1","Q2"] => ["Q1","Q3"]"#]);
}

#[test]
fn dates_read_as_dates() {
    assert_eq!(
        said_of(&[(COMBINED, "<c:v>45323</c:v>", "<c:v>45351</c:v>")]),
        // Only the first series has another date, so it says so itself.
        [
            r#"chart [Timber] categories: ["2024-01-01","2024-02-01","2024-03-01"] => ["2024-01-01","2024-02-29","2024-03-01"]"#
        ]
    );
    let with = |settings: &str, code: &str, number: &str| {
        let cat = format!(
            r#"<c:cat><c:numRef><c:numCache><c:formatCode>{code}</c:formatCode><c:pt idx="0"><c:v>{number}</c:v></c:pt></c:numCache></c:numRef></c:cat>"#
        );
        let xml = format!(
            "<c:chartSpace {NAMESPACE}>{settings}<c:chart><c:plotArea><c:barChart><c:ser>{cat}</c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"
        );
        chart_of(&of_part(&xml)).series[0].categories[0].clone()
    };
    assert_eq!(with("", "yyyy\\-mm\\-dd", "45291"), "2023-12-31");
    assert_eq!(with("", "yyyy\\-mm\\-dd h:mm", "45291.75"), "2023-12-31 18:00");
    assert_eq!(with(r#"<c:date1904 val="1"/>"#, "m/d/yyyy", "43829"), "2023-12-31");
    // Without a value it says yes, like every such element.
    assert_eq!(with("<c:date1904/>", "m/d/yyyy", "43829"), "2023-12-31");
    assert_eq!(with(r#"<c:date1904 val="0"/>"#, "m/d/yyyy", "45291"), "2023-12-31");
    assert_eq!(with("", "0.00", "45291"), "45291");
}

/// An outer level is written where it changes, and holds until it does.
#[test]
fn an_outer_level_stands_for_the_points_after_it() {
    assert_eq!(
        *read(&charts()).slides[2].shapes[0].chart.as_ref().unwrap().series[0].categories,
        ["Spring / 2031", "Autumn / 2031"]
    );
}

/// The numbers the parts of a chart go by, where its figures come from, how it
/// prints, and the presets its look was picked from.
#[test]
fn what_does_not_count_in_a_chart() {
    let ids = [
        (r#"axId val="101""#, r#"axId val="901""#),
        (r#"crossAx val="101""#, r#"crossAx val="901""#),
        (r#"<c:idx val="4"/>"#, r#"<c:idx val="5"/>"#),
        ("00000001-5AF1", "00000009-5AF1"),
        (r#"c:lang val="en-GB""#, r#"c:lang val="ko-KR""#),
        ("Sheet1!$A$2:$A$4", "Costs!$B$2:$B$4"),
        ("Sheet1!$F$1", "Costs!$F$1"),
        (r#"orientation="landscape""#, r#"orientation="portrait""#),
    ];
    let base = charts();
    let mut all = members(&base.to_bytes());
    let (_, chart) = all.iter_mut().find(|(name, _)| name == COMBINED).unwrap();
    let mut xml = String::from_utf8(std::mem::take(chart)).unwrap();
    for (from, to) in ids {
        assert!(xml.contains(from), "{from}");
        xml = xml.replace(from, to);
    }
    *chart = xml.into_bytes();
    let other = read_bytes(stored(&all)).unwrap();
    assert_eq!(lines(&compare(&read(&base), &other)), [""; 0]);
    assert_eq!(said_of(&[(WATERFALL, "{A1}", "{C1}"), (WATERFALL, "Sheet1!$A$2", "Costs!$A$2")]), [""; 0]);
}

#[test]
fn a_default_written_out_says_nothing() {
    for (part, from, to) in [
        (COMBINED, r#"<c:showOutline val="1"/>"#, "<c:showOutline/>"),
        (COMBINED, r#"<c:dispRSqr val="1"/>"#, r#"<c:dispRSqr val="true"/>"#),
        (COMBINED, r#"<c:grouping val="clustered"/>"#, "<c:grouping/>"),
        (COMBINED, r#"<c:crossBetween val="between"/>"#, "<c:crossBetween val=\"between\" />"),
        (COMBINED, r#"<c:x val="0.1"/>"#, r#"<c:x val="1.0E-1"/>"#),
        (COMBINED, r#"<c:gapWidth val="80"/>"#, r#"<c:gapWidth val="80%"/>"#),
        (COMBINED, r#"<c:style val="10"/>"#, r#"<c:style val="110"/>"#),
        (DEEP, r#"<c:orientation val="minMax"/>"#, "<c:orientation/>"),
        (WATERFALL, r#"<cx:title pos="t" align="ctr" overlay="0">"#, "<cx:title>"),
        (WATERFALL, r#"<cx:axis id="0">"#, r#"<cx:axis id="0" hidden="0">"#),
    ] {
        assert_eq!(said_of(&[(part, from, to)]), [""; 0], "{to}");
    }
    // The standard leaves open what a chart without it does, so that is said.
    assert_eq!(
        said_of(&[(COMBINED, r#"<c:autoTitleDeleted val="0"/>"#, "")]),
        [r#"chart autoTitleDeleted: "0" => null"#]
    );
}

/// Programs write one number with more digits or fewer.
#[test]
fn a_number_written_with_other_digits_says_nothing() {
    let points = |kind: &str, numbers: [&str; 2]| {
        format!(
            r#"<c:{kind}><c:numRef><c:numCache><c:formatCode>General</c:formatCode><c:pt idx="0"><c:v>{}</c:v></c:pt><c:pt idx="1"><c:v>{}</c:v></c:pt></c:numCache></c:numRef></c:{kind}>"#,
            numbers[0], numbers[1]
        )
    };
    let with = |first: &str, half: &str| {
        let bars = format!(
            r#"<c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:val val="{first}"/></c:errBars><c:errBars><c:errDir val="x"/>{}</c:errBars>"#,
            points("plus", [first, half])
        );
        let (x, y, sizes) =
            (points("xVal", [first, half]), points("yVal", [first, half]), points("bubbleSize", [first, half]));
        charted(&format!("<c:plotArea><c:bubbleChart><c:ser>{bars}{x}{y}{sizes}</c:ser></c:bubbleChart></c:plotArea>"))
    };
    let base = with("2020", "0.1");
    for (first, half) in [("2020.0", "0.10000000000000001"), ("2.02E3", "1E-1"), (" 2020 ", ".1")] {
        assert_eq!(lines(&compare(&base, &with(first, half))), [""; 0], "{first}");
    }
    assert_eq!(*chart_of(&with("2.02E3", ".1")).series[0].categories, ["2020", "0.1"]);
    // Few digits in the file are not to be hundreds here.
    assert_eq!(*chart_of(&with("1E300", "1.0e-300")).series[0].categories, ["1e300", "1e-300"]);
    assert_eq!(lines(&compare(&base, &with("2020", "0.2"))).len(), 4);
    for (part, from, to) in [(OTHERS, ">42<", ">42.0<"), (OTHERS, r#"binSize val="2""#, r#"binSize val="2.0""#)] {
        assert_eq!(said_of(&[(part, from, to)]), [""; 0], "{to}");
    }
}

#[test]
fn a_workbook_behind_a_chart_compares_as_a_file() {
    let with = |content: &[u8]| {
        let mut all = members(&charts().to_bytes());
        all.iter_mut().find(|(name, _)| name == "ppt/embeddings/Workbook1.xlsx").unwrap().1 = content.to_vec();
        read_bytes(stored(&all)).unwrap()
    };
    let (base, other) = (read(&charts()), with(b"other figures"));
    assert_mirrors(&base, &other);
    assert_eq!(
        lines(&compare(&base, &other)),
        [r#"chart workbook: "xlsx, 7 bytes, e28884f4" => "xlsx, 13 bytes, 9d12c7b4""#]
    );
}

/// The drawing on a chart names its pictures by relationships of its own.
#[test]
fn a_picture_on_a_chart_compares_by_its_content() {
    let mut all = members(&charts().to_bytes());
    all.iter_mut().find(|(name, _)| name == "ppt/media/gauge.png").unwrap().1 = b"another gauge".to_vec();
    let (base, other) = (read(&charts()), read_bytes(stored(&all)).unwrap());
    assert_mirrors(&base, &other);
    let said = lines(&compare(&base, &other));
    assert!(said.len() == 1 && said[0].starts_with(r#"chart drawing[2].image: "image:"#), "{said:?}");
}

/// A part that a chart or its drawing leads to by a relationship of a kind
/// pptdif doesn't know, and the presets of the gallery, which don't count.
#[test]
fn other_parts_of_a_chart_compare_as_files() {
    for (rels, name) in
        [("ppt/charts/_rels/combined.xml.rels", "chart"), ("ppt/drawings/_rels/drawing1.xml.rels", "drawing")]
    {
        for (kind, counts) in [("widget", true), ("chartStyle", false), ("chartColorStyle", false)] {
            let with = |content: &str| {
                let mut all = members(&charts().to_bytes());
                let (_, own) = all.iter_mut().find(|(name, _)| name == rels).unwrap();
                let rel = format!(
                    r#"<Relationship Id="rId9" Type="http://office.example/{kind}" Target="../other/part1.xml"/></Relationships>"#
                );
                *own = std::str::from_utf8(own).unwrap().replace("</Relationships>", &rel).into_bytes();
                all.push(("ppt/other/part1.xml".to_owned(), content.as_bytes().to_vec()));
                read_bytes(stored(&all)).unwrap()
            };
            let said = lines(&compare(&with("<a/>"), &with("<b/>")));
            assert_eq!(said.len(), usize::from(counts), "{name}: {said:?}");
            assert!(said.iter().all(|s| s.starts_with("chart parts.widget: ")), "{said:?}");
        }
    }
}

/// A hostile file can name a point far out, or many levels of categories.
#[test]
fn far_points_and_many_levels_are_bounded() {
    let plot = |inside: &str| {
        format!(
            "<c:chartSpace {NAMESPACE}><c:chart><c:plotArea><c:pieChart><c:ser>{inside}</c:ser></c:pieChart></c:plotArea></c:chart></c:chartSpace>"
        )
    };
    let refused = |xml: &str| read_bytes(RawDeck::new().slide(slide_of(xml)).to_bytes()).unwrap_err().code;
    for n in ["4000000000", "18446744073709551615"] {
        let far = format!(
            r#"<c:val><c:numRef><c:numCache><c:pt idx="{n}"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val>"#
        );
        assert_eq!(refused(&plot(&far)), ErrorCode::InvalidArchive);
        assert_eq!(refused(&plot(&far.replace("c:val>", "c:cat>"))), ErrorCode::InvalidArchive);
        // Settings of a point far out cost nothing.
        let look = format!(r#"<c:dPt><c:idx val="{n}"/><c:explosion val="5"/></c:dPt>"#);
        assert_eq!(chart_of(&of_part(&plot(&look))).series[0].look.len(), 1);
    }
    let inner: String =
        (0..1000).map(|n| format!(r#"<c:pt idx="{n}"><c:v>x</c:v></c:pt>"#)).collect::<Vec<_>>().concat();
    let outer = r#"<c:lvl><c:pt idx="0"><c:v>y</c:v></c:pt></c:lvl>"#.repeat(1000);
    let levels = format!(
        "<c:cat><c:multiLvlStrRef><c:multiLvlStrCache><c:lvl>{inner}</c:lvl>{outer}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"
    );
    let bytes = RawDeck::new().slide(slide_of(&plot(&levels))).to_bytes();
    let limits = Limits { max_records: 100_000, ..Limits::default() };
    assert_eq!(read_bytes_with(bytes, &limits).unwrap_err().code, ErrorCode::InvalidArchive);
}

fn many(times: usize, one: impl Fn(usize) -> String) -> String {
    (0..times).map(one).collect::<Vec<_>>().concat()
}

/// A label that the file holds once may stand at any number of points, and
/// figures belong to any number of series.
#[test]
fn repeated_text_costs_what_it_takes() {
    let limits = Limits { max_records: 100_000, ..Limits::default() };
    let refused = |slide: RawSlide| {
        let read = read_bytes_with(RawDeck::new().slide(slide).to_bytes(), &limits);
        assert_eq!(read.map(|_| ()).unwrap_err().code, ErrorCode::InvalidArchive);
    };
    let long = "x".repeat(10_000);
    let inner = many(1000, |n| format!(r#"<c:pt idx="{n}"><c:v>a</c:v></c:pt>"#));
    refused(slide_of(&format!(
        r#"<c:chartSpace {NAMESPACE}><c:chart><c:plotArea><c:barChart><c:ser><c:cat><c:multiLvlStrRef><c:multiLvlStrCache><c:lvl>{inner}</c:lvl><c:lvl><c:pt idx="0"><c:v>{long}</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#
    )));
    refused(newer_slide(&newer_chart(
        &format!(
            r#"<cx:data id="0"><cx:numDim type="val"><cx:lvl><cx:pt idx="0">{long}</cx:pt></cx:lvl></cx:numDim></cx:data>"#
        ),
        &r#"<cx:series layoutId="funnel"><cx:dataId val="0"/></cx:series>"#.repeat(1000),
    )));
}

fn newer_chart(data: &str, series: &str) -> String {
    format!(
        r#"<cx:chartSpace xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData>{data}</cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion>{series}</cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"#
    )
}

fn newer_slide(xml: &str) -> RawSlide {
    let slide = RawSlide::new(1, &newer_chart_frame(7, "Spend", "rIdC"));
    slide.part("rIdC", "chartEx", "charts/chartEx1.xml", xml.as_bytes())
}

/// The numbers and names that a hostile file gives its figures and axes.
#[test]
fn long_names_and_many_axes_cost_no_more_than_reading_them() {
    let start = Instant::now();
    let long = "9".repeat(100_000);
    let points = many(2000, |n| format!(r#"<cx:pt idx="{n}" formatCode="0">1</cx:pt>"#));
    let data = |id: &str, kind: &str| {
        format!(r#"<cx:data id="{id}"><cx:numDim type="{kind}"><cx:lvl>{points}</cx:lvl></cx:numDim></cx:data>"#)
    };
    let axes = r#"<cx:axisId val="1"/>"#.repeat(60_000);
    let kinds = many(20_000, |n| format!(r#"<cx:series layoutId="k{n}"/>"#));
    let deck = read(&RawDeck::new().slide(newer_slide(&newer_chart(
        &(data(&long, "val") + &data("1", &long)),
        &format!(r#"<cx:series layoutId="funnel"><cx:dataId val="{long}"/>{axes}</cx:series>{kinds}"#),
    ))));
    let chart = chart_of(&deck);
    assert_eq!(chart.series[0].values.len(), 2000, "its figures by the same long number");
    let paths = chart.about.keys().chain(chart.series[0].about.keys());
    assert!(paths.map(|path| path.len()).max().unwrap() < 100);
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}

/// A value that is no number compares as the text it is, `NaN` too, which is
/// not even equal to itself.
#[test]
fn values_that_are_no_numbers_are_kept() {
    let with = |value: &str| {
        charted(&format!(
            r#"<c:plotArea><c:lineChart><c:ser><c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>{value}</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:lineChart></c:plotArea>"#
        ))
    };
    assert_same(&with("NaN"));
    assert_eq!(chart_of(&with("inf")).series[0].values, [None]);
    assert_eq!(lines(&compare(&with("#N/A"), &with("#REF!"))), [r##"chart values: ["#N/A"] => ["#REF!"]"##]);
}

#[test]
fn a_newer_chart_shows_in_the_text_view() {
    let deck = read(&charts());
    let text = serde_json::to_value(views::text("a.pptx", &deck, Some(5))).unwrap();
    let shape = &text["slides"][0]["shapes"][0];
    let lines: Vec<&str> = shape["paragraphs"].as_array().unwrap().iter().filter_map(|p| p["text"].as_str()).collect();
    assert_eq!(
        lines,
        ["From year to year", "Budget: Opening 120, Repairs -30, Closing 90", "Reserve (hidden): 1 1, 2 2, 3 3"]
    );
    assert_eq!(shape["chart"]["series"][0]["points"][1]["value"], -30.0);
    assert_eq!(shape["chart"]["series"][1]["hidden"], true);
    assert_eq!(shape["kind"], "chart");
}

/// A frame whose chart is of the older kind on one side and the newer on the
/// other compares as one chart.
#[test]
fn a_chart_that_turned_into_a_newer_kind_pairs() {
    let part = chart_part(&["Opening", "Closing"], &[("Budget", &[120.0, 90.0])]);
    let data = r#"<cx:data id="0"><cx:strDim type="cat"><cx:lvl ptCount="2"><cx:pt idx="0">Opening</cx:pt><cx:pt idx="1">Closing</cx:pt></cx:lvl></cx:strDim><cx:numDim type="val"><cx:lvl ptCount="2"><cx:pt idx="0">120</cx:pt><cx:pt idx="1">90</cx:pt></cx:lvl></cx:numDim></cx:data>"#;
    let series = r#"<cx:series layoutId="waterfall"><cx:tx><cx:txData><cx:v>Budget</cx:v></cx:txData></cx:tx><cx:dataId val="0"/></cx:series>"#;
    let newer = newer_chart(data, series);
    let kinds = r#"chart kinds: ["barChart"] => ["waterfall"]"#;
    let turned = |part: &str, newer: &str| {
        let (older, newer) = (deck(vec![slide_of(part)]), deck(vec![newer_slide(newer)]));
        assert_mirrors(&older, &newer);
        said(&compare(&older, &newer))
    };
    assert_eq!(turned(&part, &newer), [kinds]);
    // The two have other words for much that is the same, but not for this.
    let older = format!(
        r#"<c:chartSpace {NAMESPACE}><c:roundedCorners val="0"/><c:style val="2"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:barChart>{BARS}{}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crosses val="autoZero"/><c:auto val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:max val="200"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart></c:chartSpace>"#,
        self::series("Budget", 0, "Opening Closing", &[120.0, 90.0])
    );
    let axes = r#"</cx:plotAreaRegion><cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis><cx:axis id="1"><cx:valScaling/><cx:tickLabels/></cx:axis>"#;
    assert_eq!(
        turned(&older, &newer.replace("</cx:plotAreaRegion>", axes)),
        [
            kinds,
            r#"chart valueAxis.hidden: "1" => null"#,
            r#"chart valueAxis.max: "200" => null"#,
            r#"chart valueAxis.tickLabels: null => "1""#,
        ]
    );
}
