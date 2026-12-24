//! What two charts of a pair differ in: what one reads off them as chart
//! changes, and looks alone as format changes, each on the chart or on the
//! series it is about.

use std::collections::{HashMap, HashSet, VecDeque};
use std::slice::from_ref;
use std::sync::Arc;

use serde_json::{Value, json};

use super::objects::out_of_order;
use super::values::below;
use super::{Change, Kind, Property, ShapeRef, Side, Status, Work, changed};
use crate::model::{Chart, Format, Plot, Series};
use crate::node::Reference;

/// `barChart, 3 series`, for a chart that one side lacks.
pub(super) fn chart_shown(chart: &Chart) -> String {
    format!("{}, {} series", chart.kinds.join(" and "), chart.series.len())
}

/// How many series carry each name.
fn name_counts(s: &[Series]) -> HashMap<&str, usize> {
    let mut n: HashMap<&str, usize> = HashMap::new();
    for x in s {
        *n.entry(x.name.as_deref().unwrap_or_default()).or_default() += 1;
    }
    n
}

/// The series' name, when no other series on its side shares it.
fn unique<'a>(s: &'a Series, n: &HashMap<&str, usize>) -> Option<&'a str> {
    s.name.as_deref().filter(|x| n.get(x) == Some(&1))
}

/// Series pair by name where it is unique on both sides, whichever plot of a
/// combined chart they are in, the rest by position.
fn paired(a: &[Series], b: &[Series]) -> Vec<(usize, usize)> {
    let (na, nb) = (name_counts(a), name_counts(b));
    let by_name: HashMap<&str, usize> = b.iter().enumerate().filter_map(|(j, t)| Some((unique(t, &nb)?, j))).collect();
    let pairs = a.iter().enumerate().filter_map(|(i, s)| Some((i, *by_name.get(unique(s, &na)?)?))).collect();
    with_the_rest(pairs, a.len(), b.len())
}

/// Plots pair by their kind, in order where a chart has two of one, the rest
/// by position.
fn paired_plots(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let mut waiting: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (j, kind) in b.iter().enumerate() {
        waiting.entry(kind).or_default().push_back(j);
    }
    let alike = |(i, kind): (usize, &String)| Some((i, waiting.get_mut(kind.as_str())?.pop_front()?));
    let pairs = a.iter().enumerate().filter_map(alike).collect();
    with_the_rest(pairs, a.len(), b.len())
}

/// The pairs of the things on two sides, with those left over paired in order.
fn with_the_rest(mut pairs: Vec<(usize, usize)>, a: usize, b: usize) -> Vec<(usize, usize)> {
    let (used_a, used_b) = sides(&pairs);
    let free_a = (0..a).filter(|i| !used_a.contains(i));
    let free_b = (0..b).filter(|j| !used_b.contains(j));
    pairs.extend(free_a.zip(free_b));
    pairs.sort_unstable();
    pairs
}

fn sides(pairs: &[(usize, usize)]) -> (HashSet<usize>, HashSet<usize>) {
    (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect())
}

/// The values in one list, `null` for a point without one.
fn values(series: &Series) -> Value {
    let one = |(n, value): (usize, &Option<f64>)| match (value, series.no_numbers.get(&n)) {
        (None, Some(text)) => json!(text),
        (value, _) => json!(value),
    };
    series.values.iter().enumerate().map(one).collect()
}

/// What all series of a chart have in common.
fn common<T: PartialEq>(chart: &Chart, of: impl Fn(&Series) -> &Arc<T>) -> Option<&Arc<T>> {
    let (first, rest) = chart.series.split_first()?;
    let first = of(first);
    rest.iter().all(|s| Arc::ptr_eq(of(s), first) || of(s) == first).then_some(first)
}

// ---------------------------------------------------------------------------
// What a kind of chart can't have

/// `barChart` and the like, against `waterfall`.
fn is_older(kind: &str) -> bool {
    kind.ends_with("Chart")
}

/// Whether what is of this kind can have this element, by the schemas: a line
/// has no gaps between bars, and a pie has no axes.
fn can_have(kind: &str, element: &str) -> bool {
    // `bar` is `barChart` and `bar3DChart`.
    let is = |starts: &[&str]| starts.iter().any(|start| kind.starts_with(start));
    let solid = kind.contains("3D") || is(&["surface"]);
    match element {
        "bandFmts" | "wireframe" => is(&["surface"]),
        "bubble3D" | "bubbleScale" | "showNegBubbles" | "sizeRepresents" | "sizes" => is(&["bubble"]),
        "custSplit" | "ofPieType" | "secondPieSize" | "splitPos" | "splitType" => is(&["ofPie"]),
        "dTable" => is_older(kind) && !is(&["doughnut", "ofPie", "pie"]),
        "direction" => is(&["bar"]),
        "dropLines" => is(&["area", "line", "stock"]),
        "errorBars" | "trendline" | "xErrorBars" | "yErrorBars" => {
            is(&["area", "bar", "bubble", "line", "scatter", "stock"])
        }
        "explosion" => is(&["doughnut", "ofPie", "pie"]),
        "firstSliceAng" => is(&["doughnut", "pieChart"]),
        "gapDepth" => is(&["area3D", "bar3D", "line3D"]),
        "gapWidth" => is(&["bar", "ofPie"]),
        "grouping" => is(&["area", "bar", "line"]),
        "hiLowLines" | "upDownBars" => is(&["lineChart", "stock"]),
        "holeSize" => is(&["doughnut"]),
        "invertIfNegative" => is(&["bar", "bubble"]),
        "labels" | "point" => !is(&["surface"]),
        "marker" => is(&["line", "radar", "scatter", "stock"]),
        "overlap" => is(&["barChart"]),
        "pictureOptions" => is(&["area", "bar"]),
        "radarStyle" => is(&["radar"]),
        "scatterStyle" => is(&["scatter"]),
        "serLines" => is(&["barChart", "ofPie"]),
        "shape" => is(&["bar3D"]),
        "smooth" => is(&["line", "scatter", "stock"]),
        "backWall" | "floor" | "sideWall" | "view3D" => solid,
        "varyColors" => is_older(kind) && !is(&["stock", "surface"]),
        "autoTitleDeleted"
        | "dataDisplayOptions16"
        | "date1904"
        | "dispBlanksAs"
        | "plotVisOnly"
        | "roundedCorners"
        | "showDLblsOverMax"
        | "style" => is_older(kind),
        "seriesAxis" | "secondarySeriesAxis" => solid && !is(&["pie"]),
        "valueAxis" | "secondaryValueAxis" if is(&["funnel"]) => false,
        axis if is_axis(axis) => !is(&["doughnut", "ofPie", "pie", "regionMap", "sunburst", "treemap"]),
        _ => true,
    }
}

fn is_axis(element: &str) -> bool {
    element.ends_with("Axis")
}

/// Whether an axis of this type can have this element.
fn axis_can_have(of: &str, element: &str) -> bool {
    match element {
        "auto" | "lblOffset" => matches!(of, "category" | "date"),
        "lblAlgn" | "noMultiLvlLbl" => of == "category",
        "tickLblSkip" | "tickMarkSkip" => matches!(of, "category" | "series"),
        "baseTimeUnit" | "majorTimeUnit" | "minorTimeUnit" => of == "date",
        "crossBetween" | "dispUnits" => of == "value",
        "majorUnit" | "minorUnit" => matches!(of, "date" | "value"),
        _ => true,
    }
}

/// What an axis of the older charts and one of the newer say alike. For the
/// rest each has words of its own.
const OF_EVERY_AXIS: &[&str] = &[
    "effects",
    "fill",
    "line",
    "majorGridlines",
    "majorUnit",
    "max",
    "min",
    "minorGridlines",
    "minorUnit",
    "numberFormat",
    "text",
    "textBox",
    "title",
    "type",
];

/// What a chart, a plot, or a series says, and of which kinds it is.
struct Says<'a> {
    kinds: &'a [String],
    /// What one reads off it.
    about: &'a Format,
    /// That and its looks. Compared together, since an element may hold both,
    /// and one that says nothing of its looks is there all the same.
    all: Format,
}

impl<'a> Says<'a> {
    fn new(kinds: &'a [String], about: &'a Format, look: &Format) -> Self {
        let all = about.iter().chain(look).map(|(path, value)| (path.clone(), value.clone())).collect();
        Self { kinds, about, all }
    }

    /// What a chart says besides its plots and series, for a comparison with
    /// `other`. A title that only one of them has is told with its words. Where
    /// both have one, what differs in it is told by itself.
    fn chart(chart: &'a Chart, other: &Chart) -> Self {
        let mut own = Self::new(&chart.kinds, &chart.about, &chart.look);
        let has_title = |c: &Chart| {
            c.title.is_some() || [&c.about, &c.look].iter().any(|format| below(format, "title").next().is_some())
        };
        if has_title(chart) && has_title(other) {
            own.all.insert("title".into(), Reference::There.written());
        } else if chart.title.is_some() {
            own.all.retain(|path, _| !path.starts_with("title."));
        }
        own
    }

    fn plot(chart: &'a Chart, n: usize) -> Option<Self> {
        let Plot { about, look } = chart.plots.get(n)?;
        Some(Self::new(from_ref(chart.kinds.get(n)?), about, look))
    }

    fn series(series: &'a Series) -> Self {
        Self::new(from_ref(&series.kind), &series.about, &series.look)
    }

    fn is_older(&self) -> bool {
        self.kinds.iter().any(|kind| is_older(kind))
    }

    /// The type of an axis, which only one along the categories says.
    fn axis_type(&self, axis: &str) -> &str {
        let own = self.about.get(format!("{axis}.type").as_str()).map(String::as_str);
        own.unwrap_or(if axis.ends_with("eriesAxis") { "series" } else { "value" })
    }
}

/// One side can't have what the property says, because the two are of other
/// kinds, or an axis is of another type. That is said itself.
fn follows(p: &Property, a: &Says<'_>, b: &Says<'_>, turned: bool) -> bool {
    let other_kind = a.kinds != b.kinds;
    let element = p.name.split(['.', '[']).next().unwrap_or_default();
    let inside = &p.name[element.len()..];
    let setting = inside.trim_start_matches('.').split(['.', '[']).next().unwrap_or_default();
    // Bars that lie have their axes the other way round.
    if is_axis(element) && setting == "position" {
        return other_kind || turned;
    }
    if is_axis(element) && a.is_older() != b.is_older() {
        // The older charts say of every axis whether it is hidden, and where
        // its labels are.
        let on = |v: &Value| match setting {
            "hidden" => *v == "1",
            _ => !v.is_null() && *v != "none",
        };
        if matches!(setting, "hidden" | "tickLabels") {
            return on(&p.base) == on(&p.other);
        }
        if !setting.is_empty() && !OF_EVERY_AXIS.contains(&setting) {
            return true;
        }
    }
    let lacks = match (p.base.is_null(), p.other.is_null()) {
        (true, false) => a,
        (false, true) => b,
        _ => {
            let all =
                |wanted: &[&str]| [&p.base, &p.other].iter().all(|v| v.as_str().is_some_and(|v| wanted.contains(&v)));
            return other_kind
                && match (element, setting) {
                    // Bars side by side and a line are neither of them stacked.
                    ("grouping", "") => all(&["clustered", "standard"]),
                    // Points that go by two values have one of them there.
                    ("categoryAxis" | "secondaryCategoryAxis", "type") => p.base == "value" || p.other == "value",
                    _ => false,
                };
        }
    };
    if inside.is_empty() {
        return other_kind && !lacks.kinds.iter().any(|kind| can_have(kind, element));
    }
    // Each of the newer kinds has settings of its own in there.
    (other_kind && element == "layoutPr")
        || (is_axis(element)
            && a.axis_type(element) != b.axis_type(element)
            && !axis_can_have(lacks.axis_type(element), setting))
}

// ---------------------------------------------------------------------------
// What two charts say

/// `labels.point[10].text` in pieces that put point 10 after point 9.
fn in_order(path: &str) -> Vec<(String, usize)> {
    let piece = |part: &str| {
        let (name, n) = part.split_once('[').unwrap_or((part, ""));
        (name.to_owned(), n.trim_end_matches(']').parse().unwrap_or(0))
    };
    path.split('.').map(piece).collect()
}

/// What one reads off a chart, a plot, or a series, and its looks.
type AboutAndLook = [Vec<Property>; 2];

/// What two charts, plots, or series say differently besides what is `told`
/// already.
fn said(told: &[Property], a: &Says<'_>, b: &Says<'_>, turned: bool, work: &Work<'_>) -> AboutAndLook {
    let found = work.names.differences(&a.all, &b.all);
    // An element that one side lacks is no matter of looks if it holds more.
    let is_about = |p: &Property| [a, b].iter().any(|side| below(side.about, &p.name).next().is_some());
    let (about, mut look): (Vec<Property>, Vec<Property>) =
        found.into_iter().filter(|p| !follows(p, a, b, turned)).partition(is_about);
    // Where in a text a stretch of its formatting starts moves with the words.
    let reworded: HashSet<&str> =
        told.iter().chain(&about).map(|p| p.name.strip_suffix(".text").unwrap_or(&p.name)).collect();
    look.retain(|p| {
        let around = p.name.strip_suffix(".from").and_then(|name| name.rsplit_once(".text"));
        !around.is_some_and(|(around, _)| reworded.contains(around))
    });
    [about, look]
}

/// What the plots of two charts say differently.
fn said_of_plots(found: &mut AboutAndLook, a: &Chart, b: &Chart, work: &Work<'_>) {
    for (i, j) in paired_plots(&a.kinds, &b.kinds) {
        let (Some(own), Some(other)) = (Says::plot(a, i), Says::plot(b, j)) else { continue };
        for (all, props) in found.iter_mut().zip(said(&[], &own, &other, false, work)) {
            all.extend(props.into_iter().map(|p| match i {
                // Most charts have one plot, which needs no number.
                0 => p,
                _ => Property { name: format!("plot[{}].{}", i + 1, p.name).into(), ..p },
            }));
        }
    }
}

/// Everything the two charts of a pair differ in.
pub(super) fn chart_changes(
    a: &Chart,
    (ai, ra): (usize, &ShapeRef),
    b: &Chart,
    (bi, rb): (usize, &ShapeRef),
    work: &Work<'_>,
) -> Vec<Change> {
    let mut changes = Vec::new();
    // `told` goes first, the rest by name.
    let mut tell = |sides: (Side, Side), mut told: Vec<Property>, found: AboutAndLook| {
        let [mut about, look] = found.map(|mut own| {
            own.sort_by_cached_key(|p| in_order(&p.name));
            own
        });
        told.append(&mut about);
        for (kind, props) in [(Kind::Chart, told), (Kind::Format, look)] {
            if !props.is_empty() {
                changes.push(changed(kind, sides.0.clone(), sides.1.clone(), props));
            }
        }
    };
    let mut props = Vec::new();
    if a.kinds != b.kinds {
        props.push(Property::new("kinds", json!(a.kinds), json!(b.kinds)));
    }
    if a.title != b.title {
        props.push(Property::new("title", a.title.as_deref(), b.title.as_deref()));
    }
    // Series mostly share their categories, which then differ once.
    let categories = (common(a, |s| &s.categories), common(b, |s| &s.categories));
    let by_series =
        (categories.0.is_none() && !a.series.is_empty()) || (categories.1.is_none() && !b.series.is_empty());
    let some = |all: Option<&Arc<Vec<String>>>| all.is_some_and(|all| !all.is_empty());
    if !by_series && categories.0 != categories.1 && (some(categories.0) || some(categories.1)) {
        props.push(Property::new("categories", json!(categories.0), json!(categories.1)));
    }
    let labelled = |x: &Format, y: &Format| {
        let found = work.names.differences(x, y).into_iter();
        found.map(|p| Property { name: format!("categories.{}", p.name).into(), ..p })
    };
    let formats = (common(a, |s| &s.category_format), common(b, |s| &s.category_format));
    if let (Some(x), Some(y)) = formats {
        props.extend(labelled(x, y));
    }
    let direction = |chart: &'_ Chart| chart.plots.iter().find_map(|plot| plot.about.get("direction").cloned());
    let turned = direction(a) != direction(b);
    let mut found = said(&props, &Says::chart(a, b), &Says::chart(b, a), turned, work);
    said_of_plots(&mut found, a, b, work);
    tell((Side::shape(ai, ra), Side::shape(bi, rb)), props, found);

    let named = |slide, r: &ShapeRef, s: &Series| Side { text: s.name.clone(), ..Side::shape(slide, r) };
    let pairs = paired(&a.series, &b.series);
    // Plot order: paired series outside the longest run kept in order.
    let mut moved = out_of_order("order", &pairs);
    let combined = a.kinds.len() > 1 || b.kinds.len() > 1;
    for &(i, j) in &pairs {
        let (x, y) = (&a.series[i], &b.series[j]);
        let mut props: Vec<Property> = moved.remove(&(i, j)).into_iter().collect();
        if x.name != y.name {
            props.push(Property::new("name", x.name.as_deref(), y.name.as_deref()));
        }
        if combined && x.kind != y.kind {
            props.push(Property::new("kind", x.kind.as_str(), y.kind.as_str()));
        }
        if x.secondary != y.secondary {
            props.push(Property::new("secondaryAxis", x.secondary, y.secondary));
        }
        if x.hidden != y.hidden {
            props.push(Property::new("hidden", x.hidden, y.hidden));
        }
        if by_series && x.categories != y.categories {
            props.push(Property::new("categories", json!(x.categories), json!(y.categories)));
        }
        if !matches!(formats, (Some(_), Some(_))) {
            props.extend(labelled(&x.category_format, &y.category_format));
        }
        if (&x.values, &x.no_numbers) != (&y.values, &y.no_numbers) {
            props.push(Property::new("values", values(x), values(y)));
        }
        let found = said(&props, &Says::series(x), &Says::series(y), false, work);
        tell((named(ai, ra, x), named(bi, rb, y)), props, found);
    }
    // A series that only one side has says what it adds to the chart.
    let figures = |s: &Series| {
        let mut own: Vec<(&'static str, Value)> = Vec::new();
        own.extend(combined.then(|| ("kind", json!(s.kind))));
        own.extend(s.secondary.then(|| ("secondaryAxis", json!(true))));
        own.extend(s.hidden.then(|| ("hidden", json!(true))));
        own.extend((by_series && !s.categories.is_empty()).then(|| ("categories", json!(s.categories))));
        own.extend((!s.values.is_empty()).then(|| ("values", values(s))));
        own
    };
    let (used_a, used_b) = sides(&pairs);
    for (_, s) in a.series.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        let mut gone = Change::new(Kind::Chart, Status::OnlyBase, Some(named(ai, ra, s)), None);
        gone.properties = figures(s).into_iter().map(|(name, value)| Property::new(name, value, Value::Null)).collect();
        changes.push(gone);
    }
    for (_, s) in b.series.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        let mut added = Change::new(Kind::Chart, Status::OnlyOther, None, Some(named(bi, rb, s)));
        added.properties =
            figures(s).into_iter().map(|(name, value)| Property::new(name, Value::Null, value)).collect();
        changes.push(added);
    }
    changes
}
