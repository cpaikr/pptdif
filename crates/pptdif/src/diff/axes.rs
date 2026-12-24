//! A table inferred from a rewrite may have been rebuilt from scratch.
//! Use only unambiguous axis keys. Unlike a small edit, neither ordinal
//! position nor a coincidentally unchanged amount identifies a data cell.
use std::collections::HashMap;

use dif_core::align::{Alignment, longest_increasing};

use super::{Table, cell_text, columns, normalize};

/// A year by itself is not the same period as any quarter within it.
/// Keep fiscal years, forecasts and ranges distinct unless spelled alike.
pub(in crate::diff) fn period(text: &str) -> Option<String> {
    let n = text.bytes().take_while(u8::is_ascii_digit).count();
    if n != 4 && n != 2 {
        return None;
    }
    let (prefix, rest) = text.split_at(n);
    let mut year = prefix.parse::<u16>().ok()?;
    if n == 2 {
        if !rest.starts_with('년') {
            return None;
        }
        year += 2000;
    }
    if !(1900..=2199).contains(&year) {
        return None;
    }
    let rest = rest.strip_prefix(['년', '.', '-', '/']).unwrap_or(rest);
    if rest.is_empty() {
        return Some(year.to_string());
    }
    if let Some(q) = rest.strip_suffix("분기").or_else(|| rest.strip_suffix('q')).or_else(|| rest.strip_prefix('q'))
        && matches!(q, "1" | "2" | "3" | "4")
    {
        return Some(format!("{year}q{q}"));
    }
    if text.as_bytes().get(n).is_some_and(|b| matches!(*b, b'.' | b'-' | b'/')) || text[n..].starts_with('년') {
        let digits = rest.strip_suffix('월').unwrap_or(rest);
        if digits.len() <= 2
            && let Ok(month) = digits.parse::<u8>()
            && (1..=12).contains(&month)
        {
            return Some(format!("{year}-{month:02}"));
        }
    }
    let (month, day) = rest.split_once(['월', '.', '-', '/'])?;
    let month = month.parse::<u8>().ok()?;
    let day = day.strip_suffix('일').unwrap_or(day).parse::<u8>().ok()?;
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| format!("{year}-{month:02}-{day:02}"))
}

/// Matching only. The diff always reports the original label and coordinates.
fn label(text: &str) -> String {
    let raw = normalize(text);
    let mut key = raw.trim_end_matches('*');
    if let Some((prefix, note)) = key.strip_suffix(')').and_then(|s| s.rsplit_once("(*"))
        && note.bytes().all(|c| c.is_ascii_digit())
    {
        key = prefix;
    }
    if let Some((prefix, unit)) = key.strip_suffix(')').and_then(|s| s.rsplit_once('('))
        && matches!(unit, "원" | "천원" | "백만원" | "억원" | "주" | "배" | "달러" | "usd" | "krw")
    {
        key = prefix;
    }
    if let Some(value) = period(key) {
        return value;
    }
    match key {
        "ticker" | "종목코드" | "티커" => "ticker".into(),
        "name" | "명칭" => "name".into(),
        "회사명" | "기업명" | "company" => "company".into(),
        "발행일" | "발행일자" | "issuedate" => "issuedate".into(),
        "납입일" | "납입일자" => "납입일".into(),
        "영구기간" | "terminal" => "terminal".into(),
        "id" | "식별자" => "id".into(),
        "parameter" | "적용값" | "매개변수" => "parameter".into(),
        "코드" | "code" => "code".into(),
        _ if key.chars().any(char::is_alphabetic) => key.to_owned(),
        _ => String::new(),
    }
}

fn identifier(kind: &str, text: &str) -> String {
    let mut parts: Vec<_> = text.split_whitespace().collect();
    // Keep exchange and leading zeros. "Equity" in a name is not a suffix.
    if kind == "ticker" && parts.len() >= 3 && parts.last().is_some_and(|s| s.eq_ignore_ascii_case("equity")) {
        parts.pop();
    }
    parts.join(" ").to_lowercase()
}

type Index = HashMap<String, Option<usize>>;

fn unique(keys: impl IntoIterator<Item = String>) -> Index {
    let mut map = Index::new();
    for (i, key) in keys.into_iter().enumerate() {
        if !key.is_empty() {
            map.entry(key).and_modify(|slot| *slot = None).or_insert(Some(i));
        }
    }
    map
}

fn pairs(left: Index, right: &Index) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (key, value) in left {
        if let (Some(i), Some(&Some(j))) = (value, right.get(&key)) {
            out.push((i, j));
        }
    }
    out.sort_unstable();
    out
}

fn ordered(pairs: Vec<(usize, usize)>) -> Alignment {
    let order: Vec<_> = pairs.iter().map(|p| p.1).collect();
    let mut keep = longest_increasing(&order).into_iter().peekable();
    let mut out = Alignment::default();
    for (i, pair) in pairs.into_iter().enumerate() {
        if keep.peek() == Some(&i) {
            keep.next();
            out.pairs.push(pair);
        } else {
            out.moves.push(pair);
        }
    }
    out
}

// The same rule applies to a list of entities down the page or across it.
// A stable code takes precedence over a translated name. Conflicting
// issue dates veto even identical labels, including repeated series names.
fn axis(a: &Table, b: &Table, rows: bool) -> Alignment {
    let len = |t: &Table| if rows { t.rows.len() } else { columns(t) };
    let cross = |t: &Table| if rows { columns(t) } else { t.rows.len() };
    let at = |t: &Table, i, j| if rows { cell_text(t, i, j) } else { cell_text(t, j, i) };
    let headers = |t: &Table| unique((0..cross(t)).map(|j| label(&at(t, 0, j))));
    let (ha, hb) = (headers(a), headers(b));
    let find = |kind: &str| Some((ha.get(kind).copied().flatten()?, hb.get(kind).copied().flatten()?));
    let code =
        ["isin", "ticker", "id", "sku", "code"].into_iter().find_map(|kind| find(kind).map(|(i, j)| (kind, i, j)));
    let keys = |t: &Table, left| {
        unique((0..len(t)).map(|i| {
            if i == 0 {
                if rows {
                    return String::new();
                }
                // A unit in the corner describes the whole table. Otherwise
                // the first column can be data or move like any other.
                let corner = normalize(&at(t, 0, 0));
                return if corner.starts_with("단위")
                    || matches!(
                        corner.as_str(),
                        "" | "원" | "천원" | "백만원" | "억원" | "주" | "usd" | "krw" | "구분" | "항목"
                    ) {
                    "\0labels".into()
                } else {
                    label(&corner)
                };
            }
            if rows && super::super::grid::empty_values(&t.rows[i]) {
                return String::new();
            }
            if let Some((kind, j, k)) = code {
                identifier(kind, &at(t, i, if left { j } else { k }))
            } else {
                let key = at(t, i, 0);
                // An amount can look just like a year in a numeric first column.
                if rows
                    && key.trim().bytes().all(|b| b.is_ascii_digit())
                    && !matches!(normalize(&at(t, 0, 0)).as_str(), "year" | "period" | "연도" | "년도" | "기간")
                {
                    return String::new();
                }
                let name = label(&key);
                if rows && !name.is_empty() && ratio_row(t, i) { format!("{name}\0%") } else { name }
            }
        }))
    };
    let mut left = keys(a, true);
    let mut right = keys(b, false);
    if rows && code.is_none() && left.len().saturating_mul(right.len()) <= 4096 {
        // The same suffix may have been removed from a whole set of
        // labels. Keep exact keys first, and never mix ratios and amounts.
        let extra = suffix_pairs(&left, &right);
        let reverse = suffix_pairs(&right, &left);
        if extra.is_empty() != reverse.is_empty() {
            for (i, j) in extra.into_iter().chain(reverse.into_iter().map(|(j, i)| (i, j))) {
                let key = format!("\0suffix{i}");
                left.insert(key.clone(), Some(i));
                right.insert(key, Some(j));
            }
        }
    }
    let mut matched = pairs(left, &right);
    for field in ["issuedate", "납입일"] {
        if let Some((c, d)) = find(field) {
            matched.retain(|&(i, j)| {
                if !rows && i == 0 && j == 0 {
                    return true;
                }
                let (x, y) = (normalize(&at(a, i, c)), normalize(&at(b, j, d)));
                period(&x).unwrap_or(x) == period(&y).unwrap_or(y)
            });
        }
    }
    ordered(matched)
}

fn suffix_pairs(long: &Index, short: &Index) -> Vec<(usize, usize)> {
    let mut groups: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for (name, idx) in long {
        let Some(i) = idx else { continue };
        if short.contains_key(name) || name.contains('\0') || name.len() > 96 {
            continue;
        }
        for (prefix, other) in short {
            let Some(j) = other else { continue };
            if !long.contains_key(prefix)
                && prefix.chars().take(2).count() == 2
                && let Some(tail) = name.strip_prefix(prefix)
                && tail.chars().count() >= 2
                && tail.chars().count() <= 10
                && tail.chars().all(char::is_alphabetic)
            {
                groups.entry(tail).or_default().push((*i, *j));
            }
        }
    }
    let mut valid = groups.into_values().filter(|v| v.len() >= 3);
    let first = valid.next().unwrap_or_default();
    if valid.next().is_some() { Vec::new() } else { first }
}

fn ratio_row(t: &Table, row: usize) -> bool {
    let mut found = false;
    for c in 1..t.rows[row].len() {
        let text = normalize(&cell_text(t, row, c));
        if text.bytes().any(|x| x.is_ascii_digit()) {
            if !text.contains('%') {
                return false;
            }
            found = true;
        }
    }
    found
}

// Two headers may trade places while the distinct amounts below them
// stay put. This contradicts the proposed identities: never realign by value.
fn reject_conflicts(a: &Table, b: &Table, cols: Alignment, rows: &Alignment) -> Alignment {
    if cols.moves.is_empty() {
        return cols;
    }
    let mut links: Vec<_> = cols.pairs.into_iter().chain(cols.moves).collect();
    links.sort_unstable();
    let numbers = |t: &Table, r: usize| {
        unique((0..t.rows[r].len()).map(|c| {
            let x = normalize(&cell_text(t, r, c)).replace(',', "");
            if c > 0 && x.bytes().all(|d| d.is_ascii_digit()) { x } else { String::new() }
        }))
    };
    for &(r, s) in rows.pairs.iter().chain(&rows.moves) {
        let (left, right) = (numbers(a, r), numbers(b, s));
        let fixed: std::collections::HashSet<_> =
            pairs(left, &right).into_iter().filter_map(|(i, j)| (i == j).then_some(i)).collect();
        if fixed.len() >= 2 {
            links.retain(|&(i, j)| i == j || !fixed.contains(&i) || !fixed.contains(&j));
        }
    }
    ordered(links)
}

pub(super) fn align(a: &Table, b: &Table) -> (Alignment, Alignment) {
    if a.rows.is_empty() || b.rows.is_empty() || columns(a) == 0 || columns(b) == 0 {
        return (Alignment::default(), Alignment::default());
    }
    let cols = axis(a, b, false);
    let mut rows = axis(a, b, true);
    let cols = reject_conflicts(a, b, cols, &rows);
    // Header cells stay visible even when none of the data rows survive.
    if !cols.pairs.is_empty() {
        rows.pairs.insert(0, (0, 0));
    }
    (cols, rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use crate::model::{Cell, Paragraph, Run, RunKind};

    fn grid<const M: usize>(rows: &[[&str; M]]) -> Table {
        let cell = |text: &str| Cell {
            text: vec![Paragraph {
                level: 0,
                format: Arc::default(),
                effective: Arc::default(),
                runs: vec![Run {
                    kind: RunKind::Text,
                    text: text.to_owned(),
                    format: Arc::default(),
                    effective: Arc::default(),
                }],
            }],
            merged: false,
            span: (1, 1),
            list_style: None,
            fill: None,
            look: Arc::default(),
        };
        Table { rows: rows.iter().map(|r| r.iter().map(|s| cell(s)).collect()).collect(), ..Table::default() }
    }

    #[test]
    fn shared_months_and_repeated_suffixes_do_not_align_empty_group_rows() {
        let old = grid(&[
            ["Site", "2022.12", "2023.12"],
            ["Yield", "", "　"],
            ["North yield", "7", "8"],
            ["South yield", "1", "2"],
            ["East yield", "3", "4"],
        ]);
        let new = grid(&[
            ["Site", "2023년 12월", "2024.12"],
            ["North", "2", "3"],
            ["South", "4", "5"],
            ["East", "1", "2"],
            ["Yield", "7", "10"],
        ]);
        let (cols, rows) = align(&old, &new);
        assert_eq!(cols.pairs, [(0, 0), (2, 1)]);
        assert_eq!(rows.pairs, [(0, 0), (2, 1), (3, 2), (4, 3)]);
        assert_ne!(period("2022.12"), period("2022"));
    }

    #[test]
    fn no_positional_pairs_for_rollovers_duplicates_or_amounts() {
        let a = grid(&[
            ["단위:원", "2023", "2024.4Q", "2025"],
            ["X(*1)", "3", "8", "4"],
            ["Y", "1", "2", "3"],
            ["Y", "0", "1", "1"],
            ["42", "1", "3", "9"],
        ]);
        let b = grid(&[
            ["원", "24년 4분기", "2025년", "2026"],
            ["Y", "9", "9", "9"],
            ["X (원)", "8", "4", "1"],
            ["Z", "0", "1", "1"],
            ["42", "1", "3", "9"],
        ]);
        let (cols, rows) = align(&a, &b);
        assert_eq!(cols.pairs, [(0, 0), (2, 1), (3, 2)]);
        assert_eq!(rows.pairs, [(0, 0), (1, 2)]);
        assert!(cols.moves.is_empty() && rows.moves.is_empty());
    }

    #[test]
    fn identifiers_outrank_names_but_not_conflicting_dates() {
        let a = grid(&[
            ["Company", "Ticker", "Issue date"],
            ["Same", "ABC XX Equity", "2024.1.2"],
            ["Old", "01 YY Equity", "2023.4.5"],
            ["X", "DEF XX Equity", "2024.1.2"],
        ]);
        let b = grid(&[
            ["기업명", "발행일", "종목코드"],
            ["New", "2023-04-05", "01 YY"],
            ["Same", "2024.1.2", "ABC ZZ"],
            ["X", "2024.1.3", "DEF XX"],
        ]);
        let (cols, rows) = align(&a, &b);
        assert_eq!(rows.pairs, [(0, 0), (2, 1)]);
        assert_eq!(cols.moves.len(), 1);
        assert_eq!(cols.pairs.len(), 2);
    }

    #[test]
    fn issue_date_can_identify_a_conflict_across_columns() {
        let a = grid(&[["항목", "A", "B"], ["발행일", "2021.1.2", "2021.1.3"], ["수량", "100", "200"]]);
        let b = grid(&[["항목", "A", "B"], ["발행일자", "2021.1.2", "2021.1.4"], ["수량", "110", "220"]]);
        let (cols, rows) = align(&a, &b);
        assert_eq!(cols.pairs, [(0, 0), (1, 1)]);
        assert_eq!(rows.pairs, [(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn a_moved_code_column_does_not_pair_unrelated_first_columns() {
        let a = grid(&[["ID", "Name", "2020"], ["01", "Alpha", "10"], ["02", "Beta", "20"]]);
        let b = grid(&[["2021", "Name", "ID"], ["10", "New", "02"], ["20", "Other", "03"]]);
        let (cols, rows) = align(&a, &b);
        assert_eq!(rows.pairs, [(0, 0), (2, 1)]);
        assert_eq!(cols.pairs, [(1, 1)]);
        assert_eq!(cols.moves, [(0, 2)]);
    }

    #[test]
    fn unmatched_amounts_never_become_row_keys() {
        let a = grid(&[["Amount", "Rate"], ["1", "10"], ["2", "20"]]);
        let b = grid(&[["Amount", "Rate"], ["1", "20"], ["2", "10"]]);
        assert_eq!(align(&a, &b).1.pairs, [(0, 0)]);
    }

    #[test]
    fn a_header_swap_contradicted_by_distinct_values_is_not_a_move() {
        let a = grid(&[["Item", "Red", "Blue", "Green"], ["Units", "13", "25", "28"]]);
        let b = grid(&[["Item", "Blue", "Red", "Green"], ["Units", "13", "25", "28"]]);
        let cols = align(&a, &b).0;
        assert_eq!(cols.pairs, [(0, 0), (3, 3)]);
        assert!(cols.moves.is_empty());
    }

    #[test]
    fn ratios_are_not_amounts_even_under_a_shared_label() {
        let a = grid(&[["Item", "Now", "Next"], ["Parts", "13", "25"], ["Parts", "", "12%"]]);
        let b = grid(&[["Item", "Now", "Next"], ["Parts", "22%", "42%"], ["Parts", "40", "50"]]);
        let rows = align(&a, &b).1;
        assert_eq!(rows.pairs, [(0, 0), (2, 1)]);
        assert_eq!(rows.moves, [(1, 2)]);
    }
}
