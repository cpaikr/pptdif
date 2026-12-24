//! A second pass for rewrites. Existing pairs are anchors, never candidates.
//! Rank both ways, with a gap to the runner-up: a repeated table or two
//! plausible successors should stay separate rather than win by file order.

use std::collections::{HashMap, HashSet};

use crate::model::{Paragraph, Presentation, RunKind, Slide};

use super::{Work, fnv, hash, normalize};

// Cap normalized input bytes and the total cost of meeting over fragments.
// Two decks of 500 dense slides, all written anew, stay well below both.
const MAX_BYTES: usize = 8_000_000;
const MAX_STEPS: usize = 400_000_000;

#[derive(Default)]
struct Profile {
    prose: Vec<u64>,
    outside: Vec<u64>,
    has_table: bool,
    grids: Vec<super::grid::Signature>,
    table: Vec<u64>,
    origins: HashMap<u64, u64>,
    divider: Option<(u64, u64)>,
    short_heading: bool,
    section: Option<u64>,
}

fn words_only(p: &Paragraph) -> String {
    let mut text = String::new();
    for run in &p.runs {
        if run.kind == RunKind::Text {
            text.push_str(&run.text);
        } else {
            text.push(' ');
        }
    }
    normalize(&text)
}

// Short windows work across word boundaries and for scripts without spaces.
// Use longer windows in ASCII to suppress accidental overlaps in small alphabets.
fn fragments(text: &str, mut add: impl FnMut(u64)) {
    let mut prev = [0_u64; 2];
    for c in text.chars() {
        if !c.is_alphabetic() {
            prev = [0; 2];
            continue;
        }
        let current = u64::from(c);
        if prev[1] != 0 && (!c.is_ascii() || prev[0] != 0) {
            let first = if c.is_ascii() { prev[0] } else { 0 };
            add((first << 42) | (prev[1] << 21) | current);
        }
        prev = [prev[1], current];
    }
}

fn profile(slide: &Slide, remaining: &mut usize) -> Option<Profile> {
    let mut out = Profile::default();
    let mut labels = 0;
    let mut titled = false;
    for s in slide.all_shapes() {
        let kind = s.placeholder.as_ref().map(|ph| ph.kind.as_str());
        if super::is_running_placeholder(s) {
            continue;
        }
        for p in s.text.iter().flatten() {
            let text = words_only(p);
            if text.is_empty() {
                continue;
            }
            *remaining = remaining.checked_sub(text.len())?;
            fragments(&text, |g| out.outside.push(g));
            if matches!(kind, Some("title" | "ctrTitle")) {
                titled = true;
            } else {
                labels += 1;
                let prefix = text.trim_end_matches(char::is_numeric);
                if prefix.len() < text.len() && prefix.chars().any(char::is_alphabetic) && text.chars().count() <= 24 {
                    out.divider = Some((hash(prefix), hash(&text)));
                }
            }
        }
        if let Some(table) = &s.table {
            out.has_table = true;
            out.grids.push(super::grid::Signature::read(table));
            for (row, cells) in table.rows.iter().enumerate() {
                for (col, cell) in cells.iter().enumerate() {
                    for p in &cell.text {
                        let text = words_only(p);
                        *remaining = remaining.checked_sub(text.len())?;
                        let start = out.table.len();
                        fragments(&text, |g| {
                            out.prose.push(g);
                            // The corner usually only describes the unit or column type.
                            if (col == 0) != (row == 0) {
                                out.table.push(g | (u64::from(col == 0) << 63));
                            }
                        });
                        // Exact short entries (part numbers, names, dates) are
                        // extra evidence. Pure measured amounts are volatile.
                        if (row != 0 || col != 0)
                            && (4..=48).contains(&text.len())
                            && text.chars().any(|c| c.is_alphabetic() || c == '-')
                        {
                            out.table.push(fnv(&[b"cell", text.as_bytes()]));
                        }
                        let source = hash(&text);
                        for &key in &out.table[start..] {
                            out.origins.entry(key).or_insert(source);
                        }
                    }
                }
            }
        }
    }
    out.short_heading = titled && labels == 1 && !out.has_table && out.outside.len() < 100;
    if !titled || labels != 1 || out.has_table {
        out.divider = None;
    }
    out.prose.extend(&out.outside);
    for values in [&mut out.prose, &mut out.table, &mut out.outside] {
        values.sort_unstable();
        values.dedup();
    }
    Some(out)
}

fn profiles(deck: &Presentation, remaining: &mut usize) -> Option<Vec<Profile>> {
    let mut sections = HashMap::new();
    for section in &deck.sections {
        let name = normalize(&section.name);
        if !name.is_empty() {
            let key = hash(&name);
            for id in &section.slide_ids {
                sections.insert(*id, key);
            }
        }
    }
    let mut profiles = deck
        .slides
        .iter()
        .map(|s| {
            let mut p = profile(s, remaining)?;
            p.section = sections.get(&s.id).copied();
            Some(p)
        })
        .collect::<Option<Vec<_>>>()?;
    // A number in an ordinary caption is not enough. Look for a family
    // of short labels with different numbers in the same deck.
    let mut markers = HashMap::<_, HashSet<_>>::new();
    for (prefix, key) in profiles.iter().filter_map(|p| p.divider) {
        markers.entry(prefix).or_default().insert(key);
    }
    for p in &mut profiles {
        p.divider = p.divider.filter(|(prefix, _)| markers[prefix].len() > 1);
    }
    // An unnumbered appendix can end the last numbered block.
    let layouts: HashSet<_> = profiles
        .iter()
        .zip(&deck.slides)
        .filter(|(p, _)| p.divider.is_some())
        .filter_map(|(_, s)| s.layout.as_deref())
        .collect();
    for (p, s) in profiles.iter_mut().zip(&deck.slides) {
        p.short_heading &= s.layout.as_deref().is_some_and(|v| layouts.contains(v));
    }
    Some(profiles)
}

// A single long heading can generate many overlapping fragments. Require
// evidence from different cells on both sides before relying on a table.
fn distinct_cells(a: &Profile, b: &Profile) -> bool {
    let mut first = None;
    a.table.iter().filter(|key| b.origins.contains_key(key)).any(|key| {
        let source = a.origins[key];
        *first.get_or_insert(source) != source
    })
}

/// The slides of one deck by the fragments they hold.
struct Index<'p> {
    /// The squared length of each slide's vector, which weighs its fragments.
    lengths: Vec<f64>,
    holding: HashMap<u64, Vec<usize>>,
    tokens: Vec<&'p [u64]>,
}

impl<'p> Index<'p> {
    fn new(tokens: Vec<&'p [u64]>, weights: &HashMap<u64, f64>) -> Self {
        let mut holding: HashMap<u64, Vec<usize>> = HashMap::new();
        for (i, tokens) in tokens.iter().enumerate() {
            for &token in *tokens {
                holding.entry(token).or_default().push(i);
            }
        }
        let length = |tokens: &&[u64]| tokens.iter().map(|t| weights[t]).sum::<f64>().sqrt();
        Self { lengths: tokens.iter().map(length).collect(), holding, tokens }
    }

    /// How often slide `i` of `other` meets a slide of this deck.
    fn meetings(&self, other: &Self, i: usize) -> usize {
        other.tokens[i].iter().filter_map(|t| self.holding.get(t)).map(Vec::len).sum()
    }

    /// How alike slide `i` of `other` is to each slide of this deck that has
    /// `least` fragments in common with it, as a cosine.
    fn alike(&self, other: &Self, i: usize, weights: &HashMap<u64, f64>, least: usize) -> Vec<(usize, f64)> {
        let mut scores = vec![(0_usize, 0.0_f64); self.tokens.len()];
        for token in other.tokens[i] {
            let weight = weights[token];
            for &j in self.holding.get(token).into_iter().flatten() {
                scores[j].0 += 1;
                scores[j].1 += weight;
            }
        }
        let shared = scores.into_iter().enumerate().filter(|(_, (count, _))| *count >= least);
        shared.map(|(j, (_, dot))| (j, dot / (other.lengths[i] * self.lengths[j]))).collect()
    }
}

#[derive(Default)]
struct Rank {
    index: usize,
    best: f64,
    second: f64,
}

impl Rank {
    fn see(&mut self, index: usize, score: f64) {
        if score > self.best {
            self.second = self.best;
            self.best = score;
            self.index = index;
        } else {
            self.second = self.second.max(score);
        }
    }
    fn winner(&self, floor: f64) -> Option<usize> {
        (self.best >= floor && self.best - self.second >= 0.04).then_some(self.index)
    }
}

fn evidence(
    left: &[Profile],
    right: &[Profile],
    anchors: &HashSet<(usize, usize)>,
    table: bool,
    alternatives: &mut Vec<(usize, usize)>,
    steps: &mut usize,
) -> Option<Vec<(usize, usize)>> {
    let select: fn(&Profile) -> &[u64] = if table { |p| &p.table } else { |p| &p.prose };
    let mut weights = HashMap::<u64, f64>::new();
    for p in left.iter().chain(right) {
        for &key in select(p) {
            *weights.entry(key).or_default() += 1.0;
        }
    }
    let count = (left.len() + right.len()) as f64;
    // Smooth small samples so that shared terms in a two-slide comparison
    // still carry weight. Common deck-wide boilerplate contributes little.
    for freq in weights.values_mut() {
        *freq = ((count + 1.0) / (*freq + 1.0)).ln().max(1.0 / count.sqrt()).powi(2);
    }
    let [base, other] = [left, right].map(|ps| Index::new(ps.iter().map(select).collect(), &weights));
    let mut rows: Vec<_> = left.iter().map(|_| Rank::default()).collect();
    let mut cols: Vec<_> = right.iter().map(|_| Rank::default()).collect();
    let (used_a, used_b): (HashSet<usize>, HashSet<usize>) = anchors.iter().copied().unzip();
    let free = |len: usize, used: &HashSet<usize>| (0..len).filter(|i| !used.contains(i)).collect::<Vec<_>>();
    let (free_a, free_b) = (free(left.len(), &used_a), free(right.len(), &used_b));
    let cost = free_a.iter().map(|&i| other.meetings(&base, i) + right.len()).sum::<usize>()
        + free_b.iter().map(|&j| base.meetings(&other, j) + left.len()).sum::<usize>();
    *steps = steps.checked_sub(cost)?;
    let mut see = |i: usize, j: usize, mut score: f64| {
        if anchors.contains(&(i + 1, j + 1)) || (i > 0 && j > 0 && anchors.contains(&(i - 1, j - 1))) {
            score += 0.03;
        }
        if left[i].section.is_some() && left[i].section == right[j].section {
            score += 0.015;
        }
        if score >= (if table { 0.14 } else { 0.12 })
            && left[i].has_table
            && right[j].has_table
            && alternatives.len() < 4096
            && distinct_cells(&left[i], &right[j])
            && distinct_cells(&right[j], &left[i])
        {
            alternatives.push((i, j));
        }
        rows[i].see(j, score);
        cols[j].see(i, score);
    };
    // Compare a slide without a partner even with those that have one. An
    // already paired page can be a better explanation for a duplicate than
    // another unpaired page.
    let least = if table { 4 } else { 7 };
    for &i in &free_a {
        for (j, score) in other.alike(&base, i, &weights, least) {
            see(i, j, score);
        }
    }
    for &j in &free_b {
        for (i, score) in base.alike(&other, j, &weights, least) {
            if used_a.contains(&i) {
                see(i, j, score);
            }
        }
    }
    // Small decks offer fewer competitors to expose boilerplate.
    let floor = (1.0 / count.sqrt()).clamp(if table { 0.20 } else { 0.16 }, 0.48);
    let found = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let j = row.winner(floor)?;
            if cols[j].winner(floor) != Some(i) {
                return None;
            }
            let (x, y) = (&left[i], &right[j]);
            // Cell text also feeds the general score. Without independent
            // narrative evidence the same multiple-cell guard must apply.
            let relies_on_table = table
                || (x.has_table
                    && y.has_table
                    && x.outside.iter().filter(|key| y.outside.binary_search(key).is_ok()).take(4).count() < 4);
            if relies_on_table && !(distinct_cells(x, y) && distinct_cells(y, x)) {
                return None;
            }
            Some((i, j))
        })
        .collect();
    Some(found)
}

pub(super) fn infer(
    a: &Presentation,
    b: &Presentation,
    pairs: &[(usize, usize)],
    alternatives: &mut Vec<(usize, usize)>,
    work: &mut Work,
) -> Vec<(usize, usize)> {
    let (n, m) = (a.slides.len(), b.slides.len());
    if n == 0 || m == 0 || (pairs.len() == n && n == m) {
        return Vec::new();
    }
    let (mut bytes, mut steps) = (MAX_BYTES, MAX_STEPS);
    // With a partner for each slide of one deck, only hints are left to find.
    let may_find = pairs.len() < n.min(m);
    let Some((left, right)) = profiles(a, &mut bytes).zip(profiles(b, &mut bytes)) else {
        work.rewrites_unchecked = may_find;
        return Vec::new();
    };
    let mut used_a: HashSet<_> = pairs.iter().map(|p| p.0).collect();
    let mut used_b: HashSet<_> = pairs.iter().map(|p| p.1).collect();
    let mut anchors: HashSet<_> = pairs.iter().copied().collect();
    let mut result = Vec::new();
    for table in [false, true] {
        let Some(found) = evidence(&left, &right, &anchors, table, alternatives, &mut steps) else {
            work.rewrites_unchecked = may_find;
            break;
        };
        for (i, j) in found {
            if !used_a.contains(&i) && !used_b.contains(&j) {
                used_a.insert(i);
                used_b.insert(j);
                result.push((i, j));
                anchors.insert((i, j));
            }
        }
    }
    contextual(&left, &right, &mut anchors, &mut result, work);
    dividers(a, b, &left, &right, &anchors, &mut result);
    // Related slides are local review hints only. One endpoint must remain unmatched.
    let (ma, mb): (HashMap<_, _>, HashMap<_, _>) =
        (anchors.iter().copied().collect(), anchors.iter().map(|&(i, j)| (j, i)).collect());
    alternatives.sort_unstable();
    alternatives.dedup();
    alternatives.retain(|&(i, j)| match (ma.get(&i), mb.get(&j)) {
        (Some(&other), None) => j.abs_diff(other) == 1,
        (None, Some(&base)) => i.abs_diff(base) == 1,
        _ => false,
    });
    result
}

// Use the block between numbered dividers as context. A matching number
// is evidence of location only, never sufficient to pair a body slide.
fn blocks(ps: &[Profile]) -> Vec<Option<(u64, u64)>> {
    let mut marker = None;
    ps.iter()
        .map(|p| {
            if p.short_heading || p.divider.is_some() {
                marker = p.divider;
            }
            marker
        })
        .collect()
}

fn contextual(
    left: &[Profile],
    right: &[Profile],
    anchors: &mut HashSet<(usize, usize)>,
    result: &mut Vec<(usize, usize)>,
    work: &mut Work,
) {
    let (la, lb) = (blocks(left), blocks(right));
    let mut rows: Vec<_> = left.iter().map(|_| Rank::default()).collect();
    let mut cols: Vec<_> = right.iter().map(|_| Rank::default()).collect();
    let (used_a, used_b): (HashSet<_>, HashSet<_>) = anchors.iter().copied().unzip();
    let mut budget = MAX_STEPS;
    for (i, x) in left.iter().enumerate().filter(|(_, x)| x.has_table) {
        let may = |j: &usize| !used_a.contains(&i) || !used_b.contains(j);
        for (j, y) in right.iter().enumerate().filter(|(j, y)| y.has_table && may(j)) {
            let same = la[i].is_some() && la[i] == lb[j];
            let mut score = 0.0_f64;
            for a in &x.grids {
                for b in &y.grids {
                    let Some(rest) = budget.checked_sub(a.cost(b)) else {
                        work.rewrites_unchecked = true;
                        return;
                    };
                    budget = rest;
                    let e = a.evidence(b);
                    let identifier = e.ids >= 2 && e.headings >= 1;
                    let supported = e.common >= 2 && (e.exact > 0 || e.numbers > 0 || e.headings > 0);
                    let quantities = e.numbers >= 3 && e.common + e.headings > 0;
                    if !(identifier || quantities || (same && supported)) {
                        continue;
                    }
                    let mut strength = 0.04 * e.common.min(5) as f64
                        + 0.025 * e.exact.min(4) as f64
                        + 0.045 * e.headings.min(3) as f64
                        + 0.022 * e.numbers.min(4) as f64;
                    if identifier {
                        strength += 0.22;
                    }
                    if same {
                        strength += 0.12;
                        if e.headings >= 2 {
                            strength += 0.08;
                        }
                    }
                    if quantities && e.exact > 0 && same {
                        strength += 0.08;
                    }
                    score = score.max(strength);
                }
            }
            rows[i].see(j, score);
            cols[j].see(i, score);
        }
    }
    for (i, row) in rows.iter().enumerate() {
        if let Some(j) = row.winner(0.22)
            && cols[j].winner(0.22) == Some(i)
            && !used_a.contains(&i)
            && !used_b.contains(&j)
        {
            result.push((i, j));
            anchors.insert((i, j));
        }
    }
}

fn dividers(
    a: &Presentation,
    b: &Presentation,
    left: &[Profile],
    right: &[Profile],
    anchors: &HashSet<(usize, usize)>,
    result: &mut Vec<(usize, usize)>,
) {
    let (used_a, used_b): (HashSet<_>, HashSet<_>) = anchors.iter().copied().unzip();
    let unique = |ps: &[Profile]| {
        let mut seen = HashMap::new();
        for (i, p) in ps.iter().enumerate() {
            if let Some(key) = p.divider {
                seen.entry(key).and_modify(|v| *v = None).or_insert(Some(i));
            }
        }
        seen
    };
    let (ma, mb) = (unique(left), unique(right));
    let mut found = Vec::new();
    for (key, ix) in &ma {
        let (Some(i), Some(Some(j))) = (*ix, mb.get(key).copied()) else {
            continue;
        };
        if used_a.contains(&i) || used_b.contains(&j) || a.slides[i].layout != b.slides[j].layout {
            continue;
        }
        let before = (ma.len().min(mb.len()) < 3
            || (!left[..i].iter().any(|p| p.divider.is_some()) && !right[..j].iter().any(|p| p.divider.is_some())))
            && i >= 2
            && j >= 2
            && anchors.contains(&(i - 1, j - 1))
            && anchors.contains(&(i - 2, j - 2));
        let after =
            anchors.contains(&(i + 1, j + 1)) && (anchors.contains(&(i + 2, j + 2)) || ma.len().min(mb.len()) >= 3);
        let inside = |ps: &[Profile], start: usize| {
            start + 1 + ps[start + 1..].iter().take_while(|p| p.divider.is_none()).count()
        };
        let (end_a, end_b) = (inside(left, i), inside(right, j));
        let following = anchors.iter().any(|&(x, y)| {
            x > i
                && x < end_a
                && y > j
                && y < end_b
                && (left[x].has_table || left[x].outside.len() > 60)
                && (right[y].has_table || right[y].outside.len() > 60)
        });
        if before || after || (ma.len().min(mb.len()) >= 3 && following) {
            found.push((i, j));
        }
    }
    // A short intervening section with translated headings can be bounded
    // by two independently aligned headings. Require shared body text too.
    let mut boundaries = anchors.clone();
    boundaries.extend(&found);
    let limits = |ps: &[Profile], i: usize| {
        let prev = ps[..i].iter().rposition(|p| p.divider.is_some())?;
        let next = i + 1 + ps[i + 1..].iter().position(|p| p.divider.is_some())?;
        Some((prev, next))
    };
    for (key, ix) in &ma {
        let (Some(i), Some(Some(j))) = (*ix, mb.get(key).copied()) else {
            continue;
        };
        if used_a.contains(&i)
            || used_b.contains(&j)
            || boundaries.contains(&(i, j))
            || a.slides[i].layout != b.slides[j].layout
        {
            continue;
        }
        if let (Some((p, q)), Some((r, s))) = (limits(left, i), limits(right, j))
            && boundaries.contains(&(p, r))
            && boundaries.contains(&(q, s))
        {
            let content = |ps: &[Profile]| ps.iter().flat_map(|p| p.outside.iter().copied()).collect::<HashSet<_>>();
            if content(&left[i + 1..q]).intersection(&content(&right[j + 1..s])).count() >= 12 {
                found.push((i, j));
            }
        }
    }
    let (used_a, used_b): (HashSet<_>, HashSet<_>) = anchors.iter().chain(&found).copied().unzip();
    // A final unnumbered divider can be paired with a numbered one
    // where its first content page and a later page both still align.
    for &(x, y) in anchors {
        if x == 0 || y == 0 {
            continue;
        }
        let (i, j) = (x - 1, y - 1);
        if left[i].short_heading
            && right[j].short_heading
            && (left[i].divider.is_some() ^ right[j].divider.is_some())
            && a.slides[i].layout == b.slides[j].layout
            && !used_a.contains(&i)
            && !used_b.contains(&j)
            && anchors.contains(&(x + 1, y + 1))
        {
            found.push((i, j));
        }
    }
    result.extend(found);
}
