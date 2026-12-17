//! The difference between two texts that are each one number, as the
//! report's tooltip shows it: 차이 (the other value minus the base) and
//! 증감률 (that over the base's magnitude), as xldif's report does for two
//! numeric cells.
//!
//! A slide holds numbers as text, so a number is recognised by its whole
//! text: an optional sign (`-`, `−`, `+`, the accounting `△`, or
//! parentheses), an optional currency sign, digits with or without
//! thousands separators and with an optional decimal part, and an optional
//! unit (`%`, `%p`, or up to four letters, such as `억원`). Both sides must
//! carry the same currency sign and unit; `100원` and `100달러`, or a
//! number in a sentence, get none. So do labels that only look like
//! amounts: a date, a period (`2024년`, `3분기`, `1Q`), and a bare year
//! (`2024`), where a difference and a rate say nothing. Values are
//! compared as scaled integers, so the difference is exact in the decimals
//! the two texts show.

use serde::Serialize;

/// A number change's difference as the report writes it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Dif {
    /// The other value minus the base, signed, with the two texts'
    /// currency sign, separators, decimals, and unit: `+1,234억원`; a
    /// difference of percentages is in percentage points (`+1.5%p`).
    text: String,
    /// That difference over the base value's magnitude, as a percentage;
    /// absent when the base value is 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pct: Option<String>,
}

/// One text read as a number.
#[derive(Debug, PartialEq, Eq)]
struct Number<'a> {
    currency: Option<char>,
    /// The value times `10^places`.
    scaled: i128,
    places: u32,
    /// Written with thousands separators.
    grouped: bool,
    /// Whitespace between the digits and the unit.
    spaced: bool,
    unit: &'a str,
}

const CURRENCIES: [char; 6] = ['$', '€', '£', '¥', '₩', '￦'];
/// More digits than any value a slide states. Scaling two such values to
/// the same decimals can still pass `i128`; `dif` then gives none.
const MAX_DIGITS: usize = 30;
const MAX_UNIT: usize = 4;
/// Units that name a period or a point in time, not an amount.
const PERIODS: [&str; 12] = ["년", "월", "일", "분기", "반기", "시", "분", "초", "Q", "H", "q", "h"];
/// Ungrouped whole numbers in this range, with no unit, read as years.
const YEARS: std::ops::RangeInclusive<i128> = 1900..=2100;

/// `text` as one number, or `None` when it is anything else.
fn parse(text: &str) -> Option<Number<'_>> {
    let mut s = text.trim();
    let mut negative = false;
    if let Some(inner) = s.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        negative = true;
        s = inner.trim();
    }
    // Parentheses are the sign: `(-5)` is not a number.
    let mut signed = negative;
    let mut sign = |s: &mut &str, negative: &mut bool| {
        if signed {
            return;
        }
        let mut chars = s.chars();
        match chars.next() {
            Some('-' | '−' | '△') => *negative = !*negative,
            Some('+') => {}
            _ => return,
        }
        signed = true;
        *s = chars.as_str();
    };
    sign(&mut s, &mut negative);
    let mut chars = s.chars();
    let currency = chars.next().filter(|c| CURRENCIES.contains(c));
    if currency.is_some() {
        s = chars.as_str().trim_start();
        sign(&mut s, &mut negative);
    }
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).unwrap_or(s.len());
    let (core, rest) = s.split_at(end);
    let (int, frac) = match core.split_once('.') {
        Some((int, frac)) if !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit()) => (int, frac),
        Some(_) => return None,
        None => (core, ""),
    };
    let grouped = int.contains(',');
    let mut groups = int.split(',');
    let first = groups.next()?;
    let well_grouped = !first.is_empty()
        && first.bytes().all(|b| b.is_ascii_digit())
        && (!grouped || (first.len() <= 3 && !first.starts_with('0')))
        && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
    if !well_grouped {
        return None;
    }
    let digits: String = int.chars().filter(char::is_ascii_digit).chain(frac.chars()).collect();
    if digits.len() > MAX_DIGITS {
        return None;
    }
    let magnitude: i128 = digits.parse().ok()?;
    let unit = rest.trim_start();
    let spaced = unit.len() != rest.len();
    let unit_ok = unit.is_empty()
        || unit == "%"
        || unit == "%p"
        || (unit.chars().count() <= MAX_UNIT && unit.chars().all(char::is_alphabetic));
    if !unit_ok || PERIODS.contains(&unit) {
        return None;
    }
    if unit.is_empty() && currency.is_none() && !grouped && frac.is_empty() && !signed && YEARS.contains(&magnitude) {
        return None;
    }
    Some(Number {
        currency,
        scaled: if negative { -magnitude } else { magnitude },
        places: u32::try_from(frac.len()).ok()?,
        grouped,
        spaced,
        unit,
    })
}

/// The difference between two texts that are each one number with the
/// same currency sign and unit, or `None` when either is not, or when the
/// two state the same value (`1,000` and `1000`).
pub(super) fn dif(base: &str, other: &str) -> Option<Dif> {
    let (a, b) = (parse(base)?, parse(other)?);
    if a.currency != b.currency || a.unit != b.unit {
        return None;
    }
    let places = a.places.max(b.places);
    let at = |n: &Number<'_>| n.scaled.checked_mul(10i128.checked_pow(places - n.places)?);
    let (x, y) = (at(&a)?, at(&b)?);
    let delta = y.checked_sub(x)?;
    if delta == 0 {
        return None;
    }
    let mut text = String::from(if delta > 0 { '+' } else { '-' });
    text.extend(b.currency);
    text.push_str(&decimal(delta.unsigned_abs(), places, a.grouped || b.grouped));
    if b.spaced {
        text.push(' ');
    }
    // A difference between two percentages is in percentage points.
    text.push_str(if b.unit == "%" { "%p" } else { b.unit });
    // The scaled values are at most 31 digits, so the ratio of their f64
    // approximations is as close as a percentage needs.
    #[allow(clippy::cast_precision_loss)]
    let pct = (x != 0).then(|| percent(delta as f64 / x.unsigned_abs() as f64 * 100.0));
    Some(Dif { text, pct })
}

/// `scaled / 10^places` with that many decimals, grouped by thousands when
/// `grouped`.
fn decimal(scaled: u128, places: u32, grouped: bool) -> String {
    let digits = format!("{scaled:0>width$}", width = places as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - places as usize);
    let mut out = if grouped { group(int) } else { int.to_owned() };
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    out
}

fn group(int: &str) -> String {
    let mut out = String::with_capacity(int.len() + int.len() / 3);
    for (k, ch) in int.chars().enumerate() {
        if k > 0 && (int.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// A signed percentage with thousands separators: one decimal place, or
/// two significant digits below 0.1 so a small change never reads as 0.
/// The same as xldif's report writes it.
fn percent(p: f64) -> String {
    let size = p.abs();
    let mut places = 1usize;
    if size < 0.1 {
        let mut scale = 100.0;
        while size * scale < 10.0 && places < 20 {
            scale *= 10.0;
            places += 1;
        }
        places += 1;
    }
    let digits = format!("{size:.places$}");
    let (int, frac) = digits.split_once('.').unwrap_or((&digits, ""));
    format!("{}{}.{frac}%", if p < 0.0 { '-' } else { '+' }, group(int))
}

#[cfg(test)]
mod tests {
    use super::{Dif, dif, parse, percent};

    fn shown(base: &str, other: &str) -> Option<(String, Option<String>)> {
        dif(base, other).map(|Dif { text, pct }| (text, pct))
    }

    fn pair(text: &str, pct: &str) -> (String, Option<String>) {
        (text.to_owned(), Some(pct.to_owned()))
    }

    #[test]
    fn plain_numbers_give_a_difference_and_a_rate() {
        assert_eq!(shown("81", "941"), Some(pair("+860", "+1,061.7%")));
        assert_eq!(shown("1,234,000", "1,299,433"), Some(pair("+65,433", "+5.3%")));
        assert_eq!(shown("1.25", "1.2"), Some(pair("-0.05", "-4.0%")));
        assert_eq!(shown("1,000", "1500.5"), Some(pair("+500.5", "+50.0%")));
    }

    #[test]
    fn negatives_are_read_in_every_accounting_form() {
        for negative in ["-200", "−200", "△200", "(200)", "( 200 )"] {
            assert_eq!(parse(negative).map(|n| n.scaled), Some(-200), "{negative}");
        }
        // The rate is over the base's magnitude: -200 to -150 is up 25%.
        assert_eq!(shown("(200)", "△150"), Some(pair("+50", "+25.0%")));
        assert_eq!(shown("+5", "-5"), Some(pair("-10", "-200.0%")));
        // A year-like amount still counts once it is grouped or signed.
        assert_eq!(shown("2,024", "2,100"), Some(pair("+76", "+3.8%")));
        assert_eq!(shown("+2024", "+2025"), Some(pair("+1", "+0.049%")));
    }

    #[test]
    fn currency_and_units_carry_into_the_difference() {
        assert_eq!(shown("$1,200", "$1,500"), Some(pair("+$300", "+25.0%")));
        assert_eq!(shown("-₩500", "₩-400"), Some(pair("+₩100", "+20.0%")));
        assert_eq!(shown("1,234억원", "1,300억원"), Some(pair("+66억원", "+5.3%")));
        assert_eq!(shown("12 명", "15 명"), Some(pair("+3 명", "+25.0%")));
        assert_eq!(shown("1.5x", "2.0x"), Some(pair("+0.5x", "+33.3%")));
    }

    #[test]
    fn percentages_differ_in_points() {
        assert_eq!(shown("12.5%", "14.0%"), Some(pair("+1.5%p", "+12.0%")));
        assert_eq!(shown("1.2%p", "0.7%p"), Some(pair("-0.5%p", "-41.7%")));
    }

    #[test]
    fn a_base_of_zero_has_no_rate() {
        assert_eq!(shown("0", "12"), Some(("+12".to_owned(), None)));
    }

    #[test]
    fn anything_but_two_like_numbers_has_none() {
        for (a, b) in [
            ("100원", "100달러"),
            ("$100", "€100"),
            ("12%", "12"),
            ("1,000", "1000"),
            ("1.50", "1.5"),
            ("매출 100", "매출 120"),
            ("100 people", "120 people"),
            ("2024-12-31", "2024-12-30"),
            ("2024.12.31", "2024.12.30"),
            ("12/31", "12/30"),
            ("1,23", "1,24"),
            ("12,3456", "12,3457"),
            ("1.", "2."),
            ("FY2024", "FY2025"),
            ("", "1"),
            ("1e5", "2e5"),
            ("(-5)", "(-3)"),
            ("(+5)", "(4)"),
            ("0,123", "0,124"),
            ("2024", "2025"),
            ("2024년", "2025년"),
            ("1Q", "2Q"),
            ("3분기", "4분기"),
        ] {
            assert_eq!(shown(a, b), None, "{a} → {b}");
        }
        assert_eq!(parse("1234567890123456789012345678901"), None, "too many digits");
    }

    #[test]
    fn a_percentage_keeps_two_significant_digits_below_a_tenth() {
        assert_eq!(percent(5.297), "+5.3%");
        assert_eq!(percent(-0.04), "-0.040%");
        assert_eq!(percent(0.000_4), "+0.00040%");
        assert_eq!(percent(0.099_9), "+0.100%");
        assert_eq!(percent(12_345.67), "+12,345.7%");
        assert_eq!(percent(-100.0), "-100.0%");
    }
}
