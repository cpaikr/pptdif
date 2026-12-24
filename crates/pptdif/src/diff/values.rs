//! Properties compared by what they mean and shown so that a person sees
//! the difference: a slide or shape that a value names is the same where
//! the two are a pair, whatever its number, an element that one side lacks
//! is one property, and no property says the same on both sides.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Bound;

use serde_json::Value;

use super::{Property, fingerprint, title_of};
use crate::model::{Animation, Format, Key, Page, Presentation, Shape};
use crate::node::{Reference, is_mark, short};

/// A shape as the values of its slide name it.
struct Named {
    /// The same for the two shapes of a pair.
    key: String,
    name: String,
    /// Its place among the slide's shapes, from 1.
    place: usize,
}

/// What tells a slide apart from others.
#[derive(Clone)]
struct Described {
    title: Option<String>,
    fingerprint: u64,
}

/// What the numbers in values stand for on each side. The sides are in the
/// orientation the comparison runs in.
pub(super) struct Names<'a> {
    decks: [&'a Presentation; 2],
    /// A key for each slide, the same for the two slides of a pair.
    slides: [Vec<String>; 2],
    /// The slides once something asks for them. A slide may have a link to
    /// one on every line.
    described: [Vec<OnceCell<Described>>; 2],
    /// The shapes of the slides being compared, by id.
    shapes: [HashMap<u32, Named>; 2],
}

impl<'a> Names<'a> {
    pub(super) fn new(base: &'a Presentation, other: &'a Presentation, pairs: &[(usize, usize)]) -> Self {
        let own = |deck: &Presentation, side: &str| (0..deck.slides.len()).map(|n| format!("{side} {n}")).collect();
        let mut slides: [Vec<String>; 2] = [own(base, "base"), own(other, "other")];
        for &(i, j) in pairs {
            let [first, second] = &mut slides;
            second[j].clone_from(&first[i]);
        }
        let described = [base, other].map(|deck| vec![OnceCell::new(); deck.slides.len()]);
        Self { decks: [base, other], slides, described, shapes: [HashMap::new(), HashMap::new()] }
    }

    /// Turns the sides round, for a comparison that runs the other way.
    pub(super) fn flip(&mut self) {
        self.decks.swap(0, 1);
        self.slides.swap(0, 1);
        self.described.swap(0, 1);
        self.shapes.swap(0, 1);
    }

    /// The shapes that values name from here on, with those paired among
    /// them.
    pub(super) fn set_shapes(&mut self, a: &[&Shape], b: &[&Shape], pairs: &[(usize, usize)]) {
        let paired: HashMap<usize, usize> = pairs.iter().map(|&(i, j)| (j, i)).collect();
        let named = |shapes: &[&Shape], key: &dyn Fn(usize) -> String| {
            let mut out = HashMap::new();
            for (n, shape) in shapes.iter().enumerate() {
                let Some(id) = shape.id else { continue };
                let name = if shape.name.is_empty() { format!("shape {id}") } else { shape.name.clone() };
                out.entry(id).or_insert(Named { key: key(n), name, place: n + 1 });
            }
            out
        };
        self.shapes = [
            named(a, &|i| format!("first {i}")),
            named(b, &|j| paired.get(&j).map_or_else(|| format!("second {j}"), |i| format!("first {i}"))),
        ];
    }

    /// `value` with a key in place of each reference.
    fn key(&self, side: usize, value: &str) -> String {
        Reference::resolve(value, |r| match r {
            Reference::Slide(n) => self.slides[side].get(n.wrapping_sub(1)).cloned().unwrap_or_else(|| r.written()),
            Reference::Shape(id) => self.shapes[side].get(&id).map_or_else(|| r.written(), |s| s.key.clone()),
            Reference::There | Reference::Empty => r.written(),
        })
    }

    /// `value` as a person reads it, with more about what it names the higher
    /// `detail` is.
    pub(super) fn shown(&self, side: usize, value: &str, detail: usize) -> String {
        Reference::resolve(value, |r| match r {
            Reference::Slide(n) => {
                let mut out = format!("slide {n}");
                if let Some(slide) = self.decks[side].slides.get(n.wrapping_sub(1)).filter(|_| detail > 0) {
                    let described = self.described[side][n - 1]
                        .get_or_init(|| Described { title: title_of(slide), fingerprint: fingerprint(slide) });
                    out.extend(described.title.iter().map(|title| format!(" \"{title}\"")));
                    if detail > 1 {
                        let _ = write!(out, " ({})", short(described.fingerprint));
                    }
                }
                out
            }
            Reference::Shape(id) => match self.shapes[side].get(&id) {
                Some(shape) if detail > 0 => format!("{} (#{})", shape.name, shape.place),
                Some(shape) => shape.name.clone(),
                None => format!("shape {id}"),
            },
            Reference::There if detail > 0 => "1 (without a value)".to_owned(),
            Reference::There => "1".to_owned(),
            Reference::Empty if detail > 0 => "none (an empty list)".to_owned(),
            Reference::Empty => "none".to_owned(),
        })
    }

    pub(super) fn same(&self, a: &str, b: &str) -> bool {
        if a.contains('\0') || b.contains('\0') { self.key(0, a) == self.key(1, b) } else { a == b }
    }

    /// The property, unless both sides mean the same by it. What two values
    /// name may have one name on both sides: then it says which it is.
    /// Nothing is said where even that is alike, which leaves two shapes of
    /// one name in one place that are no pair: they are listed themselves.
    pub(super) fn property(&self, name: Key, a: Option<&str>, b: Option<&str>) -> Option<Property> {
        if let (Some(a), Some(b)) = (a, b)
            && self.same(a, b)
        {
            return None;
        }
        Self::told_apart(name, |side, detail| {
            [a, b][side].map_or(Value::Null, |v| Value::from(self.shown(side, v, detail)))
        })
    }

    /// The property with as much detail (`shown` gets the side and how much)
    /// as it takes for the two sides to read differently.
    pub(super) fn told_apart(name: Key, shown: impl Fn(usize, usize) -> Value) -> Option<Property> {
        let sides = (0..3).map(|detail| (shown(0, detail), shown(1, detail))).find(|(a, b)| a != b);
        sides.map(|(base, other)| Property { name, base, other })
    }

    /// What two sets of properties differ in. An element one side lacks is
    /// one property, whatever it holds.
    pub(super) fn differences(&self, a: &Format, b: &Format) -> Vec<Property> {
        if a == b && !a.values().any(|v| v.contains('\0') && !is_mark(v)) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut told: HashSet<&str> = HashSet::new();
        let mut keys: Vec<&Key> = a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))).collect();
        keys.sort_unstable();
        for key in keys {
            let (x, y) = (a.get(key), b.get(key));
            let (has, lacks, value) = match (x, y) {
                (Some(x), None) => (a, b, x),
                (None, Some(y)) => (b, a, y),
                _ => {
                    out.extend(self.property(key.clone(), x.map(String::as_str), y.map(String::as_str)));
                    continue;
                }
            };
            let Some(element) = lacking(key, lacks) else {
                // The other side has the element too, with something in it,
                // which is told by itself.
                if !is_mark(value) {
                    out.extend(self.property(key.clone(), x.map(String::as_str), y.map(String::as_str)));
                }
                continue;
            };
            if told.insert(element) {
                let all = gathered(has, element);
                let side = |own: Option<&String>| own.map(|_| all.as_str());
                out.extend(self.property(element.to_owned().into(), side(x), side(y)));
            }
        }
        out
    }

    /// What the pages of two slides, layouts, or masters differ in besides
    /// their shapes. Animations are listed as a whole where the effects, the
    /// shapes they are on, or what starts them differ, and by the values that
    /// differ otherwise.
    pub(super) fn page_differences(&self, a: &Page, b: &Page) -> Vec<Property> {
        let mut out = self.differences(&a.properties, &b.properties);
        let written = |animations: &[Animation]| -> Vec<String> {
            let one = |a: &Animation| {
                let on = a.shape.map(|id| format!(" on {}", Reference::Shape(id).written())).unwrap_or_default();
                let start = if a.start.is_empty() { String::new() } else { format!(", {}", a.start) };
                format!("{}{on}{start}", a.effect)
            };
            animations.iter().map(one).collect()
        };
        let sides = [written(&a.animations), written(&b.animations)];
        let same = sides[0].len() == sides[1].len() && sides[0].iter().zip(&sides[1]).all(|(x, y)| self.same(x, y));
        if same {
            out.extend(self.differences(&a.timeline, &b.timeline));
        } else {
            out.extend(Self::told_apart("animations".into(), |side, detail| {
                sides[side].iter().map(|v| Value::from(self.shown(side, v, detail))).collect()
            }));
        }
        out
    }
}

/// Everything filed at `path` and below it.
pub(super) fn below<'f>(format: &'f Format, path: &str) -> impl Iterator<Item = (&'f str, &'f str)> + use<'f> {
    let inside = format!("{path}.");
    let first = format.get_key_value(path);
    let rest = format.range::<str, _>((Bound::Included(inside.as_str()), Bound::Unbounded));
    let rest = rest.take_while(move |(k, _)| k.starts_with(&inside));
    first.into_iter().chain(rest).map(|(k, v)| (k.as_ref(), v.as_str()))
}

/// The outermost element around `key`, itself included, that `format` has
/// nothing of. What is said of a `SmartArt` and of a box in it is no element,
/// so each of that is told by itself.
fn lacking<'k>(key: &'k str, format: &Format) -> Option<&'k str> {
    let is_element = |path: &str| !matches!(path.split('[').next(), Some("box" | "diagram"));
    let around = key.match_indices('.').map(|(at, _)| at).filter(|&at| is_element(&key[..at]));
    let ends = around.chain(std::iter::once(key.len()));
    ends.map(|end| &key[..end]).find(|path| below(format, path).next().is_none())
}

/// All an element holds in one line: `dist=38100, srgbClr=000000`.
fn gathered(format: &Format, element: &str) -> String {
    let all: Vec<(&str, &str)> = below(format, element).collect();
    if let [(_, only)] = all.as_slice()
        && all[0].0 == element
    {
        return (*only).to_owned();
    }
    let one = |(key, value): &(&str, &str)| {
        let name = key.get(element.len() + 1..).unwrap_or_default();
        match (name, is_mark(value)) {
            ("", true) => None,
            ("", false) => Some((*value).to_owned()),
            (name, true) => Some(name.to_owned()),
            (name, false) if value.contains(", ") => Some(format!("{name}=({value})")),
            (name, false) => Some(format!("{name}={value}")),
        }
    };
    all.iter().filter_map(one).collect::<Vec<_>>().join(", ")
}
