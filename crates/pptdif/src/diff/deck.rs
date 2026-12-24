//! What belongs to the deck rather than to a slide: its size, custom shows,
//! and macros, its sections, and the layouts, masters, and themes its
//! slides take after.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use super::objects::{arrangement_properties, geometry_json, out_of_order, points, shape_changes};
use super::values::Names;
use super::{Change, Kind, ObjectChange, Paired, Property, Status, Work, shape_ref, shape_text, shapes};
use crate::model::{
    Format, LayoutDef, LevelStyle, Levels, MasterDef, Page, Presentation, Shape, Size, Template, Theme,
};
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
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<ObjectChange> {
    let mut changes = Vec::new();
    let props = deck_properties(base, other, &work.names);
    if !props.is_empty() {
        changes.push(object(Kind::Deck, "deck".to_owned(), None, None, props));
    }
    changes.extend(section_changes(base, other, slide_pairs));
    changes.extend(template_changes(base, other, tolerance, work));
    changes
}

/// `960 x 540 pt`.
fn size_shown(size: Size) -> String {
    format!("{} x {} pt", points(size.cx), points(size.cy))
}

fn deck_properties(base: &Presentation, other: &Presentation, names: &Names<'_>) -> Vec<Property> {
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
    let masters = |deck: &Presentation| occurrence_keys(deck.masters.iter().map(|m| m.name.as_deref()));
    props.extend(order_property("masters", &masters(base), &masters(other)));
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

/// Sections pair by name, the k-th of a name with the k-th; a paired
/// section whose slides are not the same slides (through the slide
/// pairing) lists both. Ids carry the occurrence (`name#k`), so sections
/// sharing a name keep distinct ids.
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
    let pairs = same_keys(&oa, &ob);
    let mut moved = out_of_order("order", &pairs);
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
        // Another slide in the place of one is a change of the slides.
        if mine != theirs && mapped != theirs.iter().map(|j| Some(*j)).collect::<Vec<_>>() {
            let one_based = |v: &[usize]| json!(v.iter().map(|x| x + 1).collect::<Vec<_>>());
            props.push(Property::new("slides", one_based(&mine), one_based(&theirs)));
        }
        props.extend(moved.remove(&(i, j)));
        if !props.is_empty() {
            let id = format!("section:{key}:{key}");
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

/// The k-th of each name, as `name#k`: how sections and template parts
/// pair.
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

/// Both lists of keys, where what they share stands in another order.
fn order_property(name: &'static str, a: &[String], b: &[String]) -> Option<Property> {
    let pairs = same_keys(a, b);
    (!pairs.is_sorted_by_key(|p| p.1)).then(|| Property::new(name, json!(a), json!(b)))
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

/// Masters pair by name (the k-th of a name with the k-th), their layouts
/// by name within paired masters; a changed master, layout, or theme is
/// one change here, not one per slide that inherits from it.
fn template_changes(
    base: &Presentation,
    other: &Presentation,
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<ObjectChange> {
    let (ta, tb) = (&base.template, &other.template);
    let ka = occurrence_keys(ta.masters.iter().map(|m| m.name.as_deref()));
    let kb = occurrence_keys(tb.masters.iter().map(|m| m.name.as_deref()));
    let mut changes = Vec::new();
    let master_pairs = same_keys(&ka, &kb);
    for key in ka.iter().filter(|k| !kb.contains(k)) {
        changes.push(object(Kind::Master, format!("master:{key}:-"), Some(key), None, Vec::new()));
    }
    for key in kb.iter().filter(|k| !ka.contains(k)) {
        changes.push(object(Kind::Master, format!("master:-:{key}"), None, Some(key), Vec::new()));
    }
    if let Some(p) = levels_property("defaultTextStyle", &ta.default_style, &tb.default_style, &work.names) {
        changes.push(object(Kind::Master, "defaultTextStyle".to_owned(), None, None, vec![p]));
    }
    // Layouts no master lists pair among themselves, under master `-`.
    let listed = master_pairs.iter().map(|&(i, j)| (Some(i), Some(j), ka[i].as_str()));
    for (i, j, key) in listed.chain(std::iter::once((None, None, "-"))) {
        // This master's layouts, by name.
        let layouts = |t: &Template, m: Option<usize>| -> Vec<usize> {
            (0..t.layouts.len()).filter(|&l| t.layouts[l].master == m).collect()
        };
        let (la, lb) = (layouts(ta, i), layouts(tb, j));
        let lka = occurrence_keys(la.iter().map(|&l| ta.layouts[l].name.as_deref()));
        let lkb = occurrence_keys(lb.iter().map(|&l| tb.layouts[l].name.as_deref()));
        if let (Some(i), Some(j)) = (i, j) {
            let (ma, mb) = (&ta.masters[i], &tb.masters[j]);
            let mut props = master_properties(ma, mb, tolerance, work);
            props.extend(order_property("layouts", &lka, &lkb));
            if !props.is_empty() {
                changes.push(object(Kind::Master, format!("master:{key}:{key}"), Some(key), Some(key), props));
            }
            let props = theme_properties(ma.theme.as_ref(), mb.theme.as_ref(), &work.names);
            if !props.is_empty() {
                changes.push(object(Kind::Theme, format!("theme:{key}:{key}"), Some(key), Some(key), props));
            }
        }
        let id = |a: &str, b: &str| format!("layout:{key}/{a}:{key}/{b}");
        for (x, lkey) in la.iter().zip(&lka) {
            let Some(y) = lkb.iter().position(|k| k == lkey) else {
                changes.push(object(Kind::Layout, id(lkey, "-"), Some(lkey), None, Vec::new()));
                continue;
            };
            let (sa, sb): (&LayoutDef, &LayoutDef) = (&ta.layouts[*x], &tb.layouts[lb[y]]);
            let props = page_properties((&sa.shapes, &sa.page), (&sb.shapes, &sb.page), tolerance, work);
            if !props.is_empty() {
                changes.push(object(Kind::Layout, id(lkey, lkey), Some(lkey), Some(lkey), props));
            }
        }
        for lkey in lkb.iter().filter(|k| !lka.contains(k)) {
            changes.push(object(Kind::Layout, id("-", lkey), None, Some(lkey), Vec::new()));
        }
    }
    changes
}

/// Each slide's layout as template comparison names it (`master/layout`,
/// each the k-th of its name), so a slide that moves between two layouts of
/// one name is seen to move.
pub(super) fn layout_keys(deck: &Presentation) -> Vec<Option<String>> {
    let t = &deck.template;
    let masters = occurrence_keys(t.masters.iter().map(|m| m.name.as_deref()));
    let mut seen: HashMap<(Option<usize>, String), usize> = HashMap::new();
    let mut keys: HashMap<&str, String> = HashMap::new();
    for l in &t.layouts {
        let name = l.name.as_deref().unwrap_or_default().to_owned();
        let k = seen.entry((l.master, name.clone())).or_default();
        *k += 1;
        let master = l.master.and_then(|m| masters.get(m)).map_or("-", String::as_str);
        keys.insert(l.part.as_str(), format!("{master}/{name}#{k}"));
    }
    deck.slides.iter().map(|s| s.layout_part.as_deref().and_then(|p| keys.get(p).cloned())).collect()
}
