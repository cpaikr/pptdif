//! Secondary table pairing. Only unmatched tables compete on a paired
//! slide. Shared years or similar dimensions alone cannot recover a table.
use super::{Work, normalize};
use crate::model::{Paragraph, Shape, Table};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Signature {
    rows: HashSet<String>,
    prefixes: HashSet<String>,
    headings: HashSet<String>,
    codes: HashSet<String>,
    numbers: HashSet<String>,
    years: HashSet<String>,
}

// An empty group heading in a detail table is not a populated subtotal.
pub(super) fn empty_values(row: &[crate::model::Cell]) -> bool {
    row.len() > 1 && row[1..].iter().all(|cell| cell.merged || cell.text.iter().all(|p| p.text().trim().is_empty()))
}

fn stem(s: &str) -> String {
    let mut v = normalize(s);
    if v.ends_with(')')
        && let Some((label, unit)) = v.rsplit_once('(')
        && !label.is_empty()
        && (unit.starts_with('*') || unit.chars().count() <= 6)
    {
        v.truncate(label.len());
    }
    v
}

impl Signature {
    pub(super) fn cost(&self, other: &Self) -> usize {
        self.rows.len().saturating_mul(other.rows.len()).saturating_add(
            self.numbers.len()
                + self.codes.len()
                + self.headings.len()
                + self.years.len()
                + other.numbers.len()
                + other.codes.len()
                + other.headings.len()
                + other.years.len()
                + 1,
        )
    }
    pub(super) fn read(t: &Table) -> Self {
        let mut out = Self::default();
        for (i, row) in t.rows.iter().enumerate() {
            for (j, c) in row.iter().enumerate() {
                if c.merged {
                    continue;
                }
                let raw = c.text.iter().map(Paragraph::text).collect::<Vec<_>>().join(" ");
                let label = stem(&raw);
                if label.is_empty() || label.len() > 144 {
                    continue;
                }
                if i == 0 && j != 0 {
                    if let Some(period) = super::objects::period(&label) {
                        out.years.insert(period);
                    } else if label.chars().any(char::is_alphabetic) {
                        out.headings.insert(label);
                    }
                } else if j == 0
                    && i != 0
                    && !empty_values(row)
                    && label.chars().filter(|c| c.is_alphabetic()).nth(1).is_some()
                    && !matches!(label.as_str(), "total" | "subtotal" | "합계" | "소계")
                {
                    // Retain a series identifier across changes to the description.
                    let prefix = &label;
                    if prefix.starts_with(char::is_alphabetic) && prefix.chars().any(|c| c.is_ascii_digit()) {
                        out.prefixes.insert(
                            prefix
                                .chars()
                                .take_while(|c| !c.is_ascii_digit())
                                .chain(
                                    prefix.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit),
                                )
                                .collect(),
                        );
                    }
                    out.rows.insert(label);
                } else if i != 0 && j != 0 {
                    let digits = label.replace(',', "");
                    if digits.len() >= 5 && digits.bytes().all(|c| c.is_ascii_digit()) {
                        out.numbers.insert(digits);
                    }
                    // Codes often acquire a trailing category after an identifier.
                    let mut words = raw.split_whitespace();
                    if let (Some(id), Some(tag)) = (words.next(), words.next())
                        && id.len() >= 2
                        && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                        && (2..=4).contains(&tag.len())
                        && tag.bytes().all(|b| b.is_ascii_uppercase())
                    {
                        out.codes.insert(format!("{id} {tag}"));
                    }
                }
            }
        }
        out
    }

    pub(super) fn evidence(&self, other: &Self) -> Evidence {
        let mut e = Evidence {
            prefixes: self.prefixes.intersection(&other.prefixes).count(),
            exact: self.rows.intersection(&other.rows).count(),
            headings: self.headings.intersection(&other.headings).count(),
            years: self.years.intersection(&other.years).count(),
            ids: self.codes.intersection(&other.codes).count(),
            numbers: self.numbers.intersection(&other.numbers).count(),
            ..Evidence::default()
        };
        // Count distinct labels in both directions. Multiple prefixes of
        // one long phrase are still only one source of evidence.
        if self.rows.len().saturating_mul(other.rows.len()) <= 4096 {
            let count = |a: &Self, b: &Self| {
                a.rows
                    .iter()
                    .filter(|x| {
                        b.rows.iter().any(|y| {
                            let (short, long) =
                                if x.len() < y.len() { (x.as_str(), y.as_str()) } else { (y.as_str(), x.as_str()) };
                            short == long
                                || (short.chars().count() >= (if short.is_ascii() { 5 } else { 3 })
                                    && long.contains(short))
                        })
                    })
                    .count()
            };
            e.common = count(self, other).min(count(other, self));
        } else {
            e.common = e.exact;
        }
        e
    }
}

#[derive(Default)]
pub(super) struct Evidence {
    pub prefixes: usize,
    pub exact: usize,
    pub common: usize,
    pub headings: usize,
    pub ids: usize,
    pub numbers: usize,
    pub years: usize,
}

impl Evidence {
    fn score(&self) -> usize {
        // Generic headings and substrings alone can link a detail
        // schedule to a summary. Require independent row or axis evidence.
        if self.exact == 0 && self.ids < 2 && self.years < 2 && self.numbers < 2 && self.headings < 2 {
            return 0;
        }
        if (self.prefixes >= 3 && self.exact > 0)
            || self.common >= 3
            || (self.common >= 2 && self.exact + self.headings + self.years >= 1)
            || (self.ids >= 2 && self.headings > 0)
            || (self.common >= 1 && self.numbers >= 2)
        {
            self.prefixes
                + self.common * 3
                + self.exact * 2
                + self.ids * 3
                + self.headings * 2
                + self.years.min(2)
                + self.numbers.min(3)
        } else {
            0
        }
    }
}

pub(super) fn recover(
    a: &[&Shape],
    b: &[&Shape],
    pairs: &[(usize, usize)],
    work: &mut Work,
) -> HashSet<(usize, usize)> {
    let (used_a, used_b): (HashSet<_>, HashSet<_>) = pairs.iter().copied().unzip();
    let free = |shapes: &[&Shape], used: &HashSet<usize>| {
        shapes
            .iter()
            .enumerate()
            .filter(|(i, _)| !used.contains(i))
            .filter_map(|(i, s)| s.table.as_ref().map(|t| (i, Signature::read(t))))
            .collect::<Vec<_>>()
    };
    let (left, right) = (free(a, &used_a), free(b, &used_b));
    if left.len().saturating_mul(right.len()) > 4096 {
        work.fell_back = true;
        return HashSet::new();
    }
    let mut scores = Vec::new();
    let mut budget = 4_000_000_usize;
    for (i, x) in &left {
        for (j, y) in &right {
            let Some(rest) = budget.checked_sub(x.cost(y)) else {
                work.fell_back = true;
                return HashSet::new();
            };
            budget = rest;
            let score = x.evidence(y).score();
            if score > 0 {
                scores.push((*i, *j, score));
            }
        }
    }
    scores
        .iter()
        .filter(|&&(i, j, v)| !scores.iter().any(|&(x, y, w)| ((x == i) ^ (y == j)) && w + 1 >= v))
        .map(|&(i, j, _)| (i, j))
        .collect()
}
