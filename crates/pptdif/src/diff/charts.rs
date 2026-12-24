//! What two charts of a pair differ in: what one reads off them as chart
//! changes, and looks alone as format changes, each on the chart or on the
//! series it is about.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};

use super::objects::out_of_order;
use super::values::below;
use super::{Change, Kind, Property, ShapeRef, Side, Status, Work, changed};
use crate::model::{Chart, Format, Series};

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
    let mut pairs: Vec<(usize, usize)> =
        a.iter().enumerate().filter_map(|(i, s)| Some((i, *by_name.get(unique(s, &na)?)?))).collect();
    let (used_a, used_b) = sides(&pairs);
    let free_a = (0..a.len()).filter(|i| !used_a.contains(i));
    let free_b = (0..b.len()).filter(|j| !used_b.contains(j));
    pairs.extend(free_a.zip(free_b).collect::<Vec<_>>());
    pairs.sort_unstable();
    pairs
}

/// The values in one list, `null` for a point without one.
fn values(series: &Series) -> Value {
    let one = |(n, value): (usize, &Option<f64>)| match (value, series.no_numbers.get(&n)) {
        (None, Some(text)) => json!(text),
        (value, _) => json!(value),
    };
    series.values.iter().enumerate().map(one).collect()
}

fn sides(pairs: &[(usize, usize)]) -> (HashSet<usize>, HashSet<usize>) {
    (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect())
}

/// What all series of a chart have in common.
fn common<T: PartialEq>(chart: &Chart, of: impl Fn(&Series) -> &Arc<T>) -> Option<&Arc<T>> {
    let (first, rest) = chart.series.split_first()?;
    let first = of(first);
    rest.iter().all(|s| Arc::ptr_eq(of(s), first) || of(s) == first).then_some(first)
}

/// Settings that not every kind of chart has. Where the kinds differ, one
/// that only one side has follows from its kind.
const OF_A_KIND: &[&str] = &[
    "backWall",
    "bubble3D",
    "bubbleScale",
    "categoryAxis",
    "custSplit",
    "direction",
    "dropLines",
    "explosion",
    "firstSliceAng",
    "floor",
    "gapDepth",
    "gapWidth",
    "grouping",
    "hiLowLines",
    "holeSize",
    "invertIfNegative",
    "layoutPr",
    "marker",
    "ofPieType",
    "overlap",
    "plot",
    "radarStyle",
    "scatterStyle",
    "secondPieSize",
    "secondaryCategoryAxis",
    "secondaryValueAxis",
    "serLines",
    "seriesAxis",
    "shape",
    "showNegBubbles",
    "sideWall",
    "sizeRepresents",
    "sizes",
    "smooth",
    "splitPos",
    "splitType",
    "upDownBars",
    "valueAxis",
    "varyColors",
    "view3D",
    "wireframe",
];

/// `labels.point[10].text` in pieces that put point 10 after point 9.
fn in_order(path: &str) -> Vec<(String, usize)> {
    let piece = |part: &str| {
        let (name, n) = part.split_once('[').unwrap_or((part, ""));
        (name.to_owned(), n.trim_end_matches(']').parse().unwrap_or(0))
    };
    path.split('.').map(piece).collect()
}

/// What two series or charts say differently besides what is `told` already,
/// in two lists: what one reads off them, `told` first, and their looks.
fn said(
    mut told: Vec<Property>,
    (a, b): ([&Format; 2], [&Format; 2]),
    other_kind: bool,
    turned: bool,
    work: &Work<'_>,
) -> (Vec<Property>, Vec<Property>) {
    let one_sided = |p: &Property| p.base.is_null() != p.other.is_null();
    // An element that one side lacks is told once, though its looks are in
    // the other list.
    let about = work.names.differences(a[0], b[0]);
    let gone: Vec<&str> = about.iter().filter(|p| one_sided(p)).map(|p| p.name.as_ref()).collect();
    let without = |look: &Format| -> Format {
        let told: HashSet<&str> = gone.iter().flat_map(|name| below(look, name)).map(|(path, _)| path).collect();
        look.iter().filter(|(path, _)| !told.contains(path.as_ref())).map(|(k, v)| (k.clone(), v.clone())).collect()
    };
    let look = if gone.is_empty() {
        work.names.differences(a[1], b[1])
    } else {
        work.names.differences(&without(a[1]), &without(b[1]))
    };
    let follows = |p: &Property| {
        let element = p.name.split(['.', '[']).next().unwrap_or_default();
        // Bars side by side and a line are neither of them stacked.
        let not_stacked = |v: &Value| matches!(v.as_str(), Some("clustered" | "standard"));
        (other_kind && one_sided(p) && OF_A_KIND.binary_search(&element).is_ok())
            || (other_kind && *p.name == *"grouping" && not_stacked(&p.base) && not_stacked(&p.other))
            // Bars that lie have their axes the other way round.
            || ((other_kind || turned) && p.name.ends_with("Axis.position"))
    };
    // Where in a text a stretch of its formatting starts moves with the words.
    let reworded = |p: &Property| {
        let around = p.name.strip_suffix(".from").and_then(|name| name.rsplit_once(".text"));
        around.is_some_and(|(around, _)| {
            let is = |q: &Property| q.name.strip_suffix(".text").unwrap_or(&q.name) == around;
            told.iter().chain(&about).any(is)
        })
    };
    let look: Vec<Property> = look.into_iter().filter(|p| !reworded(p)).collect();
    let own = |all: Vec<Property>| {
        let mut own: Vec<Property> = all.into_iter().filter(|p| !follows(p)).collect();
        own.sort_by_cached_key(|p| in_order(&p.name));
        own
    };
    let look = own(look);
    told.extend(own(about));
    (told, look)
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
    let mut tell = |sides: (Side, Side), (about, look): (Vec<Property>, Vec<Property>)| {
        for (kind, props) in [(Kind::Chart, about), (Kind::Format, look)] {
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
    if let (Some(x), Some(y)) = categories
        && x != y
    {
        props.push(Property::new("categories", json!(x), json!(y)));
    }
    let labelled = |x: &Format, y: &Format| {
        let found = work.names.differences(x, y).into_iter();
        found.map(|p| Property { name: format!("categories.{}", p.name).into(), ..p })
    };
    let formats = (common(a, |s| &s.category_format), common(b, |s| &s.category_format));
    if let (Some(x), Some(y)) = formats {
        props.extend(labelled(x, y));
    }
    let (other_kind, turned) = (a.kinds != b.kinds, a.about.get("direction") != b.about.get("direction"));
    let titled = |format: &Format| -> Format {
        // A title that one side lacks is told with its words.
        let told = |path: &str| a.title.is_some() != b.title.is_some() && path.starts_with("title.");
        format.iter().filter(|(path, _)| !told(path)).map(|(k, v)| (k.clone(), v.clone())).collect()
    };
    let formats_said = [&a.about, &a.look, &b.about, &b.look].map(|f| titled(f));
    let [about_a, look_a, about_b, look_b] = &formats_said;
    let said_here = said(props, ([about_a, look_a], [about_b, look_b]), other_kind, turned, work);
    tell((Side::shape(ai, ra), Side::shape(bi, rb)), said_here);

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
        if !matches!(categories, (Some(_), Some(_))) && x.categories != y.categories {
            props.push(Property::new("categories", json!(x.categories), json!(y.categories)));
        }
        if !matches!(formats, (Some(_), Some(_))) {
            props.extend(labelled(&x.category_format, &y.category_format));
        }
        if (&x.values, &x.no_numbers) != (&y.values, &y.no_numbers) {
            props.push(Property::new("values", values(x), values(y)));
        }
        let said_here = said(props, ([&x.about, &x.look], [&y.about, &y.look]), x.kind != y.kind, false, work);
        tell((named(ai, ra, x), named(bi, rb, y)), said_here);
    }
    let (used_a, used_b) = sides(&pairs);
    for (_, s) in a.series.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyBase, Some(named(ai, ra, s)), None));
    }
    for (_, s) in b.series.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyOther, None, Some(named(bi, rb, s))));
    }
    changes
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_of_a_kind_are_in_order() {
        assert!(super::OF_A_KIND.is_sorted());
    }
}
