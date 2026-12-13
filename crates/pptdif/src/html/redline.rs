//! A changed paragraph as one text: what both sides share once, with the
//! removed and added words where they sit.

use std::iter::Peekable;
use std::str::Chars;

use crate::textdiff::Marks;

/// How much of an unchanged stretch stays at each of its ends, in
/// characters, and the least it must hide for folding to be worth it.
const CONTEXT: usize = 24;
const MIN_HIDDEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Same,
    Old,
    New,
}

/// One side's text, read in step with its marks.
struct Cursor<'a> {
    chars: Peekable<Chars<'a>>,
    /// Where the next character starts, in UTF-16 code units.
    unit: u32,
    ranges: &'a [(u32, u32)],
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, ranges: &'a [(u32, u32)]) -> Self {
        Self { chars: text.chars().peekable(), unit: 0, ranges }
    }

    fn take(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        self.unit += if c.len_utf16() == 2 { 2 } else { 1 };
        Some(c)
    }

    /// Moves the marked characters that come next into `out`.
    fn take_marked(&mut self, out: &mut String) {
        while self.ranges.iter().any(|&(s, e)| self.unit >= s && self.unit < e) {
            let Some(c) = self.take() else { return };
            out.push(c);
        }
    }
}

/// `base` and `other` woven into one text by their marks. Leaving out the
/// `New` parts gives `base`, leaving out the `Old` parts gives `other`.
///
/// The unmarked text of the two sides is the same except for whitespace: a
/// side marks shared whitespace between two of its own changed words. Such
/// whitespace counts as changed on the side that left it unmarked too.
pub(super) fn weave(base: &str, other: &str, marks: &Marks) -> Vec<(Part, String)> {
    let mut parts: Vec<(Part, String)> = Vec::new();
    let (mut a, mut b) = (Cursor::new(base, &marks.base), Cursor::new(other, &marks.other));
    let (mut old, mut new) = (String::new(), String::new());
    loop {
        a.take_marked(&mut old);
        b.take_marked(&mut new);
        match (a.chars.peek().copied(), b.chars.peek().copied()) {
            (Some(x), Some(y)) if x == y => {
                flush(&mut parts, &mut old, &mut new);
                match parts.last_mut() {
                    Some((Part::Same, text)) => text.push(x),
                    _ => parts.push((Part::Same, x.to_string())),
                }
                a.take();
                b.take();
            }
            (None, None) => break,
            (Some(x), y) if x.is_whitespace() || y.is_none() => old.extend(a.take()),
            _ => new.extend(b.take()),
        }
    }
    flush(&mut parts, &mut old, &mut new);
    parts
}

/// Ends a change: what it removed, then what it added.
fn flush(parts: &mut Vec<(Part, String)>, old: &mut String, new: &mut String) {
    for (part, text) in [(Part::Old, old), (Part::New, new)] {
        if !text.is_empty() {
            parts.push((part, std::mem::take(text)));
        }
    }
}

/// A long unchanged stretch cut to its two ends, at word boundaries where
/// there are any.
pub(super) fn fold(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 * CONTEXT + MIN_HIDDEN {
        return text.to_owned();
    }
    // One character more than an end keeps, so that a boundary right at its
    // edge is seen.
    let (head, tail) = (&chars[..=CONTEXT], &chars[chars.len() - CONTEXT - 1..]);
    let head = &head[..head.iter().rposition(|c| c.is_whitespace()).filter(|&i| i > 0).unwrap_or(CONTEXT)];
    let tail = &tail[tail.iter().position(|c| c.is_whitespace()).filter(|&i| i < CONTEXT).unwrap_or(0) + 1..];
    head.iter().chain(&[' ', '…', ' ']).chain(tail).collect()
}

#[cfg(test)]
mod tests {
    use super::{Part, fold, weave};
    use crate::textdiff::{Marker, Marks};

    fn woven(base: &str, other: &str) -> Vec<(Part, String)> {
        let marks = Marker::new().marks(base, other).expect("marks");
        let parts = weave(base, other, &marks);
        assert_sides(&parts, base, other);
        parts
    }

    fn assert_sides(parts: &[(Part, String)], base: &str, other: &str) {
        let without = |part: Part| -> String {
            parts.iter().filter(|(p, _)| *p != part).map(|(_, text)| text.as_str()).collect()
        };
        assert_eq!((without(Part::New).as_str(), without(Part::Old).as_str()), (base, other));
    }

    fn part(part: Part, text: &str) -> (Part, String) {
        (part, text.to_owned())
    }

    #[test]
    fn an_added_sentence_is_the_only_change() {
        let base = "향후 금액을 추정하였습니다. 최근 비율을 적용하였습니다.";
        let added = "유의미한 자산은 없습니다. ";
        assert_eq!(woven(base, &format!("{added}{base}")), [part(Part::New, added), part(Part::Same, base)]);
    }

    #[test]
    fn a_replaced_word_shows_the_old_one_then_the_new_one() {
        assert_eq!(
            woven("Order the timber railings this week", "Order the steel railings this week"),
            [
                part(Part::Same, "Order the "),
                part(Part::Old, "timber"),
                part(Part::New, "steel"),
                part(Part::Same, " railings this week"),
            ]
        );
    }

    #[test]
    fn both_sides_can_be_read_back() {
        // Characters outside the BMP, and edits that leave the two sides'
        // shared whitespace marked differently.
        woven("😀 one two three four", "one 😀😀 two three five four");
        woven("a b c d e f g", "a x y c d e z f g h");
        woven("a one two b c d", "a, one; b c two, d");
        // Whitespace only one side marked, as `Marks` allows.
        for (base, other, a, b) in [
            ("k q", "k x y q", vec![], vec![(1, 5)]),
            ("x y q", "k q", vec![(0, 3)], vec![(0, 1)]),
            ("k q", "x yq", vec![(0, 1)], vec![(0, 3)]),
            ("k q ", "kq", vec![], vec![]),
        ] {
            assert_sides(&weave(base, other, &Marks { base: a, other: b }), base, other);
        }
    }

    #[test]
    fn only_long_unchanged_stretches_fold() {
        let short = "a ".repeat(20);
        assert_eq!(fold(&short), short);
        let long = format!("The first words stay here {} and so do the last ones.", "hidden ".repeat(20));
        assert_eq!(fold(&long), "The first words stay … and so do the last ones.");
        // Nothing to cut at: the ends are cut by length.
        assert_eq!(fold(&"가".repeat(100)), format!("{0} … {0}", "가".repeat(24)));
    }
}
