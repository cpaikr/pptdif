//! What two paired paragraphs differ in besides their words: the links on
//! them, and the formatting of what both say.

use std::collections::HashMap;
use std::sync::Arc;

use dif_core::textdiff::{Marks, Part};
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

fn units(text: &str) -> u32 {
    u32::try_from(text.chars().map(char::len_utf16).sum::<usize>()).unwrap_or(u32::MAX)
}

/// A run's text: as shown, or as compared (a field by its kind).
fn run_text(run: &Run, shown: bool) -> std::borrow::Cow<'_, str> {
    match &run.kind {
        RunKind::Break => "\n".into(),
        RunKind::Field(kind) if !shown => format!("\0{kind}\0").into(),
        _ => run.text.as_str().into(),
    }
}

/// A paragraph with its fields by their kind: `Page [slidenum]`.
pub(super) fn with_fields(paragraph: &Paragraph) -> String {
    let piece = |run: &Run| match &run.kind {
        RunKind::Field(kind) => format!("[{kind}]"),
        _ => run_text(run, true).into_owned(),
    };
    paragraph.runs.iter().map(piece).collect()
}

/// Goes through what two paragraphs share, piece by piece: each piece lies
/// in one run on either side. `visit` gets the two runs, the text, and
/// whether it follows on the piece before it in both paragraphs.
fn walk<'p>(
    pa: &'p Paragraph,
    pb: &'p Paragraph,
    shared: &Shared,
    mut visit: impl FnMut(&'p Run, &'p Run, &str, bool),
) {
    let whole = [(0, 0, u32::MAX)];
    let (shown, ranges) = match shared {
        Shared::All => (false, whole.as_slice()),
        Shared::Some(ranges) => (true, ranges.as_slice()),
    };
    // Each side's run and what of it is still ahead.
    let mut a = pa.runs.iter().map(|r| (r, run_text(r, shown)));
    let mut b = pb.runs.iter().map(|r| (r, units(&run_text(r, shown))));
    let (mut in_a, mut in_b) = (a.next(), b.next());
    let (mut at_a, mut at_b) = (0u32, 0u32);
    // Characters of the base's run already passed, in bytes.
    let mut passed = 0;
    for (n, &(start_a, start_b, length)) in ranges.iter().enumerate() {
        let mut follows = n == 0;
        // Up to where the shared stretch starts in the other paragraph.
        while let Some((_, left)) = &mut in_b {
            let step = (*left).min(start_b.saturating_sub(at_b));
            (at_b, *left) = (at_b + step, *left - step);
            if at_b >= start_b && *left > 0 {
                break;
            }
            in_b = b.next();
        }
        let mut length = length;
        while length > 0 {
            let Some((run_a, text)) = &in_a else { return };
            let ahead = &text[passed..];
            if ahead.is_empty() {
                (in_a, passed) = (a.next(), 0);
                continue;
            }
            if at_a < start_a {
                // One character at a time, up to where the stretch starts.
                let c = ahead.chars().next().expect("not empty");
                (at_a, passed) = (at_a + units(c.encode_utf8(&mut [0; 4])), passed + c.len_utf8());
                continue;
            }
            let Some((run_b, left_b)) = &mut in_b else { return };
            if *left_b == 0 {
                in_b = b.next();
                continue;
            }
            // As far as both runs and the stretch go.
            let most = length.min(*left_b);
            let mut taken = 0;
            let end = ahead.char_indices().find_map(|(i, c)| {
                let next = taken + c.len_utf16() as u32;
                if next > most {
                    return Some(i);
                }
                taken = next;
                None
            });
            let piece = &ahead[..end.unwrap_or(ahead.len())];
            if piece.is_empty() {
                // Half a surrogate pair, which no range of whole characters
                // has.
                return;
            }
            visit(run_a, run_b, piece, follows);
            follows = true;
            (length, *left_b) = (length - taken, *left_b - taken);
            (at_a, at_b, passed) = (at_a + taken, at_b + taken, passed + piece.len());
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
        let text = run_text(run, true);
        let to = run.format.get(name);
        match (to, out.last_mut()) {
            (Some(to), Some((on, _, last))) if open && last == to => on.push_str(&text),
            (Some(to), _) => out.push((text.clone().into_owned(), at, to)),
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
        walk(pa, pb, shared, |ra, rb, _, _| differ = differ || !same(to(ra).as_deref(), to(rb).as_deref()));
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

/// Formatting changes on paired paragraphs, where what the slide writes
/// differs, with the values in effect: the paragraph's own (level,
/// alignment, bullet), then each stretch of characters both say whose
/// formatting differs in the same way. In a paragraph whose words changed,
/// a stretch goes on over what changed in it, which reads `…`.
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
        let mut change = |texts: (String, String), props: Vec<Property>| {
            let (x, y) = (at(ai, ra, pair.base, texts.0), at(bi, rb, pair.other, texts.1));
            changes.push(changed(Kind::Format, x, y, props));
        };
        let props = formats.paragraphs(pa, pb);
        if !props.is_empty() {
            change((pa.text(), pb.text()), props);
        }
        // Each with what differs, its text, and whether that is blank.
        let mut stretches: Vec<(usize, String, bool)> = Vec::new();
        let mut open = false;
        walk(pa, pb, &pair.shared, |x, y, text, follows| {
            let n = formats.runs((x, pa.level), (y, pb.level));
            let blank = text.trim().is_empty();
            match stretches.last_mut() {
                Some((last, so_far, so_far_blank)) if open && formats.differences[*last] == formats.differences[n] => {
                    if !follows {
                        so_far.push('…');
                    }
                    so_far.push_str(text);
                    *so_far_blank &= blank;
                }
                _ if !formats.differences[n].is_empty() => stretches.push((n, text.to_owned(), blank)),
                _ => {}
            }
            open = !formats.differences[n].is_empty();
        });
        for (n, text, blank) in stretches {
            let mut props = formats.differences[n].clone();
            if blank {
                props.retain(|p| ON_BLANKS.contains(&p.name.as_ref()));
            }
            let text = if blank { text } else { text.trim().to_owned() };
            if !props.is_empty() {
                change((text.clone(), text), props);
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
