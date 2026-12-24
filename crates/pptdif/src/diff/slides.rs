//! Which slides of two decks are the same slide.
//!
//! What a slide says comes first, wherever it stands now: its title and its
//! paragraphs, then its words. PowerPoint's id of a slide decides for those
//! that content leaves, as a slide may have been made from a copy of another
//! and say what neither did before. A slide without words has only its
//! neighbours and its shapes to go by. Last come the slides that were written
//! anew ([`rewrite`]).

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use dif_core::align::{self, Item, MIN_SIMILARITY, Options, fnv, longest_increasing};

use super::{AlignMode, Pairs, Work, best_first, content_tokens, hash, leaves, normalize, rewrite};
use crate::model::{Paragraph, Presentation, Shape, ShapeKind, Slide};
use crate::place::placed;

/// Paired slides `(base, other)`, in base order, and which of them moved.
pub(super) struct SlideMatch {
    pub alternatives: Pairs,
    pub inferred: HashSet<(usize, usize)>,
    pub pairs: Pairs,
    pub moved: HashSet<(usize, usize)>,
    pub fell_back: bool,
}

// Keep header and footer placeholders in the actual diff, but never let a common
// footer be the only evidence for an in-place edit.
pub(super) fn is_running_placeholder(shape: &Shape) -> bool {
    matches!(shape.placeholder.as_ref().map(|p| p.kind.as_str()), Some("sldNum" | "dt" | "ftr" | "hdr"))
}

fn is_title(shape: &Shape) -> bool {
    shape.placeholder.as_ref().is_some_and(|p| p.kind == "title" || p.kind == "ctrTitle")
}

/// A slide's title: its title or centered-title placeholder's text.
pub(super) fn title_of(slide: &Slide) -> Option<String> {
    let text = slide.all_shapes().find(|s| is_title(s))?.text.as_ref()?;
    let title = text.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n");
    (!title.trim().is_empty()).then_some(title)
}

pub(super) fn slide_item(slide: &Slide) -> Item {
    let mut tokens: Vec<u64> =
        leaves(&slide.shapes).into_iter().filter(|s| !is_running_placeholder(s)).flat_map(content_tokens).collect();
    tokens.sort_unstable();
    Item { key: title_of(slide).map(|t| normalize(&t)), tokens, shape: slide.layout.as_deref().map_or(0, hash) }
}

fn items_hash(items: &[Item]) -> u64 {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for item in items {
        parts.push(item.key.clone().unwrap_or_default().into_bytes());
        parts.push(item.tokens.iter().flat_map(|t| t.to_le_bytes()).collect());
        parts.push(item.shape.to_le_bytes().to_vec());
    }
    let refs: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    fnv(&refs)
}

/// The pairs so far, and what is left on each side.
struct Matching {
    pairs: Pairs,
    paired: [Vec<bool>; 2],
}

impl Matching {
    fn free(&self, side: usize) -> Vec<usize> {
        (0..self.paired[side].len()).filter(|&i| !self.paired[side][i]).collect()
    }

    fn take(&mut self, pairs: impl IntoIterator<Item = (usize, usize)>) {
        for (i, j) in pairs {
            if !self.paired[0][i] && !self.paired[1][j] {
                (self.paired[0][i], self.paired[1][j]) = (true, true);
                self.pairs.push((i, j));
            }
        }
    }
}

pub(super) fn match_slides(
    decks: (&Presentation, &Presentation),
    base: &[Item],
    other: &[Item],
    mode: AlignMode,
    work: &mut Work<'_>,
) -> SlideMatch {
    if mode == AlignMode::Position {
        let a = align::Alignment::positional(base.len(), other.len());
        return SlideMatch {
            alternatives: Vec::new(),
            inferred: HashSet::new(),
            pairs: a.pairs,
            moved: HashSet::new(),
            fell_back: false,
        };
    }
    // A fixed orientation, so that swapping the decks mirrors the pairing.
    let flip = items_hash(base) > items_hash(other);
    let (a, b) = if flip { (other, base) } else { (base, other) };
    let (first, second) = if flip { (decks.1, decks.0) } else { decks };
    let alignment = align::align(a, b, Options { positional_equal_gaps: false });
    let mut m = Matching { pairs: Vec::new(), paired: [vec![false; a.len()], vec![false; b.len()]] };
    let said = [first, second].map(Said::read);
    let aligned: Pairs = alignment.pairs.iter().chain(&alignment.moves).copied().collect();
    let apart = only_dressed_alike([a, b], &aligned, &said);
    m.take(aligned.into_iter().filter(|pair| !apart.contains(pair)));

    // Slides left on both sides pair by similarity, best first, wherever
    // they sit: a slide moved and edited is still one slide.
    let similar = best_first(&m.free(0), &m.free(1), |i, j| align::similarity(&a[i], &b[j]), work);
    let apart = only_dressed_alike([a, b], &similar, &said);
    m.take(similar.into_iter().filter(|pair| !apart.contains(pair)));
    if m.free(0).is_empty() || m.free(1).is_empty() {
        return finish(m, first, second, flip, alignment.fell_back, work);
    }
    let created = by_creation_id([first, second], &m, &said);
    m.take(created);
    let alike = by_words([first, second], [a, b], &m, &said);
    m.take(alike);

    // Slides with no title and no content (blank, or holding only what is
    // not compared) say nothing to pair on but their layout: those left on
    // both sides pair in order, layout for layout.
    let empty = |it: &Item| it.key.is_none() && it.tokens.is_empty();
    let in_place = by_neighbours([first, second], [a, b], &m, &said);
    m.take(in_place);
    let blank_b: Vec<usize> = m.free(1).into_iter().filter(|j| empty(&b[*j])).collect();
    let mut next = 0;
    for i in m.free(0).into_iter().filter(|i| empty(&a[*i])) {
        if let Some(k) = blank_b[next..].iter().position(|&j| b[j].shape == a[i].shape) {
            m.take([(i, blank_b[next + k])]);
            next += k + 1;
        }
    }
    finish(m, first, second, flip, alignment.fell_back, work)
}

/// Finds the slides written anew, and tells which pairs moved.
fn finish(
    m: Matching,
    first: &Presentation,
    second: &Presentation,
    flip: bool,
    fell_back: bool,
    work: &mut Work<'_>,
) -> SlideMatch {
    let mut pairs = m.pairs;
    let mut alternatives = Vec::new();
    let mut inferred = rewrite::infer(first, second, &pairs, &mut alternatives, work);
    pairs.extend(&inferred);

    // Pairs outside the longest run in order moved. Which of two crossing
    // pairs that is depends on the orientation, so it is settled before the
    // pairs are turned round.
    pairs.sort_unstable();
    let order: Vec<usize> = pairs.iter().map(|p| p.1).collect();
    let in_order: HashSet<usize> = longest_increasing(&order).into_iter().collect();
    let mut moved: HashSet<(usize, usize)> =
        pairs.iter().enumerate().filter(|(k, _)| !in_order.contains(k)).map(|(_, p)| *p).collect();
    if flip {
        for p in pairs.iter_mut().chain(&mut inferred).chain(&mut alternatives) {
            *p = (p.1, p.0);
        }
        moved = moved.into_iter().map(|(i, j)| (j, i)).collect();
        pairs.sort_unstable();
    }
    SlideMatch { alternatives, inferred: inferred.into_iter().collect(), pairs, moved, fell_back }
}

/// What a slide says, its tables included.
fn paragraphs(slide: &Slide) -> impl Iterator<Item = &Paragraph> {
    slide.all_shapes().filter(|s| !is_running_placeholder(s)).flat_map(|shape| {
        let cells = shape.table.iter().flat_map(|t| t.rows.iter().flatten());
        shape.text.iter().flatten().chain(cells.flat_map(|c| &c.text))
    })
}

/// The different words of these paragraphs, sorted. A number is none: `03 /
/// Demo` and `03 / Results` say two things. Nor is a letter, of which a
/// formula or a drawing has many.
fn vocabulary<'a>(paragraphs: impl Iterator<Item = &'a Paragraph>) -> Vec<u64> {
    let mut out = Vec::new();
    for paragraph in paragraphs {
        let text = paragraph.compared().to_lowercase();
        let words = text.split(|c: char| !c.is_alphanumeric());
        let telling = |word: &&str| word.contains(char::is_alphabetic) && word.len() > 1;
        out.extend(words.filter(telling).map(hash));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Both have words, and none in common.
fn nothing_shared(x: &[u64], y: &[u64]) -> bool {
    !x.is_empty() && !y.is_empty() && !x.iter().any(|word| y.binary_search(word).is_ok())
}

fn say_two_things(said: &[Said; 2], i: usize, j: usize) -> bool {
    nothing_shared(&said[0].words[i], &said[1].words[j])
}

/// The only words two slides share are in a line or two that both have as they
/// are, and the others say two things: a line that stands on many slides, or
/// `Part 7` under two titles.
fn share_lines_only(decks: [&Presentation; 2], items: [&[Item]; 2], i: usize, j: usize) -> bool {
    let mut lines: Vec<u64> = items[0][i].tokens.clone();
    lines.dedup();
    if lines.iter().filter(|line| items[1][j].tokens.binary_search(line).is_ok()).count() > 2 {
        return false;
    }
    let own = |slide: &Slide, other: &Item| {
        let shared = |p: &&Paragraph| other.tokens.binary_search(&hash(&normalize(&p.compared()))).is_ok();
        vocabulary(paragraphs(slide).filter(|p| !shared(p)))
    };
    nothing_shared(&own(&decks[0].slides[i], &items[1][j]), &own(&decks[1].slides[j], &items[0][i]))
}

/// What the slides of a deck say.
struct Said {
    /// The [`vocabulary`] of each.
    words: Vec<Vec<u64>>,
    /// The pairs of characters in each title, sorted. Not every script has
    /// spaces between its words.
    titles: Vec<Vec<u64>>,
    /// The paragraphs without a word in them, as [`content_tokens`] has them.
    numbers: HashSet<u64>,
}

impl Said {
    fn read(deck: &Presentation) -> Self {
        let title = |slide: &Slide| {
            let title: Vec<char> = normalize(&title_of(slide).unwrap_or_default()).chars().collect();
            let mut pairs: Vec<u64> = title.windows(2).map(|w| u64::from(w[0]) << 32 | u64::from(w[1])).collect();
            pairs.sort_unstable();
            pairs.dedup();
            pairs
        };
        let numbers = deck.slides.iter().flat_map(paragraphs).map(|p| normalize(&p.compared()));
        Self {
            words: deck.slides.iter().map(|slide| vocabulary(paragraphs(slide))).collect(),
            titles: deck.slides.iter().map(title).collect(),
            numbers: numbers.filter(|text| !text.contains(char::is_alphabetic)).map(|text| hash(&text)).collect(),
        }
    }
}

/// How alike the titles of two slides are, 0 to 1, if both have one.
fn titles_alike(said: &[Said; 2], i: usize, j: usize) -> Option<f64> {
    let (x, y) = (&said[0].titles[i], &said[1].titles[j]);
    let shared = x.iter().filter(|pair| y.binary_search(pair).is_ok()).count();
    (!x.is_empty() && !y.is_empty()).then(|| 2.0 * shared as f64 / (x.len() + y.len()) as f64)
}

/// The pairs of slides that say different things and only look alike: they
/// have words and share none, and whatever else they share is a picture that
/// other slides have too, or one number. The headings of two sections are such.
fn only_dressed_alike(items: [&[Item]; 2], pairs: &[(usize, usize)], said: &[Said; 2]) -> HashSet<(usize, usize)> {
    let mut on: [HashMap<u64, usize>; 2] = [HashMap::new(), HashMap::new()];
    for (on, items) in on.iter_mut().zip(items) {
        for item in items {
            for token in item.tokens.iter().collect::<HashSet<_>>() {
                *on.entry(*token).or_default() += 1;
            }
        }
    }
    let apart = |&(i, j): &(usize, usize)| {
        let (x, y) = (&items[0][i], &items[1][j]);
        let own = |token: &u64| on.iter().all(|on| on.get(token) == Some(&1)) && y.tokens.binary_search(token).is_ok();
        let (numbers, rest): (Vec<u64>, Vec<u64>) =
            x.tokens.iter().copied().filter(own).partition(|t| said[0].numbers.contains(t));
        say_two_things(said, i, j)
            && titles_alike(said, i, j).is_none_or(|alike| alike < MIN_SIMILARITY)
            && rest.is_empty()
            && numbers.len() <= 1
    };
    pairs.iter().copied().filter(apart).collect()
}

/// Slides left on both sides that PowerPoint gave one id, which nothing else in
/// either deck has. One whose every word gave way to another is another slide,
/// for which an old one was used again.
fn by_creation_id(decks: [&Presentation; 2], m: &Matching, said: &[Said; 2]) -> Pairs {
    let at = decks.map(|deck| {
        let mut at: BTreeMap<&str, Option<usize>> = BTreeMap::new();
        for (i, slide) in deck.slides.iter().enumerate() {
            if let Some(id) = &slide.creation_id {
                at.entry(id).and_modify(|i| *i = None).or_insert(Some(i));
            }
        }
        at
    });
    let both = at[0].iter().filter_map(|(id, i)| Some(((*i)?, (*at[1].get(id)?)?)));
    let free = both.filter(|&(i, j)| !m.paired[0][i] && !m.paired[1][j]);
    free.filter(|&(i, j)| !say_two_things(said, i, j) || titles_alike(said, i, j).is_some_and(|alike| alike > 0.25))
        .collect()
}

/// The most times two slides are met over a word they share. Beyond it the
/// words that stand on most slides, which tell the least, are left out.
const MAX_MEETINGS: usize = 4_000_000;

/// Two slides that share a word few others have, and are each other's first
/// choice by so much, need no more than this in common: a short title of which
/// half was rewritten.
const FIRST_CHOICE: f64 = 0.3;
const AHEAD: f64 = 0.05;

/// Pairs the slides left on both sides that share a word, best first: by how
/// many of their words are the same, each for as much as few slides have it, by
/// these and their titles, or by whole paragraphs, whatever their titles.
fn by_words(decks: [&Presentation; 2], items: [&[Item]; 2], m: &Matching, said: &[Said; 2]) -> Pairs {
    let free = [m.free(0), m.free(1)];
    let mut on: BTreeMap<u64, [Vec<usize>; 2]> = BTreeMap::new();
    for side in 0..2 {
        for (n, &i) in free[side].iter().enumerate() {
            for &word in &said[side].words[i] {
                on.entry(word).or_default()[side].push(n);
            }
        }
    }
    let mut on: Vec<(u64, [Vec<usize>; 2])> = on.into_iter().collect();
    on.sort_by_key(|(_, [a, b])| a.len() * b.len());
    let mut met = 0;
    on.retain(|(_, [a, b])| {
        met += a.len() * b.len();
        met <= MAX_MEETINGS
    });
    // On how many slides of a deck a word is, paired ones too. One that is on
    // each of them tells as little as it does.
    let slides_with = said.each_ref().map(|said| {
        let mut with: HashMap<u64, usize> = HashMap::new();
        said.words.iter().flatten().for_each(|word| *with.entry(*word).or_default() += 1);
        with
    });
    let most = |word: u64| slides_with.iter().map(|with| with.get(&word).map_or(0, |n| *n)).max().unwrap_or(0);
    let on: Vec<(usize, [Vec<usize>; 2])> = on.into_iter().map(|(word, slides)| (most(word), slides)).collect();
    let few = (items[0].len().min(items[1].len()) / 8).max(2);
    let mut size = [0, 1].map(|side| vec![0.0_f64; free[side].len()]);
    let mut words_of: Vec<Vec<usize>> = vec![Vec::new(); free[0].len()];
    for (word, (most, slides)) in on.iter().enumerate() {
        for (size, slides) in size.iter_mut().zip(slides) {
            for &n in slides {
                size[n] += 1.0 / *most as f64;
            }
        }
        slides[0].iter().for_each(|&n| words_of[n].push(word));
    }
    // The best and the second best that each slide met, and how many are as
    // good as the best.
    let mut best = [0, 1].map(|side| vec![(0.0_f64, 0.0_f64, 0_usize); free[side].len()]);
    let mut found: Vec<(f64, usize, usize, bool)> = Vec::new();
    let mut shared = vec![(0.0_f64, false); free[1].len()];
    for n in 0..free[0].len() {
        let mut met = Vec::new();
        for &word in &words_of[n] {
            let (most, slides) = &on[word];
            for &k in &slides[1] {
                if shared[k].0 == 0.0 {
                    met.push(k);
                }
                shared[k] = (shared[k].0 + 1.0 / *most as f64, shared[k].1 || *most <= few);
            }
        }
        for k in met {
            let (both, rare) = std::mem::take(&mut shared[k]);
            let words = both / (size[0][n] + size[1][k] - both);
            let (i, j) = (free[0][n], free[1][k]);
            let titles = titles_alike(said, i, j).unwrap_or(0.0);
            let untitled = |item: &Item| Item { key: None, tokens: item.tokens.clone(), shape: 0 };
            let paragraphs = align::similarity(&untitled(&items[0][i]), &untitled(&items[1][j]));
            let alike = words.max(words.midpoint(titles)).max(paragraphs);
            // Whole paragraphs had their say before.
            if alike >= FIRST_CHOICE && titles < MIN_SIMILARITY && share_lines_only(decks, items, i, j) {
                continue;
            }
            for (side, slide) in [n, k].into_iter().enumerate() {
                let (first, second, ties) = best[side][slide];
                best[side][slide] = match alike.total_cmp(&first) {
                    Ordering::Greater => (alike, first, 1),
                    Ordering::Equal => (first, first, ties + 1),
                    Ordering::Less => (first, second.max(alike), ties),
                };
            }
            if alike >= if rare { FIRST_CHOICE } else { MIN_SIMILARITY } {
                found.push((alike, n, k, rare));
            }
        }
    }
    found.retain(|&(alike, n, k, _)| {
        let (x, y) = (best[0][n], best[1][k]);
        let ahead = |(first, second, _): (f64, f64, usize)| alike >= first && alike - second >= AHEAD;
        // Of two that are as good as each other neither is the one, unless
        // there are as many of them on the other side.
        let settled = alike < x.0 || alike < y.0 || x.2 == y.2;
        if alike >= MIN_SIMILARITY { settled } else { ahead(x) && ahead(y) }
    });
    found.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    found.into_iter().map(|(_, n, k, _)| (free[0][n], free[1][k])).collect()
}

/// So few different words are a caption, and no text of its own.
const CAPTION: usize = 2;

/// Pairs slides that say next to nothing by where they stand and what they
/// show: between two pairs, with as many slides between them on either side,
/// the k-th with the k-th, if they are on one layout and have the same kinds of
/// shapes in the same places.
fn by_neighbours(decks: [&Presentation; 2], items: [&[Item]; 2], m: &Matching, said: &[Said; 2]) -> Pairs {
    let to: HashMap<usize, usize> = m.pairs.iter().copied().collect();
    let (n, len) = (items[0].len(), items[1].len());
    let mut out = Vec::new();
    // The start and the end of the decks are neighbours too.
    let mut i = 0;
    while i < n {
        if m.paired[0][i] {
            i += 1;
            continue;
        }
        let end = (i..n).find(|&k| m.paired[0][k]).unwrap_or(n);
        let from = if i == 0 { 0 } else { to[&(i - 1)] + 1 };
        let until = if end == n { len } else { to[&end] };
        if until.checked_sub(from) == Some(end - i) && (from..until).all(|j| !m.paired[1][j]) {
            out.extend((i..end).zip(from..until).filter(|&(i, j)| {
                let few = said[0].words[i].len().max(said[1].words[j].len()) <= CAPTION;
                few && !say_two_things(said, i, j)
                    && items[0][i].shape == items[1][j].shape
                    && drawn_alike(&decks[0].slides[i], &decks[1].slides[j])
            }));
        }
        i = end;
    }
    out
}

/// At least half of what two slides show besides their titles is of one kind
/// in one place, or of one kind, id, and name.
fn drawn_alike(a: &Slide, b: &Slide) -> bool {
    let [x, y] = [a, b].map(|slide| {
        let shapes = placed(&slide.shapes).into_iter();
        let counts = |s: &Shape| s.kind != ShapeKind::Group && !is_running_placeholder(s) && !is_title(s);
        shapes.filter(|(s, _)| counts(s)).collect::<Vec<_>>()
    });
    // A slide of more shapes has words, or is none that this can tell.
    if x.is_empty() || y.is_empty() || x.len() * y.len() > 1_000_000 {
        return false;
    }
    let mut free = vec![true; y.len()];
    let mut same = 0;
    for (s, at) in &x {
        let found = y.iter().enumerate().position(|(k, (t, to))| {
            let named = s.id.is_some() && s.id == t.id && s.name == t.name;
            let placed = at.zip(*to).is_some_and(|(p, q)| p.overlap(&q) >= super::shapes::OVERLAPS);
            free[k] && s.kind == t.kind && (named || placed)
        });
        if let Some(k) = found {
            free[k] = false;
            same += 1;
        }
    }
    2 * same * 2 >= x.len() + y.len()
}
