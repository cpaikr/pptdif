//! What the test files share: decks in memory, and a comparison that is
//! checked for what holds of every one.

// Each test file is built on its own and uses part of this.
#![allow(dead_code)]

use std::path::Path;

use pptdif::diff::{self, Change, CompareOptions, Comparison, Kind, ObjectChange, Property, Side, Status};
use pptdif::model::Presentation;
use pptdif_fixtures::{RawDeck, RawSlide, members, stored};
use serde_json::Value;

pub fn deck(slides: Vec<RawSlide>) -> Presentation {
    read(&slides.into_iter().fold(RawDeck::new(), RawDeck::slide))
}

pub fn read(raw: &RawDeck) -> Presentation {
    pptdif::read_bytes(raw.to_bytes()).unwrap()
}

/// The deck with other text in some of its parts: `(part, from, to)`, for
/// the first place that says `from`.
pub fn edited(raw: &RawDeck, edits: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut members = members(&raw.to_bytes());
    for (part, from, to) in edits {
        let (_, content) = members.iter_mut().find(|(name, _)| name == part).expect(part);
        let text = std::str::from_utf8(content).unwrap();
        assert!(text.contains(from), "{part} doesn't say {from}");
        *content = text.replacen(from, to, 1).into_bytes();
    }
    stored(&members)
}

/// One of the decks PowerPoint saved.
pub fn saved(name: &str) -> Presentation {
    pptdif::read_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/powerpoint").join(name)).unwrap()
}

/// Compares two decks. No property may say the same on both sides, and
/// every change says something.
pub fn compare(a: &Presentation, b: &Presentation) -> Comparison {
    compare_with(a, b, CompareOptions::default())
}

pub fn compare_with(a: &Presentation, b: &Presentation, options: CompareOptions) -> Comparison {
    let c = diff::compare("a.pptx", a, "b.pptx", b, options);
    let on_slides = changes(&c).into_iter().flat_map(|c| &c.properties);
    for p in on_slides.chain(c.objects.iter().flat_map(|o| &o.properties)) {
        assert_ne!(p.base, p.other, "{} says the same on both sides", p.name);
    }
    for change in changes(&c).iter().filter(|c| c.status == Status::Changed && c.properties.is_empty()) {
        let text = |side: &Option<Side>| side.as_ref().and_then(|s| s.text.clone());
        assert_ne!(text(&change.base), text(&change.other), "{change:?} says nothing");
    }
    assert!(c.objects.iter().all(|o| o.status != Status::Changed || !o.properties.is_empty()), "{:?}", c.objects);
    c
}

/// Every change on a slide.
pub fn changes(c: &Comparison) -> Vec<&Change> {
    c.slides.iter().flat_map(|p| &p.changes).collect()
}

/// The changes of one kind on slides.
pub fn of(c: &Comparison, kind: Kind) -> Vec<&Change> {
    changes(c).into_iter().filter(|c| c.kind == kind).collect()
}

/// How many changes there are, those to the deck itself included.
pub fn count(c: &Comparison) -> usize {
    changes(c).len() + c.objects.len()
}

/// Every property in the comparison: `kind name: base => other`.
pub fn said(c: &Comparison) -> Vec<String> {
    let line = |kind: Kind, p: &Property| format!("{} {}: {} => {}", kind.as_str(), p.name, p.base, p.other);
    let on_slides = changes(c).into_iter().flat_map(|c| c.properties.iter().map(move |p| line(c.kind, p)));
    on_slides.chain(c.objects.iter().flat_map(|o| o.properties.iter().map(move |p| line(o.kind, p)))).collect()
}

/// A change's marks as the output has them, `null` without any.
pub fn marks_of(c: &Change) -> Value {
    serde_json::to_value(c).unwrap()["marks"].take()
}

const fn turned(status: Status, swap: bool) -> Status {
    match (status, swap) {
        (Status::OnlyBase, true) => Status::OnlyOther,
        (Status::OnlyOther, true) => Status::OnlyBase,
        (status, _) => status,
    }
}

fn describe_properties(properties: &[Property], swap: bool) -> Vec<String> {
    let one = |p: &Property| {
        let (base, other) = if swap { (&p.other, &p.base) } else { (&p.base, &p.other) };
        format!("{}:{base}>{other}", p.name)
    };
    let mut out: Vec<String> = properties.iter().map(one).collect();
    out.sort();
    out
}

fn describe(c: &Change, swap: bool) -> String {
    let (base, other) = if swap { (&c.other, &c.base) } else { (&c.base, &c.other) };
    let marks = marks_of(c);
    let marks = if swap { [&marks["other"], &marks["base"]] } else { [&marks["base"], &marks["other"]] };
    let props = describe_properties(&c.properties, swap);
    format!("{:?} {:?} {base:?} {other:?} {props:?} {marks:?}", c.kind, turned(c.status, swap))
}

fn describe_object(o: &ObjectChange, swap: bool) -> String {
    let (base, other) = if swap { (&o.other, &o.base) } else { (&o.base, &o.other) };
    let props = describe_properties(&o.properties, swap);
    format!("{:?} {:?} {base:?} {other:?} {props:?}", o.kind, turned(o.status, swap))
}

/// Swapping the decks mirrors every change with its marks, and every slide
/// pair's status and moved flag.
pub fn assert_mirrors(a: &Presentation, b: &Presentation) {
    assert_mirrored(&compare(a, b), &compare(b, a));
}

/// The two comparisons of two decks mirror each other.
pub fn assert_mirrored(ab: &Comparison, ba: &Comparison) {
    let all = |c: &Comparison, swap: bool| {
        let on_slides = changes(c).into_iter().map(|c| describe(c, swap));
        let mut all: Vec<String> = on_slides.chain(c.objects.iter().map(|o| describe_object(o, swap))).collect();
        all.sort();
        all
    };
    assert_eq!(all(ab, false), all(ba, true));
    let pairs = |c: &Comparison, swap: bool| {
        let one = |p: &diff::SlidePair| {
            let (x, y) = (p.base.as_ref().map(|r| r.index), p.other.as_ref().map(|r| r.index));
            let (x, y) = if swap { (y, x) } else { (x, y) };
            format!("{x:?} {y:?} {:?} {}", turned(p.status, swap), p.moved)
        };
        let mut all: Vec<String> = c.slides.iter().map(one).collect();
        all.sort();
        all
    };
    assert_eq!(pairs(ab, false), pairs(ba, true));
}

/// A deck against itself shows nothing.
pub fn assert_same(a: &Presentation) {
    let c = compare(a, a);
    assert_eq!(count(&c), 0, "{:?} {:?}", changes(&c), c.objects);
}
