//! What two paired paragraphs differ in besides their words: the links on
//! them, and the formatting of what both say and of words that gave way to
//! others.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use dif_core::textdiff::{Marker, Marks, Part};
use serde_json::{Value, json};

use super::values::{Names, below};
use super::{Change, Kind, Property, ShapeRef, Side, changed};
use crate::model::{Format, LevelStyle, Levels, Paragraph, Run, RunKind};

/// The names of links on text. They belong to what a paragraph says, not to
/// how it looks.
const LINKS: [&str; 2] = ["link", "hoverLink"];

/// Two paragraphs of a pair, by index, and where both say the same.
pub(super) struct ParagraphPair {
    pub(super) base: usize,
    pub(super) other: usize,
    pub(super) shared: Shared,
}

/// Where two paragraphs say the same.
pub(super) enum Shared {
    /// They do throughout, a field counting as its kind.
    All,
    /// Stretches, each where it starts in either text as shown and how long
    /// it is, in UTF-16 units.
    Some(Vec<(u32, u32, u32)>),
}

impl Shared {
    /// What the marks of a changed text call the same. A text too different
    /// for marks shares nothing.
    pub(super) fn of(marks: Option<&Marks>) -> Self {
        let mut shared = Vec::new();
        // Where the other's text has got to: marks give the base's place.
        let mut other = 0;
        for &(part, start, end) in marks.iter().flat_map(|m| &m.0) {
            match part {
                Part::Same => {
                    shared.push((start, other, end - start));
                    other += end - start;
                }
                Part::Added => other = end,
                Part::Removed => {}
            }
        }
        Self::Some(shared)
    }
}

/// The marks of the same two texts with the sides exchanged.
pub(super) fn mirrored(marks: Marks) -> Marks {
    let mut out = Vec::with_capacity(marks.0.len());
    // What one change removed and added, held until its end, since the
    // removed part comes first.
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    let mut other = 0;
    for (part, start, end) in marks.0 {
        match part {
            Part::Removed => added.push((Part::Added, start, end)),
            Part::Added => {
                removed.push((Part::Removed, start, end));
                other = end;
            }
            Part::Same => {
                out.append(&mut removed);
                out.append(&mut added);
                out.push((Part::Same, other, other + (end - start)));
                other += end - start;
            }
        }
    }
    out.append(&mut removed);
    out.append(&mut added);
    Marks(out)
}

/// Keep the shared word alignment for links and formatting. For reading
/// Korean, leave common syllables outside an edit (including a particle
/// change or an inserted space). Never trim digits from a changed figure.
pub(super) fn review_marks(change: &mut Change, cells: &mut Marker) {
    if !matches!(change.kind, Kind::Table | Kind::Text | Kind::Notes | Kind::Comment) {
        return;
    }
    let (Some(a), Some(b)) = (&change.base, &change.other) else { return };
    let (Some(x), Some(y)) = (&a.text, &b.text) else { return };
    if x == y || x.is_empty() || y.is_empty() {
        return;
    }
    if matches!(change.kind, Kind::Table | Kind::Comment) {
        change.marks = cells.marks(x, y);
    }
    if !x.contains(|ch| ('가'..='힣').contains(&ch)) {
        return;
    }
    let fallback = change.marks.is_none();
    let parts =
        change.marks.take().unwrap_or_else(|| Marks(vec![(Part::Removed, 0, units(x)), (Part::Added, 0, units(y))]));
    let (a, b) = (x.encode_utf16().collect::<Vec<_>>(), y.encode_utf16().collect::<Vec<_>>());
    let mut out = Vec::new();
    let mut parts = parts.0.into_iter().peekable();
    while let Some((part, mut start, mut end)) = parts.next() {
        let Some(&(Part::Added, mut from, mut to)) = parts.peek().filter(|_| part == Part::Removed) else {
            out.push((part, start, end));
            continue;
        };
        parts.next();
        // Precomposed Hangul syllables each occupy one UTF-16 unit.
        let shared = |i: u32, j: u32| {
            let ch = a[i as usize];
            (0xac00..=0xd7a3).contains(&ch) && ch == b[j as usize]
        };
        let (left, right) = (start, end);
        while start < end && from < to && shared(start, from) {
            start += 1;
            from += 1;
        }
        while start < end && from < to && shared(end - 1, to - 1) {
            end -= 1;
            to -= 1;
        }
        // A short label can share too few whole words for word alignment.
        // Only mark it when a small edit explains the difference.
        if fallback && (start - left + (right - end) < 3 || (end - start).max(to - from) > 2) {
            return;
        }
        for span in
            [(Part::Same, left, start), (Part::Removed, start, end), (Part::Added, from, to), (Part::Same, end, right)]
        {
            if span.1 < span.2 {
                out.push(span);
            }
        }
    }
    change.marks = Some(Marks(out));
}

fn units(text: &str) -> u32 {
    let units = if text.is_ascii() { text.len() } else { text.chars().map(char::len_utf16).sum() };
    u32::try_from(units).unwrap_or(u32::MAX)
}

/// A run's text as shown.
fn run_text(run: &Run) -> &str {
    if run.kind == RunKind::Break { "\n" } else { &run.text }
}

/// A paragraph with its fields by their kind: `Page [slidenum]`.
pub(super) fn with_fields(paragraph: &Paragraph) -> String {
    let piece = |run: &Run| match &run.kind {
        RunKind::Field(kind) => format!("[{kind}]"),
        _ => run_text(run).to_owned(),
    };
    paragraph.runs.iter().map(piece).collect()
}

/// A place in a paragraph, which only goes forward.
struct Cursor<'p> {
    runs: std::slice::Iter<'p, Run>,
    /// The run it is in, and what of its text is ahead.
    run: Option<(&'p Run, &'p str)>,
    /// How much of that text is ahead, and of the paragraph's is passed, in
    /// UTF-16 units.
    left: u32,
    at: u32,
    /// Fields by the text they show, not by their kind.
    shown: bool,
}

impl<'p> Cursor<'p> {
    fn new(paragraph: &'p Paragraph, shown: bool) -> Self {
        Self { runs: paragraph.runs.iter(), run: None, left: 0, at: 0, shown }
    }

    /// The run ahead and how much of it is, unless the paragraph is done.
    fn ahead(&mut self) -> Option<(&'p Run, u32)> {
        while self.left == 0 {
            let run = self.runs.next()?;
            let text = match &run.kind {
                RunKind::Field(kind) if !self.shown => kind,
                _ => run_text(run),
            };
            (self.run, self.left) = (Some((run, text)), units(text));
        }
        self.run.map(|(run, _)| (run, self.left))
    }

    /// Passes at most `most` units of the run ahead. Nothing where they are
    /// half a surrogate pair, which no range of whole characters has.
    fn take(&mut self, most: u32) -> &'p str {
        let Some((run, text)) = self.run else { return "" };
        if most >= self.left {
            self.run = Some((run, ""));
            (self.left, self.at) = (0, self.at + self.left);
            return text;
        }
        let mut taken = 0;
        let end = text.char_indices().find_map(|(i, c)| {
            let next = taken + c.len_utf16() as u32;
            if next > most {
                return Some(i);
            }
            taken = next;
            None
        });
        let (piece, rest) = text.split_at(end.unwrap_or(text.len()));
        self.run = Some((run, rest));
        (self.left, self.at) = (self.left - taken, self.at + taken);
        piece
    }

    /// Passes everything up to `end`, by run.
    fn until(&mut self, end: u32) -> Vec<(&'p Run, &'p str)> {
        let mut out = Vec::new();
        while self.at < end
            && let Some((run, _)) = self.ahead()
        {
            let piece = self.take(end - self.at);
            if piece.is_empty() {
                break;
            }
            out.push((run, piece));
        }
        out
    }
}

/// What two paragraphs are, read as one.
enum Stretch<'p> {
    /// Both say it, each in one run.
    Shared(&'p Run, &'p Run, Cow<'p, str>),
    /// What only one of them says at one place, by run; with something on
    /// both sides the one gave way to the other.
    Apart(Vec<(&'p Run, &'p str)>, Vec<(&'p Run, &'p str)>),
}

/// Goes through two paragraphs, stretch by stretch.
fn walk<'p>(pa: &'p Paragraph, pb: &'p Paragraph, shared: &Shared, mut visit: impl FnMut(Stretch<'p>)) {
    let whole = [(0, 0, u32::MAX)];
    let (shown, ranges) = match shared {
        Shared::All => (false, whole.as_slice()),
        Shared::Some(ranges) => (true, ranges.as_slice()),
    };
    let (mut a, mut b) = (Cursor::new(pa, shown), Cursor::new(pb, shown));
    let end = (u32::MAX, u32::MAX, 0);
    for &(start_a, start_b, length) in ranges.iter().chain(shown.then_some(&end)) {
        let (old, new) = (a.until(start_a), b.until(start_b));
        if !old.is_empty() || !new.is_empty() {
            visit(Stretch::Apart(old, new));
        }
        let mut left = length;
        while left > 0 {
            let (Some((x, in_a)), Some((y, in_b))) = (a.ahead(), b.ahead()) else { return };
            let (from_a, from_b) = (a.at, b.at);
            let text = a.take(left.min(in_a).min(in_b));
            b.take(a.at - from_a);
            let passed = b.at - from_b;
            if passed == 0 {
                return;
            }
            left -= passed;
            let by_kind = !shown && matches!(x.kind, RunKind::Field(_));
            visit(Stretch::Shared(x, y, if by_kind { format!("[{text}]").into() } else { text.into() }));
        }
    }
}

// ---------------------------------------------------------------------------
// Links

/// Each link of one kind on a paragraph: what it is on, where that starts,
/// and where it leads.
fn links<'p>(p: &'p Paragraph, name: &str) -> Vec<(String, usize, &'p str)> {
    let mut out: Vec<(String, usize, &str)> = Vec::new();
    let mut at = 0;
    let mut open = false;
    for run in &p.runs {
        let text = run_text(run);
        let to = run.format.get(name);
        match (to, out.last_mut()) {
            (Some(to), Some((on, _, last))) if open && last == to => on.push_str(text),
            (Some(to), _) => out.push((text.to_owned(), at, to)),
            _ => {}
        }
        open = to.is_some();
        at += text.chars().count();
    }
    out
}

/// The links that differ between two paragraphs of a pair: on what both
/// say, or in where they lead. Each reads `here (https://example.com)`, or
/// as its target alone where it is on the whole paragraph.
pub(super) fn link_properties(pa: &Paragraph, pb: &Paragraph, shared: &Shared, names: &Names<'_>) -> Vec<Property> {
    let mut props = Vec::new();
    for name in LINKS {
        let linked = |p: &Paragraph| p.runs.iter().any(|r| r.format.contains_key(name));
        if !linked(pa) && !linked(pb) {
            continue;
        }
        let to = |run: &Run| run.format.get(name).cloned();
        let same = |x: Option<&str>, y: Option<&str>| match (x, y) {
            (Some(x), Some(y)) => names.same(x, y),
            (x, y) => x.is_none() && y.is_none(),
        };
        let sides = [links(pa, name), links(pb, name)];
        let mut differ = matches!(shared, Shared::Some(_))
            && (sides[0].len() != sides[1].len() || sides[0].iter().zip(&sides[1]).any(|(x, y)| !names.same(x.2, y.2)));
        walk(pa, pb, shared, |stretch| {
            if let Stretch::Shared(x, y, _) = stretch {
                differ = differ || !same(to(x).as_deref(), to(y).as_deref());
            }
        });
        if !differ {
            continue;
        }
        let whole = [pa.text(), pb.text()];
        props.extend(Names::told_apart(name.into(), |side, detail| {
            let one = |(on, at, to): &(String, usize, &str)| {
                let to = names.shown(side, to, detail);
                let on = on.trim();
                match (on == whole[side].trim(), detail) {
                    (true, _) => to,
                    (false, 0) => format!("{on} ({to})"),
                    (false, _) => format!("{on} ({to}), from character {}", at + 1),
                }
            };
            let all: Vec<String> = sides[side].iter().map(one).collect();
            if all.is_empty() { Value::Null } else { Value::from(all.join("; ")) }
        }));
    }
    props
}

// ---------------------------------------------------------------------------
// Formatting

/// What the slide itself says about some text: the run's or paragraph's
/// own properties, then its shape's list style at that level. Inherited
/// formatting comes from the layout and master, which compare on their own.
fn local(own: &Format, style: Option<&Levels>, level: u8, pick: fn(&LevelStyle) -> &Format) -> Format {
    let mut out = own.clone();
    if let Some(l) = style.and_then(|s| s.get(usize::from(level).min(8))) {
        crate::inherit::inherit(&mut out, pick(l));
    }
    out
}

/// The effective properties to report: where what the slide writes differs
/// (or every one, when what the shape inherits changed), and the effective
/// values differ.
pub(super) fn local_differences(
    (wa, wb): (&Format, &Format),
    (ea, eb): (&Format, &Format),
    inherited: bool,
    names: &Names<'_>,
) -> Vec<Property> {
    let mut props = names.differences(ea, eb);
    props.retain(|p| inherited || !below(wa, &p.name).eq(below(wb, &p.name)));
    props
}

/// How two shapes' texts are formatted, while one is held against the
/// other: the list styles of the two shapes, and what is known of runs
/// already compared. Runs that say the same share one set of properties, so
/// a long text compares few of them.
struct Formats<'a> {
    styles: (Option<&'a Levels>, Option<&'a Levels>),
    inherited: bool,
    names: &'a Names<'a>,
    known: HashMap<(*const Format, u8, *const Format, u8), usize>,
    /// What each two compared so far differ in.
    differences: Vec<Vec<Property>>,
}

impl Formats<'_> {
    /// The index in `differences` of what two runs differ in.
    fn runs(&mut self, (a, la): (&Run, u8), (b, lb): (&Run, u8)) -> usize {
        let key = (Arc::as_ptr(&a.format), la, Arc::as_ptr(&b.format), lb);
        if let Some(&n) = self.known.get(&key) {
            return n;
        }
        let written =
            (local(&a.format, self.styles.0, la, |l| &l.run), local(&b.format, self.styles.1, lb, |l| &l.run));
        let mut props =
            local_differences((&written.0, &written.1), (&a.effective, &b.effective), self.inherited, self.names);
        props.retain(|p| !LINKS.contains(&p.name.as_ref()));
        self.known.insert(key, self.differences.len());
        self.differences.push(props);
        self.differences.len() - 1
    }

    /// The index of what words and those they gave way to differ in: each
    /// property that all of the old ones have alike, all of the new ones
    /// have alike, and the two have differently. Blanks say nothing, unless
    /// there is nothing else on either side.
    fn replaced(&mut self, (old, la): (&[(&Run, &str)], u8), (new, lb): (&[(&Run, &str)], u8)) -> usize {
        let blank = [old, new].iter().all(|words| words.iter().all(|(_, text)| text.trim().is_empty()));
        let votes = |words: &[(&Run, &str)]| -> Vec<usize> {
            (0..words.len()).filter(|&n| blank || !words[n].1.trim().is_empty()).collect()
        };
        let (old_votes, new_votes) = (votes(old), votes(new));
        let mut agreed = Vec::new();
        if let (Some(&x), Some(&y)) = (old_votes.first(), new_votes.first()) {
            // What each has alike shows against one of the other side.
            let first = self.runs((old[x].0, la), (new[y].0, lb));
            let mut others: Vec<usize> = old_votes.iter().map(|&n| self.runs((old[n].0, la), (new[y].0, lb))).collect();
            others.extend(new_votes.iter().map(|&n| self.runs((old[x].0, la), (new[n].0, lb))).collect::<Vec<_>>());
            others.sort_unstable();
            others.dedup();
            agreed.clone_from(&self.differences[first]);
            agreed.retain(|p| others.iter().all(|&n| self.differences[n].contains(p)));
        }
        self.differences.push(agreed);
        self.differences.len() - 1
    }

    fn paragraphs(&self, pa: &Paragraph, pb: &Paragraph) -> Vec<Property> {
        if pa.format == pb.format && pa.level == pb.level && self.styles.0 == self.styles.1 && !self.inherited {
            return Vec::new();
        }
        let written = |p: &Paragraph, style| local(&p.format, style, p.level, |l| &l.paragraph);
        let written = (written(pa, self.styles.0), written(pb, self.styles.1));
        let mut props =
            local_differences((&written.0, &written.1), (&pa.effective, &pb.effective), self.inherited, self.names);
        if pa.level != pb.level {
            props.insert(0, Property::new("level", json!(pa.level), json!(pb.level)));
        }
        props
    }
}

/// What shows on blank text: a line drawn through or under it, or behind.
const ON_BLANKS: [&str; 3] = ["underline", "strike", "highlight"];

/// A blank paragraph that shows all the same.
pub(super) fn shows_blank(paragraph: &Paragraph) -> bool {
    let shows = |run: &Run| {
        let on = |name: &&str| run.effective.get(*name).is_some_and(|v| v != "none" && v != "noStrike");
        run.kind != RunKind::Break && !run.text.is_empty() && ON_BLANKS.iter().any(on)
    };
    paragraph.runs.iter().any(shows)
}

/// Characters whose formatting differs in the same way.
struct Formatted {
    /// The index of what differs.
    differs: usize,
    /// What each side says there.
    texts: [String; 2],
    blank: bool,
}

/// Formatting changes on paired paragraphs, where what the slide writes
/// differs, with the values in effect: the paragraph's own (level,
/// alignment, bullet), then each stretch of characters whose formatting
/// differs in the same way. Words that gave way to others are held against
/// those. A stretch goes on over other words that changed, which read `…`.
pub(super) fn format_changes(
    (a, ai, ra): (&[Paragraph], usize, &ShapeRef),
    (b, bi, rb): (&[Paragraph], usize, &ShapeRef),
    pairs: &[ParagraphPair],
    styles: (Option<&Levels>, Option<&Levels>),
    inherited: bool,
    names: &Names<'_>,
) -> Vec<Change> {
    let mut formats = Formats { styles, inherited, names, known: HashMap::new(), differences: Vec::new() };
    let mut changes = Vec::new();
    for pair in pairs {
        let (pa, pb) = (&a[pair.base], &b[pair.other]);
        let at = |slide, shape: &ShapeRef, n: usize, text: String| Side {
            paragraph: Some(n + 1),
            text: Some(text),
            ..Side::shape(slide, shape)
        };
        let mut change = |[x, y]: [String; 2], props: Vec<Property>| {
            let (x, y) = (at(ai, ra, pair.base, x), at(bi, rb, pair.other, y));
            changes.push(changed(Kind::Format, x, y, props));
        };
        let props = formats.paragraphs(pa, pb);
        if !props.is_empty() {
            change([pa.text(), pb.text()], props);
        }
        let mut stretches: Vec<Formatted> = Vec::new();
        // The last stretch may go on, and whether something lies between.
        let (mut open, mut over) = (false, false);
        walk(pa, pb, &pair.shared, |stretch| {
            let (differs, texts) = match stretch {
                Stretch::Shared(x, y, text) => {
                    let differs = formats.runs((x, pa.level), (y, pb.level));
                    if formats.differences[differs].is_empty() {
                        (open, over) = (false, false);
                        return;
                    }
                    (differs, [text.clone(), text])
                }
                Stretch::Apart(old, new) => {
                    let differs = formats.replaced((&old, pa.level), (&new, pb.level));
                    if formats.differences[differs].is_empty() {
                        over = true;
                        return;
                    }
                    (differs, [old, new].map(|words| words.iter().map(|(_, text)| *text).collect()))
                }
            };
            let blank = texts.iter().all(|text| text.trim().is_empty());
            match stretches.last_mut() {
                Some(last) if open && formats.differences[last.differs] == formats.differences[differs] => {
                    for (so_far, text) in last.texts.iter_mut().zip(texts) {
                        if over {
                            so_far.push('…');
                        }
                        so_far.push_str(&text);
                    }
                    last.blank &= blank;
                }
                _ => stretches.push(Formatted { differs, texts: texts.map(Cow::into_owned), blank }),
            }
            (open, over) = (true, false);
        });
        for Formatted { differs, texts, blank } in stretches {
            let mut props = formats.differences[differs].clone();
            if blank {
                props.retain(|p| ON_BLANKS.contains(&p.name.as_ref()));
            }
            if !props.is_empty() {
                change(if blank { texts } else { texts.map(|text| text.trim().to_owned()) }, props);
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use dif_core::textdiff::Marker;

    use super::{Shared, mirrored};

    #[test]
    fn marks_mirror_and_give_the_shared_stretches_in_both_texts() {
        let (a, b) = ("The old plan 가나 stays as it is today", "The new long plan 가나 stays as it was, today");
        let mut marker = Marker::default();
        let marks = marker.marks(a, b).expect("alike enough");
        assert_eq!(mirrored(mirrored(marks.clone())), marks);
        assert_eq!(mirrored(marks.clone()), marker.marks(b, a).expect("alike enough"));
        let Shared::Some(shared) = Shared::of(Some(&marks)) else { panic!("ranges") };
        let (ua, ub): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
        assert!(shared.len() > 1);
        for (x, y, n) in shared {
            let range = |start: u32| start as usize..(start + n) as usize;
            assert_eq!(ua[range(x)], ub[range(y)]);
        }
    }
}
