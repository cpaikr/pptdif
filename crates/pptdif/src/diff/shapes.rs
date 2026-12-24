//! Which shapes of two slides are the same shape, and which groups the same
//! group.
//!
//! A person goes by what a shape says, what it looks like, and where it is.
//! The file has its id and name besides, which PowerPoint keeps for as long as
//! the shape lives, and which other programs count from 1 each time they write
//! the deck: there one box more shifts all that follow. So what a shape holds
//! comes first where it tells the shape apart, and shows whether the ids were
//! kept or counted anew ([`Matching::doubted`]). The ids decide the rest where
//! they were kept, and the shapes' order where they weren't.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::hash::Hash as Key;

use dif_core::align::{self, Item, MIN_SIMILARITY, fnv, longest_increasing};

use super::{Paired, Pairs, Work, best_first, grid, normalize, objects, ordered_pairs, words};
use crate::model::{Shape, ShapeKind};
use crate::node::Hash;
use crate::place::Placed;

/// Lengths closer than this (a point, in EMU) put two shapes in one place.
const NEAR: f64 = 12_700.0;

/// The share of the smaller and the larger of two rectangles that they have in
/// common for one to stand where the other did, and for the two to be one
/// shape that was moved a little or resized.
const SAME_PLACE: f64 = 0.9;
const OVERLAPS: f64 = 0.5;

/// A text of so many words may stand on several cards of a slide.
const FEW_WORDS: usize = 8;

/// What there is to recognise a shape by.
struct Sign<'s> {
    shape: &'s Shape,
    /// Where it is on the slide, through its groups.
    place: Option<Placed>,
    /// Its text, picture, table, chart, or file, as a hash, if it holds any.
    holds: Option<u64>,
    /// That says which shape it is: it has a word in it, or is no text.
    telling: bool,
    /// No other shape of its kind on this side holds the same.
    alone: bool,
    /// What it holds piece by piece, for shapes that were edited.
    item: Item,
    /// What shows of it without its text, its size included, as a hash.
    looks: u64,
}

/// Letters that say when, or how much of what, and not what of: `FY 24` and
/// `120 kg` tell a box apart no better than a bare number does.
const PERIODS_AND_UNITS: &[&str] = &[
    "fy",
    "cy",
    "ytd",
    "qtd",
    "mtd",
    "yoy",
    "qoq",
    "mom",
    "jan",
    "january",
    "feb",
    "february",
    "mar",
    "march",
    "apr",
    "april",
    "may",
    "jun",
    "june",
    "jul",
    "july",
    "aug",
    "august",
    "sep",
    "sept",
    "september",
    "oct",
    "october",
    "nov",
    "november",
    "dec",
    "december",
    "mon",
    "tue",
    "wed",
    "thu",
    "fri",
    "sat",
    "sun",
    "am",
    "pm",
    "st",
    "nd",
    "rd",
    "th",
    "분기",
    "반기",
    "년도",
    "연도",
    "년차",
    "월말",
    "기말",
    "상반기",
    "하반기",
    "천원",
    "만원",
    "백만원",
    "천만원",
    "억원",
    "조원",
    "백만",
    "천만",
    "usd",
    "krw",
    "eur",
    "jpy",
    "cny",
    "gbp",
    "bn",
    "mn",
    "tn",
    "mm",
    "cm",
    "km",
    "kg",
    "mg",
    "ml",
    "bp",
    "bps",
    "pp",
    "pt",
    "px",
    "hz",
    "khz",
    "mhz",
    "ghz",
    "kb",
    "mb",
    "gb",
    "tb",
    "kw",
    "mw",
    "gw",
    "kwh",
    "mwh",
    "gwh",
    "ms",
    "sec",
    "min",
    "hr",
    "hrs",
    "yr",
    "yrs",
];

/// The text has a word that isn't a period or a unit.
fn has_word(text: &str) -> bool {
    let words = text.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().nth(1).is_some());
    words.map(str::to_lowercase).any(|w| !PERIODS_AND_UNITS.contains(&w.as_str()))
}

/// What a shape embeds, among the rest that is said of it.
const FILES: [&str; 3] = ["object", "media", "ink"];

/// What a shape holds as a hash, and whether that tells it from others.
fn held(shape: &Shape) -> (Option<u64>, bool) {
    let mut hash = Hash::new();
    let (mut any, mut telling) = (false, false);
    let mut say = |text: &str, tells: bool| {
        let _ = write!(hash, "{text}\0");
        any = true;
        telling |= tells;
    };
    let cells = shape.table.iter().flat_map(|t| t.rows.iter().flatten()).flat_map(|c| &c.text);
    for paragraph in shape.text.iter().flatten().chain(cells) {
        let text = paragraph.compared();
        if !text.trim().is_empty() {
            say(&normalize(&text), shape.table.is_some() || has_word(&text));
        }
    }
    if let Some(image) = &shape.image {
        say(&image.content.map_or_else(|| image.part.clone(), |(size, hash)| format!("{size} {hash}")), true);
    }
    if let Some(chart) = &shape.chart {
        say(&format!("{:?}", chart.title), chart.title.is_some());
        for series in &chart.series {
            say(&format!("{:?} {:?} {:?}", series.name, series.categories, series.values), true);
        }
    }
    for file in FILES.iter().filter_map(|name| shape.about.get(*name)) {
        say(file, true);
    }
    (any.then(|| hash.finish()), telling)
}

/// A shape as tokens: its kind and its words, or what else it holds.
fn shape_item(shape: &Shape) -> Item {
    let mut tokens: Vec<u64> = vec![fnv(&[b"kind", &[shape.kind as u8]])];
    for p in shape.text.iter().flatten() {
        tokens.extend(words(&p.compared()).map(|w| super::hash(&w)));
    }
    // Tables, pictures, and charts weigh in by what they hold.
    if shape.text.is_none() {
        tokens.extend(super::content_tokens(shape));
    }
    tokens.sort_unstable();
    Item { key: None, tokens, shape: 0 }
}

fn looks(s: &Shape, place: Option<Placed>) -> u64 {
    let size = place.map(|p| (p.cx.round(), p.cy.round()));
    let mut hash = Hash::new();
    let _ = write!(hash, "{:?}{:?}{size:?}{:?}{:?}{:?}{:?}", s.kind, s.outline, s.look, s.fill, s.line, s.style);
    hash.finish()
}

fn signs<'s>(shapes: &[&'s Shape], places: &[Option<Placed>]) -> Vec<Sign<'s>> {
    let mut signs: Vec<Sign<'s>> = shapes
        .iter()
        .zip(places)
        .map(|(shape, place)| {
            let (holds, telling) = held(shape);
            let (item, looks) = (shape_item(shape), looks(shape, *place));
            Sign { shape, place: *place, holds, telling, alone: false, item, looks }
        })
        .collect();
    let mut count: HashMap<_, usize> = HashMap::new();
    let what = |s: &Sign<'_>| (s.shape.kind as u8, s.holds);
    for s in &signs {
        *count.entry(what(s)).or_default() += 1;
    }
    for s in &mut signs {
        s.alone = s.holds.is_some() && count[&what(s)] == 1;
    }
    signs
}

impl Sign<'_> {
    fn named(&self) -> Option<(u32, &str)> {
        self.shape.id.map(|id| (id, self.shape.name.as_str()))
    }

    /// Both are of one kind and drawn with one outline.
    fn formed_as(&self, other: &Self) -> bool {
        self.shape.kind == other.shape.kind && self.shape.outline == other.shape.outline
    }

    /// Both have one size and stand in one place, once `self` has gone as far
    /// as `shift`. Two that have no place of their own are in none.
    fn stands_as(&self, other: &Self, shift: (f64, f64)) -> bool {
        match (self.place, other.place) {
            (Some(p), Some(q)) => {
                [p.x + shift.0 - q.x, p.y + shift.1 - q.y, p.cx - q.cx, p.cy - q.cy].iter().all(|d| d.abs() < NEAR)
            }
            (p, q) => p.is_none() && q.is_none(),
        }
    }

    fn sized_as(&self, other: &Self) -> bool {
        let (Some(p), Some(q)) = (self.place, other.place) else { return false };
        [p.cx - q.cx, p.cy - q.cy].iter().all(|d| d.abs() < NEAR)
    }

    /// How much of the place of either is the other's too, 0 to 1. A line has
    /// no height, so each side counts as somewhat longer than it is.
    fn overlap(&self, other: &Self) -> f64 {
        let (Some(p), Some(q)) = (self.place, other.place) else { return 0.0 };
        let shared = |a: f64, la: f64, b: f64, lb: f64| ((a + la).min(b + lb) - a.max(b) + NEAR).max(0.0);
        let both = shared(p.x, p.cx, q.x, q.cx) * shared(p.y, p.cy, q.y, q.cy);
        let area = |p: Placed| (p.cx + NEAR) * (p.cy + NEAR);
        both / (area(p) + area(q) - both)
    }

    /// PowerPoint gave each its own id when it was made, and nothing else says
    /// that they are one.
    fn made_apart(&self, other: &Self) -> bool {
        let ids = (&self.shape.creation_id, &other.shape.creation_id);
        matches!(ids, (Some(a), Some(b)) if a != b) && self.named() != other.named()
    }

    /// One few words that two shapes say, made apart and in two places: what
    /// every card of a slide says, and not the same card.
    fn on_two_cards(&self, other: &Self) -> bool {
        let few = self.shape.text.is_some() && self.item.tokens.len().min(other.item.tokens.len()) <= FEW_WORDS;
        few && self.made_apart(other) && self.overlap(other) <= 0.0
    }
}

/// How much there is to report of two shapes if they are a pair: another
/// content, another place. A figure that became a sentence counts as two.
fn news(a: &Sign<'_>, b: &Sign<'_>) -> usize {
    let content = if a.holds == b.holds { 0 } else { 1 + usize::from(a.telling != b.telling) };
    let went = a.place.is_some() != b.place.is_some() || a.place.is_some() && a.overlap(b) < OVERLAPS;
    content + usize::from(went)
}

#[derive(Clone)]
struct Matching<'s> {
    signs: &'s [Vec<Sign<'s>>; 2],
    partner: [Vec<Option<usize>>; 2],
}

impl<'s> Matching<'s> {
    fn free(&self, side: usize) -> impl Iterator<Item = usize> + '_ {
        self.partner[side].iter().enumerate().filter(|(_, p)| p.is_none()).map(|(i, _)| i)
    }

    fn take(&mut self, pairs: impl IntoIterator<Item = (usize, usize)>) {
        for (i, j) in pairs {
            if self.partner[0][i].is_none() && self.partner[1][j].is_none() {
                (self.partner[0][i], self.partner[1][j]) = (Some(j), Some(i));
            }
        }
    }

    fn pairs(&self) -> Pairs {
        self.partner[0].iter().enumerate().filter_map(|(i, j)| Some((i, (*j)?))).collect()
    }

    /// The unpaired shapes whose key is theirs alone on both sides, in order.
    fn unique<K: Key + Eq>(&self, key: impl Fn(usize, usize) -> Option<K>) -> Pairs {
        // Where it is on either side, and `None` for more than one place.
        let mut seen: HashMap<K, [Option<Option<usize>>; 2]> = HashMap::new();
        for side in 0..2 {
            for i in self.free(side) {
                if let Some(key) = key(side, i) {
                    let at = &mut seen.entry(key).or_default()[side];
                    *at = Some(if at.is_none() { Some(i) } else { None });
                }
            }
        }
        let mut found: Pairs = seen.into_values().filter_map(|[a, b]| Some((a.flatten()?, b.flatten()?))).collect();
        found.sort_unstable();
        found
    }

    fn sign(&self, side: usize, i: usize) -> &'s Sign<'s> {
        &self.signs[side][i]
    }

    /// Which shape on the other side has the id and name of each, where they
    /// are one shape's alone.
    fn namesakes(&self) -> [Vec<Option<usize>>; 2] {
        let mut at: [HashMap<(u32, &str), Option<usize>>; 2] = [HashMap::new(), HashMap::new()];
        for (at, signs) in at.iter_mut().zip(self.signs) {
            for (i, sign) in signs.iter().enumerate() {
                if let Some(named) = sign.named() {
                    at.entry(named).and_modify(|i| *i = None).or_insert(Some(i));
                }
            }
        }
        [0, 1].map(|side| {
            let one = |sign: &Sign<'_>| {
                let named = sign.named()?;
                at[side].get(&named).copied().flatten()?;
                at[1 - side].get(&named).copied().flatten()
            };
            self.signs[side].iter().map(one).collect()
        })
    }

    /// Of pairs by what they hold, those that only passed it on: each stands
    /// where it stood under its id and name, and has what another of them held.
    /// They are given as pairs by id: the texts were changed, not the shapes.
    /// Where one came or went, a text passed out of the shapes there were, and
    /// the ids were counted anew.
    fn passed_on(&self, held: &[(usize, usize)], namesakes: &[Vec<Option<usize>>; 2]) -> Pairs {
        let to: HashMap<usize, usize> = held.iter().copied().collect();
        let from: HashMap<usize, usize> = held.iter().map(|&(i, j)| (j, i)).collect();
        let stayed = |i: usize| {
            let j = namesakes[0][i]?;
            let (a, b) = (self.sign(0, i), self.sign(1, j));
            (a.formed_as(b) && a.overlap(b) >= OVERLAPS).then_some((i, j))
        };
        // From a shape to the one that has its content now, and back.
        let next = |i: usize| to.get(&i).map(|&j| namesakes[1][j]);
        let last = |i: usize| namesakes[0][i].and_then(|j| from.get(&j).copied());
        let (mut out, mut seen) = (Vec::new(), HashSet::new());
        for &(start, _) in held {
            if seen.contains(&start) {
                continue;
            }
            let mut first = start;
            while let Some(i) = last(first).filter(|&i| i != start) {
                first = i;
            }
            let (mut chain, mut at, mut closed) = (Vec::new(), Some(first), true);
            while let Some(i) = at {
                chain.push(i);
                seen.insert(i);
                let after = next(i);
                closed &= after != Some(None);
                at = after.flatten().filter(|&i| i != first);
            }
            let pairs: Option<Pairs> = chain.iter().map(|&i| stayed(i)).collect();
            if closed && chain.len() > 1 {
                out.extend(pairs.into_iter().flatten());
            }
        }
        out
    }

    /// The unpaired shapes that are the only one of their kind and content in
    /// their place, once all went as far as `shift`, outside the gaps where the
    /// ids are doubted.
    fn in_place(&self, between: &Between, shift: (f64, f64)) -> Pairs {
        // To the point, and not split between two where many shapes begin.
        let cell = |v: f64| ((v + NEAR * 0.24) / NEAR).floor() as i64;
        self.unique(|side, i| {
            let s = self.sign(side, i);
            let place = s.place.filter(|_| !between.doubts(side, i))?;
            let (dx, dy) = if side == 0 { shift } else { (0.0, 0.0) };
            let at = [place.x + dx, place.y + dy, place.cx, place.cy].map(cell);
            let turned = s.shape.effective_geometry.map(|g| (g.rotation, g.flip_h, g.flip_v));
            Some((s.shape.kind as u8, s.shape.outline.as_deref(), s.holds, at, turned))
        })
    }

    /// How far shapes went that went together, the most common way first.
    fn shifts(&self) -> Vec<(f64, f64)> {
        let mut count: BTreeMap<(i64, i64), (usize, (f64, f64))> = BTreeMap::new();
        for (i, j) in self.pairs() {
            let (a, b) = (self.sign(0, i), self.sign(1, j));
            if let (Some(p), Some(q)) = (a.place, b.place)
                && !a.stands_as(b, (0.0, 0.0))
            {
                let shift = (q.x - p.x, q.y - p.y);
                let points = |v: f64| (v / NEAR).round() as i64;
                count.entry((points(shift.0), points(shift.1))).or_insert((0, shift)).0 += 1;
            }
        }
        let mut shifts: Vec<(usize, (f64, f64))> = count.into_values().filter(|(n, _)| *n > 1).collect();
        shifts.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        shifts.into_iter().take(8).map(|(_, shift)| shift).collect()
    }

    /// Pairs without the ids: those left between two that are paired pair in
    /// order there, for the most that stays as it was. With them the gap each
    /// unpaired shape is in, and whether what bounds a gap pairs against the
    /// ids, so that they were counted anew there.
    fn between(&self, namesakes: &[Vec<Option<usize>>; 2], work: &mut Work<'_>) -> Between {
        let pairs = self.pairs();
        let order: Vec<usize> = pairs.iter().map(|p| p.1).collect();
        let anchors: Pairs = longest_increasing(&order).into_iter().map(|k| pairs[k]).collect();
        let gaps = [0, 1].map(|side| {
            let at = |i: usize| anchors.partition_point(|p| if side == 0 { p.0 < i } else { p.1 < i });
            (0..self.signs[side].len()).map(at).collect::<Vec<usize>>()
        });
        let against = |&(i, j): &(usize, usize)| {
            namesakes[0][i].is_some_and(|n| n != j) || namesakes[1][j].is_some_and(|n| n != i)
        };
        let against: Vec<bool> = anchors.iter().map(against).collect();
        let bounds = |gap: usize| [gap.checked_sub(1), Some(gap)].into_iter().flatten().filter(|&k| k < anchors.len());
        let doubted: Vec<bool> = (0..=anchors.len()).map(|gap| bounds(gap).any(|k| against[k])).collect();
        // How far the shapes around a gap went: what is in it went along.
        let shift = |k: usize| {
            let (i, j) = anchors[k];
            let (p, q) = (self.sign(0, i).place?, self.sign(1, j).place?);
            Some((q.x - p.x, q.y - p.y))
        };
        let shifts: Vec<Vec<(f64, f64)>> = (0..=anchors.len())
            .map(|gap| {
                let mut shifts: Vec<(f64, f64)> = bounds(gap).filter_map(shift).collect();
                if shifts.is_empty() {
                    shifts.push((0.0, 0.0));
                }
                shifts
            })
            .collect();
        let score = |i: usize, j: usize| {
            let (a, b) = (self.sign(0, i), self.sign(1, j));
            if !a.formed_as(b) {
                return 0.0;
            }
            let doubted = doubted[gaps[0][i]];
            let stands = a.place.is_some() && shifts[gaps[0][i]].iter().any(|&shift| a.stands_as(b, shift));
            let stands = if stands { 1.0 } else { 0.0 };
            match (a.holds, b.holds) {
                (Some(x), Some(y)) if x == y => 3.0 + stands,
                // A line or a rectangle: only its place and its look say
                // anything.
                (None, None) if a.place.is_some() => {
                    stands + if a.looks == b.looks || doubted && a.sized_as(b) { 1.0 } else { 0.0 }
                }
                (Some(_), Some(_)) if a.telling && b.telling => {
                    let alike = align::similarity(&a.item, &b.item);
                    // Another table where one was is another table.
                    let stands = if a.shape.table.is_some() { 0.0 } else { stands };
                    if alike >= MIN_SIMILARITY { 1.0 + alike + stands } else { stands }
                }
                // Any two figures are alike, so more has to speak for them.
                (Some(_), Some(_)) if !a.telling && !b.telling => {
                    stands
                        + if a.sized_as(b) {
                            1.2
                        } else if doubted {
                            0.6
                        } else {
                            0.0
                        }
                }
                _ => 0.0,
            }
        };
        let free: [Vec<usize>; 2] = [0, 1].map(|side| self.free(side).collect());
        let found = ordered_pairs(&free[0], &free[1], &anchors, score, work);
        Between { gaps, doubted, found }
    }

    /// Pairs by id and name, by id where a side has no name for it, and by
    /// name, outside the gaps where the ids are doubted. What several of all
    /// pairs were moved by, others were moved by with them.
    fn by_id(&mut self, between: &Between) {
        let trusted = |side: usize, i: usize| !between.doubts(side, i);
        let named = self.unique(|side, i| self.sign(side, i).named().filter(|_| trusted(side, i)));
        self.take(named);
        // PowerPoint gives a name to what another program left without one.
        let mut numbered = self.unique(|side, i| {
            let shape = self.sign(side, i).shape;
            shape.id.filter(|_| trusted(side, i)).map(|id| (id, shape.kind as u8))
        });
        numbered.retain(|&(i, j)| {
            let (a, b) = (self.sign(0, i), self.sign(1, j));
            let same = a.holds.is_some() && a.holds == b.holds || a.overlap(b) >= OVERLAPS;
            same && (a.shape.name.is_empty() || b.shape.name.is_empty())
        });
        self.take(numbered);
        let called = self.unique(|side, i| {
            let shape = self.sign(side, i).shape;
            (!shape.name.is_empty() && trusted(side, i)).then_some((shape.kind as u8, shape.name.as_str()))
        });
        self.take(called);
        for shift in self.shifts() {
            let along = self.in_place(between, shift);
            self.take(along);
        }
    }

    /// Whether pairing what is left in a gap by its order leaves less to
    /// report than `by_id` does.
    fn better_in_order(&self, gap: usize, between: &Between, by_id: &Self) -> bool {
        let left = [0, 1].map(|side| self.free(side).filter(|&i| between.gaps[side][i] == gap).collect::<Vec<_>>());
        let news = |pairs: &[(usize, usize)]| -> usize {
            pairs.iter().map(|&(i, j)| news(self.sign(0, i), self.sign(1, j))).sum()
        };
        let ordered: Pairs = between.inside(gap).collect();
        let named: Pairs = left[0].iter().filter_map(|&i| Some((i, by_id.partner[0][i]?))).collect();
        // One of a pair by id may be outside the gap.
        let alone = |side: usize| left[side].iter().filter(|&&i| by_id.partner[side][i].is_none()).count();
        news(&ordered) + left[0].len() + left[1].len() - 2 * ordered.len() < news(&named) + alone(0) + alone(1)
    }
}

/// What [`Matching::between`] finds.
struct Between {
    /// The gap each shape is in, by side.
    gaps: [Vec<usize>; 2],
    doubted: Vec<bool>,
    found: Pairs,
}

impl Between {
    fn doubts(&self, side: usize, i: usize) -> bool {
        self.doubted[self.gaps[side][i]]
    }

    fn inside(&self, gap: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.found.iter().copied().filter(move |(i, _)| self.gaps[0][*i] == gap)
    }
}

/// Pairs the shapes that aren't groups. Each step is over what is still
/// unpaired, and only for evidence that one shape alone has on either side:
///
/// 1. the creation id, which few shapes have and a copy may share;
/// 2. the placeholder's type and index;
/// 3. what they hold, where that tells one from the others: a word, a picture,
///    a table, a chart;
/// 4. where these pair against the ids, the ids were counted anew, and what is
///    left between two pairs pairs in order. Elsewhere the same content in the
///    same place, then the id and name, unless order leaves less to report;
/// 5. similar content, and tables by their labels;
/// 6. shapes that nothing but their place tells apart: by it, or by their size
///    and look;
/// 7. copies of one id and name, in order.
///
/// With the pairs, those of tables that [`grid::recover`] found.
pub(super) fn pair(
    shapes: [&[&Shape]; 2],
    places: [&[Option<Placed>]; 2],
    work: &mut Work<'_>,
) -> (Pairs, HashSet<(usize, usize)>) {
    let signs = [0, 1].map(|side| signs(shapes[side], places[side]));
    let mut m = Matching { signs: &signs, partner: [0, 1].map(|side| vec![None; shapes[side].len()]) };
    let created = m.unique(|side, i| {
        let shape = m.sign(side, i).shape;
        shape.creation_id.as_deref().map(|id| (id, shape.kind as u8))
    });
    m.take(created);
    let placeholders = m.unique(|side, i| super::placeholder_key(m.sign(side, i).shape));
    m.take(placeholders);

    let namesakes = m.namesakes();
    let telling = m.unique(|side, i| {
        let s = m.sign(side, i);
        (s.telling && s.alone).then_some((s.shape.kind as u8, s.holds))
    });
    let telling: Pairs = telling.into_iter().filter(|&(i, j)| !m.sign(0, i).on_two_cards(m.sign(1, j))).collect();
    let passed_on = m.passed_on(&telling, &namesakes);
    m.take(passed_on);
    m.take(telling);

    let between = m.between(&namesakes, work);
    m.take(between.found.iter().copied().filter(|&(i, _)| between.doubts(0, i)));
    let in_place = m.in_place(&between, (0.0, 0.0));
    m.take(in_place);
    let stayed = |&(i, j): &(usize, usize)| {
        let (a, b) = (m.sign(0, i), m.sign(1, j));
        a.place.is_some()
            && a.formed_as(b)
            && a.stands_as(b, (0.0, 0.0))
            && !between.doubts(0, i)
            && !between.doubts(1, j)
    };
    let stayed: Pairs = m.free(0).filter_map(|i| Some((i, namesakes[0][i]?))).filter(stayed).collect();
    m.take(stayed);
    // What stayed in its place may pair against the ids as well.
    let between = m.between(&namesakes, work);
    m.take(between.found.iter().copied().filter(|&(i, _)| between.doubts(0, i)));
    if m.free(0).next().is_some() && !between.found.is_empty() {
        let mut by_id = m.clone();
        by_id.by_id(&between);
        let gaps: BTreeSet<usize> = between.found.iter().map(|&(i, _)| between.gaps[0][i]).collect();
        let in_order: Vec<usize> =
            gaps.into_iter().filter(|&gap| !between.doubted[gap] && m.better_in_order(gap, &between, &by_id)).collect();
        m.take(in_order.into_iter().flat_map(|gap| between.inside(gap).collect::<Vec<_>>()));
    }
    m.by_id(&between);

    let free = |m: &Matching<'_>| [0, 1].map(|side| m.free(side).collect::<Vec<usize>>());
    // One of several that say the same is none in particular, once its place
    // and its neighbours have not told which.
    let [free_a, free_b] = free(&m);
    let alike = |i: usize, j: usize| {
        let (x, y) = (m.sign(0, i), m.sign(1, j));
        let may = x.shape.kind == y.shape.kind && x.alone && y.alone && !x.on_two_cards(y);
        if may { align::similarity(&x.item, &y.item) } else { 0.0 }
    };
    let similar = best_first(&free_a, &free_b, alike, work);
    m.take(similar);
    let tables = by_labels(&m, work);
    m.take(tables);
    let recovered = grid::recover(shapes[0], shapes[1], &m.pairs(), work);
    m.take(recovered.iter().copied());

    let placed = |m: &Matching<'_>, least: f64, work: &mut Work<'_>, fits: &dyn Fn(&Sign<'_>) -> bool| {
        let [free_a, free_b] = [0, 1].map(|side| m.free(side).filter(|&i| fits(m.sign(side, i))).collect::<Vec<_>>());
        let overlap = |i: usize, j: usize| {
            let (x, y) = (m.sign(0, i), m.sign(1, j));
            let overlap = if x.formed_as(y) { x.overlap(y) } else { 0.0 };
            if overlap >= least { overlap } else { 0.0 }
        };
        best_first(&free_a, &free_b, overlap, work)
    };
    // Another picture in the place of one is that picture replaced.
    let stood = placed(&m, SAME_PLACE, work, &|s| !s.telling || s.shape.kind == ShapeKind::Picture);
    m.take(stood);
    let bare = |s: &Sign<'_>| s.holds.is_none() && s.place.is_some();
    let mut looks = m.unique(|side, i| Some(m.sign(side, i)).filter(|s| bare(s)).map(|s| s.looks));
    looks.retain(|&(i, j)| !m.sign(0, i).made_apart(m.sign(1, j)));
    m.take(looks);
    let resized = placed(&m, OVERLAPS, work, &bare);
    m.take(resized);
    let copies = pair_copies(&m);
    m.take(copies);
    (m.pairs(), recovered)
}

/// A table pasted again with new figures keeps neither its identity nor most
/// of its cells, only its labels. Content ranks the candidates, so of several
/// tables with the same labels the closest pair.
fn by_labels(m: &Matching<'_>, work: &mut Work<'_>) -> Pairs {
    let labels = [0, 1].map(|side| {
        let table = |i: usize| Some((i, objects::table_labels(m.sign(side, i).shape.table.as_ref()?)));
        m.free(side).filter_map(table).collect::<HashMap<_, _>>()
    });
    let free = [0, 1].map(|side| m.free(side).filter(|i| labels[side].contains_key(i)).collect::<Vec<_>>());
    let score = |i: usize, j: usize| {
        let ((rows_a, columns_a), (rows_b, columns_b)) = (&labels[0][&i], &labels[1][&j]);
        let labels = align::similarity(rows_a, rows_b).min(align::similarity(columns_a, columns_b));
        if labels < MIN_SIMILARITY {
            return 0.0;
        }
        labels + align::similarity(&m.sign(0, i).item, &m.sign(1, j).item)
    };
    best_first(&free[0], &free[1], score, work)
}

/// Pairs what is still unpaired and shares kind, id, and name, the k-th of
/// them with the k-th: nothing else tells such copies (python-pptx makes
/// them) apart.
fn pair_copies(m: &Matching<'_>) -> Pairs {
    let key = |side: usize, i: usize| {
        let shape = m.sign(side, i).shape;
        (shape.kind as u8, shape.id, shape.name.as_str())
    };
    let mut waiting: HashMap<_, VecDeque<usize>> = HashMap::new();
    m.free(1).for_each(|j| waiting.entry(key(1, j)).or_default().push_back(j));
    m.free(0).filter_map(|i| Some((i, waiting.get_mut(&key(0, i))?.pop_front()?))).collect()
}

/// Pairs the groups, once the other shapes are paired: by id and name where
/// one of the two holds nothing, so that nothing else tells; then by the
/// members they share, at least half of them, as a group is what it holds, and
/// grouping the same shapes again makes the same group; then by creation id.
/// Two of one id and name that hold other shapes are two groups.
pub(super) fn pair_groups(paired: &Paired<'_>) -> Pairs {
    let groups = &paired.groups;
    let mut size = [0, 1].map(|side| vec![0_usize; groups[side].len()]);
    for (size, paths) in size.iter_mut().zip(&paired.paths) {
        paths.iter().flatten().for_each(|&g| size[g] += 1);
    }
    // A group goes with the one as deep as it is, from the member or from the
    // slide: another around both, or inside both, changes only one of these.
    let mut shared: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut inner: HashSet<(usize, usize)> = HashSet::new();
    for &(i, j) in &paired.pairs {
        let (x, y) = (&paired.paths[0][i], &paired.paths[1][j]);
        let inside: HashSet<(usize, usize)> = x.iter().rev().copied().zip(y.iter().rev().copied()).collect();
        let outside = x.iter().copied().zip(y.iter().copied()).filter(|pair| !inside.contains(pair));
        inside.iter().copied().chain(outside).for_each(|pair| *shared.entry(pair).or_default() += 1);
        inner.extend(inside);
    }
    let named = |side: usize, g: usize| (groups[side][g].id, groups[side][g].name.as_str());
    let share = |&(i, j): &(usize, usize)| 2.0 * shared[&(i, j)] as f64 / (size[0][i] + size[1][j]) as f64;
    let mut found: Pairs = shared.keys().copied().filter(|p| share(p) >= MIN_SIMILARITY).collect();
    // Of two that share as much, the one of the same name, or else the inner
    // one: PowerPoint makes a new group around those there are.
    let better = |&(i, j): &(usize, usize)| {
        let ((id, name), (to, called)) = (named(0, i), named(1, j));
        (id == to && name == called, name == called, inner.contains(&(i, j)))
    };
    found.sort_by(|p, q| share(q).total_cmp(&share(p)).then_with(|| better(q).cmp(&better(p))).then_with(|| p.cmp(q)));
    let mut partner = [0, 1].map(|side| vec![None; groups[side].len()]);
    let mut take = |i: usize, j: usize| {
        if partner[0][i].is_none() && partner[1][j].is_none() {
            (partner[0][i], partner[1][j]) = (Some(j), Some(i));
        }
    };
    let mut created: BTreeMap<&str, [Vec<usize>; 2]> = BTreeMap::new();
    let mut called: BTreeMap<_, [Vec<usize>; 2]> = BTreeMap::new();
    for (side, groups) in groups.iter().enumerate() {
        for (g, group) in groups.iter().enumerate() {
            if let Some(id) = &group.creation_id {
                created.entry(id).or_default()[side].push(g);
            }
            called.entry(named(side, g)).or_default()[side].push(g);
        }
    }
    for [a, b] in called.values() {
        a.iter().zip(b).filter(|&(&i, &j)| size[0][i] == 0 || size[1][j] == 0).for_each(|(&i, &j)| take(i, j));
    }
    for (i, j) in found {
        take(i, j);
    }
    for [a, b] in created.values() {
        if let ([i], [j]) = (a.as_slice(), b.as_slice()) {
            take(*i, *j);
        }
    }
    partner[0].iter().enumerate().filter_map(|(i, j)| Some((i, (*j)?))).collect()
}
