//! What belongs to the deck rather than to a slide: its size, custom shows,
//! and macros, its sections, and the layouts, masters, and themes its
//! slides take after.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::objects::{arrangement_properties, geometry_json, out_of_order, points, shape_changes};
use super::templates::{Templates, first_choices, order_property};
use super::values::Names;
use super::{Change, Kind, ObjectChange, Paired, Property, Status, Work, shape_ref, shape_text, shapes};
use crate::model::{Format, LayoutDef, LevelStyle, Levels, MasterDef, Page, Presentation, Shape, Size, Theme};
use crate::node::Hash;
use crate::place::Placed;

fn object(kind: Kind, id: String, base: Option<&str>, other: Option<&str>, properties: Vec<Property>) -> ObjectChange {
    let status = match (base, other) {
        (Some(_), None) => Status::OnlyBase,
        (None, Some(_)) => Status::OnlyOther,
        _ => Status::Changed,
    };
    ObjectChange { id, kind, status, base: base.map(Value::from), other: other.map(Value::from), properties }
}

/// Every change to the deck itself.
pub(super) fn changes(
    base: &Presentation,
    other: &Presentation,
    slide_pairs: &[(usize, usize)],
    templates: &Templates,
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<ObjectChange> {
    let mut changes = Vec::new();
    let props = deck_properties(base, other, templates, &work.names);
    if !props.is_empty() {
        changes.push(object(Kind::Deck, "deck".to_owned(), None, None, props));
    }
    changes.extend(section_changes(base, other, slide_pairs));
    changes.extend(template_changes(base, other, templates, tolerance, work));
    changes
}

/// `960 x 540 pt`.
fn size_shown(size: Size) -> String {
    format!("{} x {} pt", points(size.cx), points(size.cy))
}

fn deck_properties(
    base: &Presentation,
    other: &Presentation,
    templates: &Templates,
    names: &Names<'_>,
) -> Vec<Property> {
    let mut props = Vec::new();
    if base.format != other.format {
        props.push(Property::new("format", json!(base.format), json!(other.format)));
    }
    if base.slide_size != other.slide_size {
        let (x, y) = (base.slide_size.map(size_shown), other.slide_size.map(size_shown));
        let exact = |s: Option<Size>| s.map(|s| format!("{} x {} EMU", s.cx, s.cy));
        props.push(if x == y {
            Property::new("slideSize", exact(base.slide_size), exact(other.slide_size))
        } else {
            Property::new("slideSize", x, y)
        });
    }
    props.extend(names.differences(&base.properties, &other.properties));
    let shown = [(0, base), (1, other)].map(|(side, deck)| {
        let masters = templates.master_names[side].iter().zip(&deck.template.masters);
        masters.map(|(name, m)| (name.as_str(), m.creation_id.as_deref())).collect()
    });
    props.extend(order_property("masters", &templates.masters, &shown));
    // The styles that tables on both sides use. A style on one side only
    // came with its table, or PowerPoint kept it from one that is gone.
    let used = |deck: &Presentation| -> HashSet<String> {
        let shapes = deck.slides.iter().flat_map(|s| &s.shapes);
        let shapes = shapes.chain(deck.template.layouts.iter().flat_map(|l| &l.shapes));
        let shapes = shapes.chain(deck.template.masters.iter().flat_map(|m| &m.shapes));
        shapes.flat_map(Shape::walk).filter_map(|s| s.table.as_ref()?.style.clone()).collect()
    };
    let (ua, ub) = (used(base), used(other));
    for (id, x) in base.table_styles.iter().filter(|(id, _)| ua.contains(*id) && ub.contains(*id)) {
        let Some(y) = other.table_styles.get(id) else { continue };
        props.extend(names.differences(&x.look, &y.look).into_iter().map(|p| Property {
            name: format!("tableStyles.{}.{}", x.name.clone().min(y.name.clone()), p.name).into(),
            ..p
        }));
    }
    props
}

// ---------------------------------------------------------------------------
// Sections

/// Sections pair by name, the k-th of a name with the k-th. One left without
/// its name was renamed if it shares half of its slides or more with one left
/// on the other side, and more than with any other. A paired section whose
/// slides are not the same slides (through the slide pairing) lists both. Ids
/// carry the occurrence (`name#k`), so sections sharing a name keep distinct
/// ids.
fn section_changes(base: &Presentation, other: &Presentation, slide_pairs: &[(usize, usize)]) -> Vec<ObjectChange> {
    let position = |deck: &Presentation| -> HashMap<u32, usize> {
        deck.slides.iter().enumerate().map(|(i, s)| (s.id, i)).collect()
    };
    let (pa, pb) = (position(base), position(other));
    let to_other: HashMap<usize, usize> = slide_pairs.iter().copied().collect();
    let slides_of = |ids: &[u32], pos: &HashMap<u32, usize>| -> Vec<usize> {
        ids.iter().filter_map(|id| pos.get(id).copied()).collect()
    };
    let mut changes = Vec::new();
    let keys = |deck: &Presentation| occurrence_keys(deck.sections.iter().map(|s| Some(s.name.as_str())));
    let (oa, ob) = (keys(base), keys(other));
    let mut pairs = same_keys(&oa, &ob);
    let sections = |deck: &Presentation, pos: &HashMap<u32, usize>, paired: HashSet<usize>| -> HashMap<usize, usize> {
        let left = deck.sections.iter().enumerate().filter(|(k, _)| !paired.contains(k));
        left.flat_map(|(k, s)| slides_of(&s.slide_ids, pos).into_iter().map(move |i| (i, k))).collect()
    };
    let left = [
        sections(base, &pa, pairs.iter().map(|p| p.0).collect()),
        sections(other, &pb, pairs.iter().map(|p| p.1).collect()),
    ];
    let shared = slide_pairs.iter().filter_map(|(i, j)| Some((*left[0].get(i)?, *left[1].get(j)?)));
    pairs.extend(first_choices(shared).into_iter().filter_map(|((i, j), n)| {
        let most = base.sections[i].slide_ids.len().max(other.sections[j].slide_ids.len());
        (2 * n >= most).then_some((i, j))
    }));
    pairs.sort_unstable();
    // Which of two that changed places moved depends on the side it is seen
    // from, so that is a fixed one.
    let mut moved = if oa <= ob {
        out_of_order("order", &pairs)
    } else {
        let mut turned: Vec<(usize, usize)> = pairs.iter().map(|&(i, j)| (j, i)).collect();
        turned.sort_unstable();
        let moved = out_of_order("order", &turned).into_iter();
        moved.map(|((j, i), p)| ((i, j), Property { name: p.name, base: p.other, other: p.base })).collect()
    };
    let paired: HashMap<usize, usize> = pairs.iter().copied().collect();
    for (i, (s, key)) in base.sections.iter().zip(&oa).enumerate() {
        let Some(&j) = paired.get(&i) else {
            changes.push(object(Kind::Section, format!("section:{key}:-"), Some(&s.name), None, Vec::new()));
            continue;
        };
        let t = &other.sections[j];
        let (mine, theirs) = (slides_of(&s.slide_ids, &pa), slides_of(&t.slide_ids, &pb));
        let mapped: Vec<Option<usize>> = mine.iter().map(|i| to_other.get(i).copied()).collect();
        let mut props = Vec::new();
        if s.name != t.name {
            props.push(Property::new("name", s.name.as_str(), t.name.as_str()));
        }
        // Another slide in the place of one is a change of the slides.
        if mine != theirs && mapped != theirs.iter().map(|j| Some(*j)).collect::<Vec<_>>() {
            let one_based = |v: &[usize]| json!(v.iter().map(|x| x + 1).collect::<Vec<_>>());
            props.push(Property::new("slides", one_based(&mine), one_based(&theirs)));
        }
        props.extend(moved.remove(&(i, j)));
        if !props.is_empty() {
            let id = format!("section:{key}:{}", ob[j]);
            changes.push(object(Kind::Section, id, Some(&s.name), Some(&t.name), props));
        }
    }
    let paired_b: HashSet<usize> = pairs.iter().map(|p| p.1).collect();
    for (j, t) in other.sections.iter().enumerate().filter(|(j, _)| !paired_b.contains(j)) {
        changes.push(object(Kind::Section, format!("section:-:{}", ob[j]), None, Some(&t.name), Vec::new()));
    }
    changes
}

// ---------------------------------------------------------------------------
// Layouts, masters, and themes

/// The k-th of each name, as `name#k`.
fn occurrence_keys<'a>(names: impl Iterator<Item = Option<&'a str>>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    names
        .map(|n| {
            let n = n.unwrap_or_default().to_owned();
            let k = seen.entry(n.clone()).or_default();
            *k += 1;
            format!("{n}#{k}")
        })
        .collect()
}

/// The indices of each key both lists have, in the first one's order.
fn same_keys(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let at: HashMap<&str, usize> = b.iter().enumerate().map(|(j, k)| (k.as_str(), j)).collect();
    a.iter().enumerate().filter_map(|(i, k)| Some((i, *at.get(k.as_str())?))).collect()
}

/// These levels of one side's list style.
fn levels_json(levels: &Levels, only: &[usize], names: &Names<'_>, side: usize, detail: usize) -> Value {
    let shown = |format: &Format| -> Map<String, Value> {
        format.iter().map(|(k, v)| (k.to_string(), names.shown(side, v, detail).into())).collect()
    };
    let one = |&n: &usize| {
        let level = levels.get(n)?;
        Some(json!({"level": n + 1, "paragraph": shown(&level.paragraph), "run": shown(&level.run)}))
    };
    only.iter().filter_map(one).collect()
}

/// The levels two list styles differ at.
fn differing_levels(a: &Levels, b: &Levels) -> Vec<usize> {
    let empty = LevelStyle::default();
    (0..a.len().max(b.len())).filter(|&n| a.get(n).unwrap_or(&empty) != b.get(n).unwrap_or(&empty)).collect()
}

/// A list style's differing levels as one property.
fn levels_property(name: &'static str, a: &Levels, b: &Levels, names: &Names<'_>) -> Option<Property> {
    let levels = differing_levels(a, b);
    Names::told_apart(name.into(), |side, detail| levels_json([a, b][side], &levels, names, side, detail))
}

/// Which shape of a layout or master an entry is about, and where it is.
fn shape_json(s: &Shape) -> Map<String, Value> {
    let mut entry = Map::new();
    if s.placeholder.is_some() {
        entry.insert("placeholder".to_owned(), json!(shape_ref(s, 0).placeholder));
    }
    entry.insert("name".to_owned(), json!(s.name));
    entry.insert("geometry".to_owned(), json!(s.geometry.map(geometry_json)));
    entry
}

/// What an entry has as its `geometry`, which says it where it differs.
const PLACE: [&str; 8] = ["geometry", "x", "y", "width", "height", "rotation", "flipH", "flipV"];

/// What two paired shapes of a layout or master differ in, as one property
/// that holds both sides of each difference. What differs inside a shape
/// (a paragraph, a table's cell) is in its `content`.
fn shape_property(
    x: &Shape,
    y: &Shape,
    arranged: Vec<Property>,
    tolerance: i64,
    work: &mut Work<'_>,
) -> Option<Property> {
    let (rx, ry) = (shape_ref(x, 0), shape_ref(y, 0));
    let none = Levels::new();
    let styles = [x, y].map(|s| s.list_style.as_ref().unwrap_or(&none));
    let levels = differing_levels(styles[0], styles[1]);
    let changes = shape_changes(x, (0, &rx), y, (0, &ry), arranged, tolerance, work);
    if changes.is_empty() && levels.is_empty() {
        return None;
    }
    let mut entries = [shape_json(x), shape_json(y)];
    let written = levels_property("style", styles[0], styles[1], &work.names);
    if let Some(Property { base, other, .. }) = written {
        let name = if x.placeholder.is_some() { "style" } else { "listStyle" };
        for (entry, style) in entries.iter_mut().zip([base, other]) {
            entry.insert(name.to_owned(), style);
        }
    } else if x.placeholder.is_some() {
        for entry in &mut entries {
            entry.insert("style".to_owned(), Value::Array(Vec::new()));
        }
    }
    let same_place = entries[0]["geometry"] == entries[1]["geometry"];
    let mut content: [Vec<Value>; 2] = [Vec::new(), Vec::new()];
    for change in changes {
        let Change { kind, status, base, other, properties, .. } = change;
        let inside = status != Status::Changed
            || base.as_ref().is_some_and(|s| s.paragraph.is_some() || s.row.is_some() || s.text.is_some());
        if inside {
            for (n, side) in [base, other].into_iter().enumerate() {
                let Some(side) = side else { continue };
                let mut item = Map::new();
                item.insert("kind".to_owned(), json!(kind));
                for (name, value) in [("paragraph", side.paragraph), ("row", side.row), ("column", side.column)] {
                    if let Some(value) = value {
                        item.insert(name.to_owned(), json!(value));
                    }
                }
                item.insert("text".to_owned(), json!(side.text));
                for p in &properties {
                    item.insert(p.name.to_string(), if n == 0 { p.base.clone() } else { p.other.clone() });
                }
                content[n].push(Value::Object(item));
            }
            continue;
        }
        for p in properties.into_iter().filter(|p| same_place || !PLACE.contains(&p.name.as_ref())) {
            entries[0].insert(p.name.to_string(), p.base);
            entries[1].insert(p.name.to_string(), p.other);
        }
    }
    if content.iter().any(|c| !c.is_empty()) {
        for (entry, content) in entries.iter_mut().zip(content) {
            entry.insert("content".to_owned(), Value::Array(content));
        }
    }
    let [base, other] = entries;
    Some(Property::new(entry_name(x), base, other))
}

const fn entry_name(shape: &Shape) -> &'static str {
    if shape.placeholder.is_some() { "placeholder" } else { "shape" }
}

/// What two layouts or two masters differ in: their shapes, and what they
/// say besides them. Placeholders pair by type and index (the k-th of a key
/// with the k-th, so repeated keys pair the same way whichever side is the
/// base), other shapes as on a slide.
fn page_properties(
    (a, page_a): (&[Shape], &Page),
    (b, page_b): (&[Shape], &Page),
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<Property> {
    // A fixed orientation, as for slides.
    let content = |shapes: &[Shape]| {
        let mut hash = Hash::new();
        let _ = write!(hash, "{shapes:?}");
        hash.finish()
    };
    if a != b && content(a) > content(b) {
        work.names.flip();
        let props = page_properties_oriented((b, page_b), (a, page_a), tolerance, work);
        work.names.flip();
        return props.into_iter().map(|p| Property { name: p.name, base: p.other, other: p.base }).collect();
    }
    page_properties_oriented((a, page_a), (b, page_b), tolerance, work)
}

fn page_properties_oriented(
    (a, page_a): (&[Shape], &Page),
    (b, page_b): (&[Shape], &Page),
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<Property> {
    (work.inherited, work.template) = (false, true);
    let mut paired = Paired::new(a, b);
    let [la, lb] = &paired.leaves;
    let placeholders = |side: &[&Shape]| -> Vec<(usize, String)> {
        let own = side.iter().enumerate().filter(|(_, s)| s.placeholder.is_some());
        let own: Vec<(usize, Option<String>)> = own.map(|(i, s)| (i, super::placeholder_key(s))).collect();
        let keys = occurrence_keys(own.iter().map(|(_, k)| k.as_deref()));
        own.into_iter().map(|(i, _)| i).zip(keys).collect()
    };
    let (ka, kb) = (placeholders(la), placeholders(lb));
    let at: HashMap<&str, usize> = kb.iter().map(|(j, k)| (k.as_str(), *j)).collect();
    let mut pairs: Vec<(usize, usize)> = ka.iter().filter_map(|(i, k)| Some((*i, *at.get(k.as_str())?))).collect();
    let others =
        |side: &[&Shape]| -> Vec<usize> { (0..side.len()).filter(|&i| side[i].placeholder.is_none()).collect() };
    let (oa, ob) = (others(la), others(lb));
    let (sa, sb): (Vec<&Shape>, Vec<&Shape>) =
        (oa.iter().map(|&i| la[i]).collect(), ob.iter().map(|&j| lb[j]).collect());
    let (qa, qb): (Vec<Option<Placed>>, Vec<Option<Placed>>) =
        (oa.iter().map(|&i| paired.places[0][i]).collect(), ob.iter().map(|&j| paired.places[1][j]).collect());
    let (free, _) = shapes::pair([&sa, &sb], [&qa, &qb], work);
    pairs.extend(free.into_iter().map(|(i, j)| (oa[i], ob[j])));
    pairs.sort_unstable();
    paired.pairs = pairs;
    paired.group_pairs = shapes::pair_groups(&paired);
    paired.name_shapes(&mut work.names);

    let mut props = work.names.page_differences(page_a, page_b);
    let arranged = arrangement_properties(&paired);
    for (shapes, pairs, mut arranged) in
        [(&paired.leaves, &paired.pairs, arranged), (&paired.groups, &paired.group_pairs, HashMap::new())]
    {
        for &(i, j) in pairs {
            let arranged = arranged.remove(&(i, j)).unwrap_or_default();
            props.extend(shape_property(shapes[0][i], shapes[1][j], arranged, tolerance, work));
        }
        let (pa, pb): (HashSet<usize>, HashSet<usize>) =
            (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect());
        let one = |s: &Shape| {
            let mut entry = shape_json(s);
            entry.extend(shape_text(s).map(|text| ("text".to_owned(), Value::from(text))));
            Value::Object(entry)
        };
        let only_a = shapes[0].iter().enumerate().filter(|(i, _)| !pa.contains(i));
        props.extend(only_a.map(|(_, s)| Property::new(entry_name(s), one(s), Value::Null)));
        let only_b = shapes[1].iter().enumerate().filter(|(j, _)| !pb.contains(j));
        props.extend(only_b.map(|(_, s)| Property::new(entry_name(s), Value::Null, one(s))));
    }
    let count = |shapes: &[Shape]| shapes.iter().flat_map(Shape::walk).filter(|s| s.placeholder.is_none()).count();
    let (na, nb) = (count(a), count(b));
    if na != nb {
        props.push(Property::new("shapes", na, nb));
    }
    work.template = false;
    props
}

fn theme_properties(a: Option<&Theme>, b: Option<&Theme>, names: &Names<'_>) -> Vec<Property> {
    let empty = Theme::default();
    let (a, b) = (a.unwrap_or(&empty), b.unwrap_or(&empty));
    let mut props = Vec::new();
    for (name, x, y) in [
        ("name", &a.name, &b.name),
        ("majorFont", &a.major, &b.major),
        ("minorFont", &a.minor, &b.minor),
        ("majorFontEastAsian", &a.major_east_asian, &b.major_east_asian),
        ("minorFontEastAsian", &a.minor_east_asian, &b.minor_east_asian),
        ("majorFontComplex", &a.major_complex, &b.major_complex),
        ("minorFontComplex", &a.minor_complex, &b.minor_complex),
    ] {
        if x != y {
            props.push(Property::new(name, x.as_deref(), y.as_deref()));
        }
    }
    for slot in crate::model::THEME_COLORS {
        let (x, y) = (a.colors.get(slot), b.colors.get(slot));
        if x != y {
            props.push(Property::new(slot, x.map(String::as_str), y.map(String::as_str)));
        }
    }
    props.extend(names.differences(&a.styles, &b.styles));
    props
}

fn master_properties(a: &MasterDef, b: &MasterDef, tolerance: i64, work: &mut Work<'_>) -> Vec<Property> {
    let mut props = page_properties((&a.shapes, &a.page), (&b.shapes, &b.page), tolerance, work);
    for (name, x, y) in [
        ("titleStyle", &a.title_style, &b.title_style),
        ("bodyStyle", &a.body_style, &b.body_style),
        ("otherStyle", &a.other_style, &b.other_style),
    ] {
        props.extend(levels_property(name, x, y, &work.names));
    }
    props
}

/// A changed master, layout, or theme is one change here, not one per slide
/// that inherits from it.
fn template_changes(
    base: &Presentation,
    other: &Presentation,
    templates: &Templates,
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<ObjectChange> {
    let (ta, tb) = (&base.template, &other.template);
    let [ka, kb] = &templates.master_names;
    let [lka, lkb] = &templates.layout_names;
    let mut changes = Vec::new();
    let paired: [HashSet<usize>; 2] =
        [templates.masters.iter().map(|p| p.0).collect(), templates.masters.iter().map(|p| p.1).collect()];
    for (_, key) in ka.iter().enumerate().filter(|(i, _)| !paired[0].contains(i)) {
        changes.push(object(Kind::Master, format!("master:{key}:-"), Some(key), None, Vec::new()));
    }
    for (_, key) in kb.iter().enumerate().filter(|(j, _)| !paired[1].contains(j)) {
        changes.push(object(Kind::Master, format!("master:-:{key}"), None, Some(key), Vec::new()));
    }
    if let Some(p) = levels_property("defaultTextStyle", &ta.default_style, &tb.default_style, &work.names) {
        changes.push(object(Kind::Master, "defaultTextStyle".to_owned(), None, None, vec![p]));
    }
    let renamed = |a: &Option<Arc<str>>, b: &Option<Arc<str>>| {
        (a != b).then(|| Property::new("name", a.as_deref(), b.as_deref()))
    };
    let of = [ta, tb].map(|t| {
        let mut of: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
        t.layouts.iter().enumerate().for_each(|(l, layout)| of.entry(layout.master).or_default().push(l));
        of
    });
    let to: HashMap<usize, usize> = templates.layouts.iter().copied().collect();
    let to_base: HashMap<usize, usize> = templates.layouts.iter().map(|&(x, y)| (y, x)).collect();
    // Layouts no master lists come last, under master `-`.
    let listed = templates.masters.iter().map(|&(i, j)| (Some(i), Some(j), ka[i].as_str(), kb[j].as_str()));
    for (i, j, key_a, key_b) in listed.chain(std::iter::once((None, None, "-", "-"))) {
        let (la, lb) = (of[0].get(&i).map_or(&[][..], Vec::as_slice), of[1].get(&j).map_or(&[][..], Vec::as_slice));
        if let (Some(i), Some(j)) = (i, j) {
            let (ma, mb) = (&ta.masters[i], &tb.masters[j]);
            let mut props: Vec<Property> = renamed(&ma.name, &mb.name).into_iter().collect();
            props.extend(master_properties(ma, mb, tolerance, work));
            let pairs: Vec<(usize, usize)> = la.iter().filter_map(|x| Some((*x, *to.get(x)?))).collect();
            let shown = [(lka, ta, la), (lkb, tb, lb)].map(|(names, t, own)| {
                own.iter().map(|&l| (names[l].as_str(), t.layouts[l].creation_id.as_deref())).collect()
            });
            props.extend(order_property("layouts", &pairs, &shown));
            if !props.is_empty() {
                changes.push(object(Kind::Master, format!("master:{key_a}:{key_b}"), Some(key_a), Some(key_b), props));
            }
            let props = theme_properties(ma.theme.as_ref(), mb.theme.as_ref(), &work.names);
            if !props.is_empty() {
                changes.push(object(Kind::Theme, format!("theme:{key_a}:{key_b}"), Some(key_a), Some(key_b), props));
            }
        }
        let id = |a: &str, b: &str| format!("layout:{key_a}/{a}:{key_b}/{b}");
        for &x in la {
            let name = &lka[x];
            let Some(&y) = to.get(&x) else {
                changes.push(object(Kind::Layout, id(name, "-"), Some(name), None, Vec::new()));
                continue;
            };
            let (sa, sb): (&LayoutDef, &LayoutDef) = (&ta.layouts[x], &tb.layouts[y]);
            let mut props: Vec<Property> = renamed(&sa.name, &sb.name).into_iter().collect();
            props.extend(page_properties((&sa.shapes, &sa.page), (&sb.shapes, &sb.page), tolerance, work));
            if !props.is_empty() {
                changes.push(object(Kind::Layout, id(name, &lkb[y]), Some(name), Some(&lkb[y]), props));
            }
        }
        for name in lb.iter().filter(|y| !to_base.contains_key(y)).map(|&y| &lkb[y]) {
            changes.push(object(Kind::Layout, id("-", name), None, Some(name), Vec::new()));
        }
    }
    changes
}
