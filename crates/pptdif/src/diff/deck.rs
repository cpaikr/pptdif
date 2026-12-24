//! What isn't on one slide: the deck's sections, its layouts, masters, and
//! themes.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::{Value, json};

use super::objects::{geometry_properties, line_json, opt, points};
use super::{Kind, ObjectChange, Property, Status};
use crate::model::{Geometry, LevelStyle, Levels, MasterDef, Paragraph, Presentation, Shape, Theme};

// ---------------------------------------------------------------------------
// Sections

/// Sections pair by name, the k-th of a name with the k-th; a paired
/// section whose slides are not the same slides (through the slide
/// pairing) lists both. Ids carry the occurrence (`name#k`), so sections
/// sharing a name keep distinct ids.
pub(super) fn section_changes(
    base: &Presentation,
    other: &Presentation,
    slide_pairs: &[(usize, usize)],
) -> Vec<ObjectChange> {
    let position = |deck: &Presentation| -> HashMap<u32, usize> {
        deck.slides.iter().enumerate().map(|(i, s)| (s.id, i)).collect()
    };
    let (pa, pb) = (position(base), position(other));
    let to_other: HashMap<usize, usize> = slide_pairs.iter().copied().collect();
    let slides_of = |ids: &[u32], pos: &HashMap<u32, usize>| -> Vec<usize> {
        ids.iter().filter_map(|id| pos.get(id).copied()).collect()
    };
    let mut changes = Vec::new();
    let occurrences = |deck: &Presentation| -> Vec<String> {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        deck.sections
            .iter()
            .map(|s| {
                let k = seen.entry(s.name.as_str()).or_default();
                *k += 1;
                format!("{}#{k}", s.name)
            })
            .collect()
    };
    let (oa, ob) = (occurrences(base), occurrences(other));
    let named_b: HashMap<&str, usize> = ob.iter().enumerate().map(|(j, n)| (n.as_str(), j)).collect();
    let mut used_b = HashSet::new();
    for (s, key) in base.sections.iter().zip(&oa) {
        let Some(&j) = named_b.get(key.as_str()) else {
            changes.push(ObjectChange {
                id: format!("section:{key}:-"),
                kind: Kind::Section,
                status: Status::OnlyBase,
                base: Some(json!(s.name)),
                other: None,
                properties: Vec::new(),
            });
            continue;
        };
        used_b.insert(j);
        let t = &other.sections[j];
        let mine: Vec<usize> = slides_of(&s.slide_ids, &pa);
        let theirs: Vec<usize> = slides_of(&t.slide_ids, &pb);
        let mapped: Vec<Option<usize>> = mine.iter().map(|i| to_other.get(i).copied()).collect();
        if mapped != theirs.iter().map(|j| Some(*j)).collect::<Vec<_>>() {
            let one_based = |v: &[usize]| json!(v.iter().map(|x| x + 1).collect::<Vec<_>>());
            changes.push(ObjectChange {
                id: format!("section:{key}:{key}"),
                kind: Kind::Section,
                status: Status::Changed,
                base: Some(json!(s.name)),
                other: Some(json!(t.name)),
                properties: vec![Property { name: "slides", base: one_based(&mine), other: one_based(&theirs) }],
            });
        }
    }
    for (j, t) in other.sections.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(ObjectChange {
            id: format!("section:-:{}", ob[j]),
            kind: Kind::Section,
            status: Status::OnlyOther,
            base: None,
            other: Some(json!(t.name)),
            properties: Vec::new(),
        });
    }
    changes
}

// ---------------------------------------------------------------------------
// Layouts, masters, and themes

/// The k-th of each name, as `name#k`: how template parts pair.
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

fn levels_json(levels: &Levels, only: &[usize]) -> Value {
    json!(
        only.iter()
            .filter_map(|&n| levels.get(n).map(|l| json!({"level": n + 1, "paragraph": l.paragraph, "run": l.run})))
            .collect::<Vec<_>>()
    )
}

/// The levels two list styles differ at.
fn differing_levels(a: &Levels, b: &Levels) -> Vec<usize> {
    let empty = LevelStyle::default();
    (0..a.len().max(b.len())).filter(|&n| a.get(n).unwrap_or(&empty) != b.get(n).unwrap_or(&empty)).collect()
}

fn placeholder_json(s: &Shape) -> Value {
    let key =
        s.placeholder.as_ref().map(|p| if p.index == 0 { p.kind.clone() } else { format!("{}:{}", p.kind, p.index) });
    let g = s.geometry.map(|g| {
        json!({"x": points(g.x), "y": points(g.y), "width": points(g.cx), "height": points(g.cy),
               "rotation": g.rotation as f64 / 60_000.0, "flipH": g.flip_h, "flipV": g.flip_v})
    });
    json!({"placeholder": key, "name": s.name, "geometry": g})
}

/// Two placeholders' geometry differs beyond the tolerance (or one has
/// none).
fn moved(a: Option<&Geometry>, b: Option<&Geometry>, tolerance: i64) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => !geometry_properties(x, y, tolerance).is_empty(),
        (x, y) => x != y,
    }
}

/// Placeholders of two template parts paired by type and index (the k-th of
/// a key with the k-th, so repeated keys pair the same way whichever side
/// is the base); each pair whose geometry (beyond the tolerance), fill,
/// line, or list style differs, and each one on one side only.
// Two sides (a, b), their placeholders (x, y), and an occurrence (n).
#[allow(clippy::many_single_char_names)]
fn placeholder_properties(a: &[Shape], b: &[Shape], tolerance: i64) -> Vec<Property> {
    type Key = (String, u32);
    let of = |shapes: &[Shape]| -> (Vec<Key>, HashMap<Key, Vec<Shape>>) {
        let mut order = Vec::new();
        let mut map: HashMap<Key, Vec<Shape>> = HashMap::new();
        for s in shapes.iter().flat_map(Shape::walk) {
            let Some(p) = &s.placeholder else { continue };
            let k = (p.kind.clone(), p.index);
            if !map.contains_key(&k) {
                order.push(k.clone());
            }
            map.entry(k).or_default().push(s.clone());
        }
        (order, map)
    };
    let ((oa, ma), (ob, mb)) = (of(a), of(b));
    let none: Vec<Shape> = Vec::new();
    let mut props = Vec::new();
    for k in oa.iter().chain(ob.iter().filter(|k| !ma.contains_key(*k))) {
        let (xs, ys) = (ma.get(k).unwrap_or(&none), mb.get(k).unwrap_or(&none));
        for n in 0..xs.len().max(ys.len()) {
            match (xs.get(n), ys.get(n)) {
                (Some(x), Some(y)) => {
                    let styles = |s: &Shape| s.list_style.clone().unwrap_or_default();
                    let levels = differing_levels(&styles(x), &styles(y));
                    // A line drawn on neither side still counts here: a slide
                    // that writes only a colour takes its width.
                    let (fill, line) = (x.fill != y.fill, x.line != y.line);
                    if moved(x.geometry.as_ref(), y.geometry.as_ref(), tolerance) || fill || line || !levels.is_empty()
                    {
                        let with = |s: &Shape| {
                            let mut v = placeholder_json(s);
                            v["style"] = levels_json(&styles(s), &levels);
                            if fill {
                                v["fill"] = opt(s.fill.as_deref());
                            }
                            if line {
                                v["line"] = line_json(s.line.as_ref());
                            }
                            v
                        };
                        props.push(Property { name: "placeholder", base: with(x), other: with(y) });
                    }
                }
                (Some(x), None) => {
                    props.push(Property { name: "placeholder", base: placeholder_json(x), other: Value::Null });
                }
                (None, Some(y)) => {
                    props.push(Property { name: "placeholder", base: Value::Null, other: placeholder_json(y) });
                }
                (None, None) => {}
            }
        }
    }
    props
}

fn theme_properties(a: Option<&Theme>, b: Option<&Theme>) -> Vec<Property> {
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
            props.push(Property { name, base: opt(x.as_deref()), other: opt(y.as_deref()) });
        }
    }
    for slot in crate::model::THEME_COLORS {
        let (x, y) = (a.colors.get(slot), b.colors.get(slot));
        if x != y {
            props.push(Property { name: slot, base: opt(x.map(String::as_str)), other: opt(y.map(String::as_str)) });
        }
    }
    props
}

fn object(
    kind: Kind,
    status: Status,
    id: String,
    base: Option<&str>,
    other: Option<&str>,
    properties: Vec<Property>,
) -> ObjectChange {
    ObjectChange { id, kind, status, base: base.map(|s| json!(s)), other: other.map(|s| json!(s)), properties }
}

/// A template part's shapes other than placeholders (a logo, a band), as a
/// fingerprint of what they show and a count: they show on every slide.
/// Relationship ids and part names are left out, so a picture re-saved
/// under another name with the same bytes is the same.
fn decoration(shapes: &[Shape]) -> (u64, usize) {
    let mut seen = String::new();
    let mut count = 0;
    for s in shapes.iter().filter(|s| s.placeholder.is_none()).flat_map(Shape::walk) {
        count += 1;
        let text: Vec<String> = s.text.iter().flatten().map(Paragraph::compared).collect();
        let _ = write!(
            seen,
            "{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?};",
            s.kind,
            s.name,
            s.geometry,
            s.outline,
            s.fill,
            s.line,
            s.style,
            text,
            s.image.as_ref().map(|i| (i.hash, i.crop.clone())),
            s.table,
            s.chart.as_ref().map(|c| &c.data)
        );
    }
    (super::hash(&seen), count)
}

fn decoration_property(a: &[Shape], b: &[Shape]) -> Option<Property> {
    let (da, db) = (decoration(a), decoration(b));
    (da.0 != db.0).then(|| Property { name: "shapes", base: json!(da.1), other: json!(db.1) })
}

fn master_properties(a: &MasterDef, b: &MasterDef, tolerance: i64) -> Vec<Property> {
    let mut props = placeholder_properties(&a.shapes, &b.shapes, tolerance);
    props.extend(decoration_property(&a.shapes, &b.shapes));
    for (name, x, y) in [
        ("titleStyle", &a.title_style, &b.title_style),
        ("bodyStyle", &a.body_style, &b.body_style),
        ("otherStyle", &a.other_style, &b.other_style),
    ] {
        let levels = differing_levels(x, y);
        if !levels.is_empty() {
            props.push(Property { name, base: levels_json(x, &levels), other: levels_json(y, &levels) });
        }
    }
    props
}

/// Masters pair by name (the k-th of a name with the k-th), their layouts
/// by name within paired masters; a changed master, layout, or theme is
/// one change here, not one per slide that inherits from it.
pub(super) fn template_changes(base: &Presentation, other: &Presentation, tolerance: i64) -> Vec<ObjectChange> {
    let (ta, tb) = (&base.template, &other.template);
    let ka = occurrence_keys(ta.masters.iter().map(|m| m.name.as_deref()));
    let kb = occurrence_keys(tb.masters.iter().map(|m| m.name.as_deref()));
    let mut changes = Vec::new();
    let mut master_pairs: Vec<(usize, usize)> = Vec::new();
    for (i, key) in ka.iter().enumerate() {
        match kb.iter().position(|k| k == key) {
            Some(j) => master_pairs.push((i, j)),
            None => changes.push(object(
                Kind::Master,
                Status::OnlyBase,
                format!("master:{key}:-"),
                Some(key),
                None,
                Vec::new(),
            )),
        }
    }
    for (j, key) in kb.iter().enumerate() {
        if !master_pairs.iter().any(|p| p.1 == j) {
            changes.push(object(
                Kind::Master,
                Status::OnlyOther,
                format!("master:-:{key}"),
                None,
                Some(key),
                Vec::new(),
            ));
        }
    }
    let levels = differing_levels(&ta.default_style, &tb.default_style);
    if !levels.is_empty() {
        let p = Property {
            name: "defaultTextStyle",
            base: levels_json(&ta.default_style, &levels),
            other: levels_json(&tb.default_style, &levels),
        };
        changes.push(object(Kind::Master, Status::Changed, "defaultTextStyle".to_owned(), None, None, vec![p]));
    }
    // Layouts no master lists pair among themselves, under master `-`.
    let pairs: Vec<(Option<usize>, Option<usize>, String)> = master_pairs
        .iter()
        .map(|&(i, j)| (Some(i), Some(j), ka[i].clone()))
        .chain(std::iter::once((None, None, "-".to_owned())))
        .collect();
    for (mi, mj, key) in &pairs {
        let (i, j) = (*mi, *mj);
        if let (Some(i), Some(j)) = (i, j) {
            let (ma, mb) = (&ta.masters[i], &tb.masters[j]);
            let props = master_properties(ma, mb, tolerance);
            if !props.is_empty() {
                changes.push(object(
                    Kind::Master,
                    Status::Changed,
                    format!("master:{key}:{key}"),
                    Some(key),
                    Some(key),
                    props,
                ));
            }
            let props = theme_properties(ma.theme.as_ref(), mb.theme.as_ref());
            if !props.is_empty() {
                changes.push(object(
                    Kind::Theme,
                    Status::Changed,
                    format!("theme:{key}:{key}"),
                    Some(key),
                    Some(key),
                    props,
                ));
            }
        }
        // This master's layouts, by name.
        let layouts = |t: &crate::model::Template, m: Option<usize>| -> Vec<usize> {
            (0..t.layouts.len()).filter(|&l| t.layouts[l].master == m).collect()
        };
        let (la, lb) = (layouts(ta, i), layouts(tb, j));
        let lka = occurrence_keys(la.iter().map(|&l| ta.layouts[l].name.as_deref()));
        let lkb = occurrence_keys(lb.iter().map(|&l| tb.layouts[l].name.as_deref()));
        for (x, lkey) in la.iter().zip(&lka) {
            let id = |a: &str, b: &str| format!("layout:{key}/{a}:{key}/{b}");
            match lkb.iter().position(|k| k == lkey) {
                Some(y) => {
                    let (sa, sb) = (&ta.layouts[*x].shapes, &tb.layouts[lb[y]].shapes);
                    let mut props = placeholder_properties(sa, sb, tolerance);
                    props.extend(decoration_property(sa, sb));
                    if !props.is_empty() {
                        changes.push(object(
                            Kind::Layout,
                            Status::Changed,
                            id(lkey, lkey),
                            Some(lkey),
                            Some(lkey),
                            props,
                        ));
                    }
                }
                None => {
                    changes.push(object(Kind::Layout, Status::OnlyBase, id(lkey, "-"), Some(lkey), None, Vec::new()));
                }
            }
        }
        for lkey in lkb.iter().filter(|k| !lka.contains(k)) {
            changes.push(object(
                Kind::Layout,
                Status::OnlyOther,
                format!("layout:{key}/-:{key}/{lkey}"),
                None,
                Some(lkey),
                Vec::new(),
            ));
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
