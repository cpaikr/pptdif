//! What a paired shape holds beyond its text (geometry, formatting,
//! pictures, tables, charts), where shapes sit (z-order, groups), and the
//! slide's comments and the deck's sections.
//!
//! Every function here runs inside one slide pair's fixed orientation (see
//! the parent module), so ties broken by index still mirror.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use dif_core::align::{self, Item, Options, longest_increasing};
use serde_json::{Value, json};

use super::{
    Change, Kind, ObjectChange, Property, ShapeRef, Side, Status, Work, best_first, containment, diff_paragraphs, hash,
    normalize, words,
};
use crate::model::{
    Chart, Comment, Format, Geometry, LevelStyle, Levels, Line, MasterDef, Paragraph, Presentation, RunKind, Series,
    Shape, ShapeKind, ShapeStyle, TABLE_OPTIONS, Table, Theme,
};

const EMU_PER_POINT: f64 = 12_700.0;

fn side(slide: usize, shape: &ShapeRef) -> Side {
    Side { slide, shape: Some(shape.clone()), paragraph: None, text: None, row: None, column: None }
}

fn changed(kind: Kind, a: Side, b: Side, properties: Vec<Property>) -> Change {
    let mut c = Change::new(kind, Status::Changed, Some(a), Some(b));
    c.properties = properties;
    c
}

fn opt(v: Option<&str>) -> Value {
    v.map_or(Value::Null, Value::from)
}

fn line_json(line: Option<&Line>) -> Value {
    line.map_or(Value::Null, |l| Value::from(l.to_string()))
}

/// Points, rounded to hundredths.
fn points(emu: i64) -> Value {
    json!((emu as f64 / EMU_PER_POINT * 100.0).round() / 100.0)
}

fn geometry_properties(a: &Geometry, b: &Geometry, tolerance: i64) -> Vec<Property> {
    let mut props = Vec::new();
    for (name, x, y) in [("x", a.x, b.x), ("y", a.y, b.y), ("width", a.cx, b.cx), ("height", a.cy, b.cy)] {
        if (x - y).abs() > tolerance {
            props.push(Property { name, base: points(x), other: points(y) });
        }
    }
    if a.rotation != b.rotation {
        let degrees = |r: i64| json!(r as f64 / 60_000.0);
        props.push(Property { name: "rotation", base: degrees(a.rotation), other: degrees(b.rotation) });
    }
    if a.flip_h != b.flip_h {
        props.push(Property { name: "flipH", base: json!(a.flip_h), other: json!(b.flip_h) });
    }
    if a.flip_v != b.flip_v {
        props.push(Property { name: "flipV", base: json!(a.flip_v), other: json!(b.flip_v) });
    }
    props
}

/// Every change a paired shape holds besides its kind, name, and text.
pub(super) fn shape_changes(
    sa: &Shape,
    (ai, ra): (usize, &ShapeRef),
    sb: &Shape,
    (bi, rb): (usize, &ShapeRef),
    tolerance: i64,
    work: &mut Work,
) -> Vec<Change> {
    let mut changes = Vec::new();
    // Geometry the slide writes differently, compared as it takes effect. A
    // placeholder that writes none on either side sits where its layout
    // puts it, and a layout change is reported once, on the layout.
    // What a shape inherits changed when the slide's layout did or the
    // shape now takes after another placeholder.
    let inherited = work.inherited || sa.placeholder != sb.placeholder;
    if (sa.geometry != sb.geometry || inherited)
        && let (Some(ga), Some(gb)) = (&sa.effective_geometry, &sb.effective_geometry)
    {
        let props = geometry_properties(ga, gb, tolerance);
        if !props.is_empty() {
            changes.push(changed(Kind::Geometry, side(ai, ra), side(bi, rb), props));
        }
    }
    let mut props = Vec::new();
    if sa.outline != sb.outline {
        props.push(Property { name: "outline", base: opt(sa.outline.as_deref()), other: opt(sb.outline.as_deref()) });
    }
    // Fill and line as geometry: where the slide writes them differently,
    // the ones in effect. A style on one side only stops what that side
    // would inherit.
    let inherited_paint = inherited || sa.style.is_some() != sb.style.is_some();
    let (fa, fb) = (&sa.effective_fill, &sb.effective_fill);
    if (sa.fill != sb.fill || inherited_paint) && fa != fb {
        props.push(Property { name: "fill", base: opt(fa.as_deref()), other: opt(fb.as_deref()) });
    }
    let (la, lb) = (&sa.effective_line, &sb.effective_line);
    let invisible = |l: &Option<Line>| l.as_ref().is_some_and(Line::is_none);
    if (sa.line != sb.line || inherited_paint) && la != lb && !(invisible(la) && invisible(lb)) {
        props.push(Property { name: "line", base: line_json(la.as_ref()), other: line_json(lb.as_ref()) });
    }
    props.extend(style_properties(sa, sb));
    if !props.is_empty() {
        changes.push(changed(Kind::Format, side(ai, ra), side(bi, rb), props));
    }
    let (ta, tb) = (sa.text.as_deref().unwrap_or_default(), sb.text.as_deref().unwrap_or_default());
    let styles = (sa.list_style.as_ref(), sb.list_style.as_ref());
    changes.extend(text_format_changes(ta, (ai, ra), tb, (bi, rb), styles, inherited, work));
    if let (Some(ia), Some(ib)) = (&sa.image, &sb.image) {
        let mut props = Vec::new();
        // Embedded images compare by content, linked ones by address.
        let what = |i: &crate::model::Image| (i.hash, if i.hash.is_none() { i.part.clone() } else { None });
        if what(ia) != what(ib) {
            props.push(Property { name: "image", base: opt(ia.part.as_deref()), other: opt(ib.part.as_deref()) });
        }
        if ia.crop != ib.crop {
            props.push(Property { name: "crop", base: opt(ia.crop.as_deref()), other: opt(ib.crop.as_deref()) });
        }
        if !props.is_empty() {
            changes.push(changed(Kind::Picture, side(ai, ra), side(bi, rb), props));
        }
    }
    if let (Some(ta), Some(tb)) = (&sa.table, &sb.table) {
        changes.extend(table_changes(ta, (ai, ra), tb, (bi, rb), work));
    }
    if let (Some(ca), Some(cb)) =
        (sa.chart.as_ref().and_then(|c| c.data.as_ref()), sb.chart.as_ref().and_then(|c| c.data.as_ref()))
    {
        changes.extend(chart_changes(ca, (ai, ra), cb, (bi, rb)));
    }
    changes
}

// ---------------------------------------------------------------------------
// Formatting of unchanged text

/// What the slide itself says about some text: the run's or paragraph's
/// own properties, then its shape's list style at that level. Inherited
/// formatting comes from the layout and master, which compare on their own.
fn local(own: &Format, style: Option<&Levels>, level: u8, pick: fn(&LevelStyle) -> &Format) -> Format {
    let mut out = own.clone();
    if let Some(l) = style.and_then(|s| s.get(usize::from(level).min(8))) {
        for (k, v) in pick(l) {
            out.entry(k).or_insert_with(|| v.clone());
        }
    }
    out
}

/// A paragraph as compared, one entry per character: the index of its run
/// (into the paragraph's written formats) and the format in effect. The
/// spans formats are compared over when the text itself did not change.
fn char_formats<'a>(p: &'a Paragraph, style: Option<&Levels>) -> (Vec<Format>, Vec<(char, usize, &'a Format)>) {
    static NONE: std::sync::LazyLock<Format> = std::sync::LazyLock::new(Format::new);
    let mut written = Vec::with_capacity(p.runs.len());
    let mut out = Vec::new();
    for (r, run) in p.runs.iter().enumerate() {
        written.push(local(&run.format, style, p.level, |l| &l.run));
        match &run.kind {
            RunKind::Text => out.extend(run.text.chars().map(|c| (c, r, &run.effective))),
            RunKind::Field(kind) => {
                // As `Paragraph::compared` writes a field.
                out.extend(format!("\0{kind}\0").chars().map(|c| (c, r, &run.effective)));
            }
            RunKind::Break => {
                written.pop();
                written.push(Format::new());
                out.push(('\n', r, &*NONE));
            }
        }
    }
    (written, out)
}

/// The effective properties to report: where what the slide writes differs
/// (or every one, when what the shape inherits changed), and the effective
/// values differ.
fn local_differences(wa: &Format, wb: &Format, ea: &Format, eb: &Format, inherited: bool) -> Vec<Property> {
    if !inherited && wa == wb {
        return Vec::new();
    }
    format_differences(ea, eb).into_iter().filter(|p| inherited || wa.get(p.name) != wb.get(p.name)).collect()
}

/// The properties two formats differ in.
fn format_differences(a: &Format, b: &Format) -> Vec<Property> {
    let keys: BTreeSet<&&'static str> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|k| a.get(**k) != b.get(**k))
        .map(|k| Property {
            name: k,
            base: opt(a.get(*k).map(String::as_str)),
            other: opt(b.get(*k).map(String::as_str)),
        })
        .collect()
}

/// Formatting changes on paragraphs whose text did not change (moved or
/// not), where what the slide writes differs, with the values in effect:
/// the
/// paragraph's own (level, alignment, bullet), then each stretch of
/// characters whose run formatting differs in the same way. A paragraph
/// whose text changed reports the text change only.
fn text_format_changes(
    a: &[Paragraph],
    (ai, ra): (usize, &ShapeRef),
    b: &[Paragraph],
    (bi, rb): (usize, &ShapeRef),
    (sa, sb): (Option<&Levels>, Option<&Levels>),
    inherited: bool,
    work: &mut Work,
) -> Vec<Change> {
    let mut changes = Vec::new();
    for (_, i, j) in diff_paragraphs(a, b, work) {
        let (Some(i), Some(j)) = (i, j) else { continue };
        let (pa, pb) = (&a[i], &b[j]);
        // Unchanged text only, in place or moved: characters compare one by one.
        if pa.compared() != pb.compared() {
            continue;
        }
        let at = |slide, r: &ShapeRef, n: usize, text: String| Side {
            paragraph: Some(n + 1),
            text: Some(text),
            ..side(slide, r)
        };
        let written = |p: &Paragraph, s| local(&p.format, s, p.level, |l| &l.paragraph);
        let mut props = local_differences(&written(pa, sa), &written(pb, sb), &pa.effective, &pb.effective, inherited);
        if pa.level != pb.level {
            props.insert(0, Property { name: "level", base: json!(pa.level), other: json!(pb.level) });
        }
        if !props.is_empty() {
            changes.push(changed(Kind::Format, at(ai, ra, i, pa.text()), at(bi, rb, j, pb.text()), props));
        }
        // Stretches of characters with one difference between the sides.
        let ((wa, ca), (wb, cb)) = (char_formats(pa, sa), char_formats(pb, sb));
        let mut stretch: Option<(String, Vec<Property>)> = None;
        let flush = |stretch: &mut Option<(String, Vec<Property>)>, changes: &mut Vec<Change>| {
            if let Some((text, props)) = stretch.take() {
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    changes.push(changed(Kind::Format, at(ai, ra, i, text.clone()), at(bi, rb, j, text), props));
                }
            }
        };
        for ((c, ra_, ea), (_, rb_, eb)) in ca.iter().zip(&cb) {
            let diff = local_differences(&wa[*ra_], &wb[*rb_], ea, eb, inherited);
            match &mut stretch {
                Some((text, props)) if *props == diff => text.push(*c),
                _ => {
                    flush(&mut stretch, &mut changes);
                    if !diff.is_empty() {
                        stretch = Some((c.to_string(), diff));
                    }
                }
            }
        }
        flush(&mut stretch, &mut changes);
    }
    changes
}

// ---------------------------------------------------------------------------
// Tables

fn cell_text(table: &Table, r: usize, c: usize) -> String {
    table.rows[r]
        .get(c)
        .map(|cell| cell.text.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

fn columns(table: &Table) -> usize {
    table.rows.iter().map(Vec::len).max().unwrap_or(0)
}

/// What names a table's rows and its columns (its first row, without the
/// corner cell). A row is named by its first cell holding a word: a number
/// or a lone letter before it (`1`, `A`, `가.`) only counts rows, and would
/// make any two numbered tables alike. A row without a word goes by all its
/// cells, so a shared total cannot speak for the rows above it. A column's
/// name may be a year.
pub(super) fn table_labels(table: &Table) -> (Item, Item) {
    let item = |labels: &mut dyn Iterator<Item = String>| {
        let mut tokens: Vec<u64> = labels.map(|l| normalize(&l)).filter(|l| !l.is_empty()).map(|l| hash(&l)).collect();
        tokens.sort_unstable();
        Item { key: None, tokens, shape: 0 }
    };
    let width = table.rows.first().map_or(0, Vec::len);
    let is_word = |text: &String| text.chars().filter(|c| c.is_alphabetic()).nth(1).is_some();
    let mut rows = (1..table.rows.len()).map(|r| {
        let cells: Vec<String> = (0..table.rows[r].len()).map(|c| cell_text(table, r, c)).collect();
        cells.iter().find(|text| is_word(text)).cloned().unwrap_or_else(|| cells.join(" "))
    });
    let mut columns = (1..width).map(|c| cell_text(table, 0, c));
    (item(&mut rows), item(&mut columns))
}

#[path = "axes.rs"]
mod axes;
pub(super) use axes::period;

/// Columns align first in a small edit. The row tokens then use the
/// aligned columns so an inserted column cannot break row matching.
fn edit_axes(ta: &Table, tb: &Table) -> (align::Alignment, align::Alignment) {
    let column_item = |t: &Table, c: usize| {
        let mut tokens: Vec<u64> = (0..t.rows.len()).map(|r| hash(&normalize(&cell_text(t, r, c)))).collect();
        tokens.sort_unstable();
        let header = normalize(&cell_text(t, 0, c));
        Item { key: (!header.is_empty()).then_some(header), tokens, shape: 0 }
    };
    let ca: Vec<Item> = (0..columns(ta)).map(|c| column_item(ta, c)).collect();
    let cb: Vec<Item> = (0..columns(tb)).map(|c| column_item(tb, c)).collect();
    let cols = align::align(&ca, &cb, Options { positional_equal_gaps: true });
    let col_map: HashMap<usize, usize> = cols.pairs.iter().chain(&cols.moves).copied().collect();

    // A row's tokens tie each cell to its column on the other side.
    let row_item = |t: &Table, r: usize, map: &dyn Fn(usize) -> Option<usize>| {
        let mut tokens: Vec<u64> = (0..t.rows[r].len())
            .filter_map(|c| map(c).map(|k| super::fnv(&[&k.to_le_bytes(), normalize(&cell_text(t, r, c)).as_bytes()])))
            .collect();
        tokens.sort_unstable();
        let label = normalize(&cell_text(t, r, 0));
        Item { key: (!label.is_empty()).then_some(label), tokens, shape: 0 }
    };
    let ra_items: Vec<Item> = (0..ta.rows.len()).map(|r| row_item(ta, r, &|c| col_map.get(&c).copied())).collect();
    let rb_items: Vec<Item> = (0..tb.rows.len()).map(|r| row_item(tb, r, &Some)).collect();
    let rows = align::align(&ra_items, &rb_items, Options { positional_equal_gaps: true });

    (cols, rows)
}

/// The most grid cells (rows times the widest row) a table comparison
/// reads; a larger table, which a ragged hostile file can make from few
/// records, is not compared cell by cell and the comparison falls back.
const MAX_TABLE_CELLS: usize = 1_000_000;

fn table_changes(
    ta: &Table,
    (ai, ra): (usize, &ShapeRef),
    tb: &Table,
    (bi, rb): (usize, &ShapeRef),
    work: &mut Work,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let props = table_properties(ta, tb);
    if !props.is_empty() {
        changes.push(changed(Kind::Table, side(ai, ra), side(bi, rb), props));
    }
    let cells = |t: &Table| t.rows.len().saturating_mul(columns(t));
    if cells(ta) > MAX_TABLE_CELLS || cells(tb) > MAX_TABLE_CELLS {
        // Too large to compare cell by cell: one change when any text
        // differs, so the table is never taken as unchanged unread.
        work.tables_by_text = true;
        let all = |t: &Table| -> Vec<String> {
            t.rows.iter().flatten().map(|c| c.text.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n")).collect()
        };
        if all(ta) != all(tb) {
            let p = Property { name: "cells", base: json!(ta.rows.len()), other: json!(tb.rows.len()) };
            changes.push(changed(Kind::Table, side(ai, ra), side(bi, rb), vec![p]));
        }
        return changes;
    }
    let (cols, rows) = if work.strict_table { axes::align(ta, tb) } else { edit_axes(ta, tb) };
    work.fell_back |= cols.fell_back || rows.fell_back;
    let col_map: HashMap<usize, usize> = cols.pairs.iter().chain(&cols.moves).copied().collect();
    let at = |slide, r: &ShapeRef, row: Option<usize>, column: Option<usize>, text: String| Side {
        row: row.map(|x| x + 1),
        column: column.map(|x| x + 1),
        text: Some(text),
        ..side(slide, r)
    };
    let header = |t: &Table, c: usize| cell_text(t, 0, c);
    let row_text =
        |t: &Table, r: usize| (0..t.rows[r].len()).map(|c| cell_text(t, r, c)).collect::<Vec<_>>().join(" | ");
    let paired_cols: HashSet<usize> = col_map.keys().copied().collect();
    let paired_cols_b: HashSet<usize> = col_map.values().copied().collect();
    for c in (0..columns(ta)).filter(|c| !paired_cols.contains(c)) {
        changes.push(Change::new(Kind::Table, Status::OnlyBase, Some(at(ai, ra, None, Some(c), header(ta, c))), None));
    }
    for c in (0..columns(tb)).filter(|c| !paired_cols_b.contains(c)) {
        changes.push(Change::new(Kind::Table, Status::OnlyOther, None, Some(at(bi, rb, None, Some(c), header(tb, c)))));
    }
    // Rows and columns that moved with their content.
    for &(c, d) in &cols.moves {
        let mut m = Change::new(Kind::Table, Status::Moved, Some(at(ai, ra, None, Some(c), header(ta, c))), None);
        m.other = Some(at(bi, rb, None, Some(d), header(tb, d)));
        changes.push(m);
    }
    for &(r, s) in &rows.moves {
        let mut m = Change::new(Kind::Table, Status::Moved, Some(at(ai, ra, Some(r), None, row_text(ta, r))), None);
        m.other = Some(at(bi, rb, Some(s), None, row_text(tb, s)));
        changes.push(m);
    }
    let row_pairs: Vec<(usize, usize)> = rows.pairs.iter().chain(&rows.moves).copied().collect();
    let paired_rows: HashSet<usize> = row_pairs.iter().map(|p| p.0).collect();
    let paired_rows_b: HashSet<usize> = row_pairs.iter().map(|p| p.1).collect();
    for r in (0..ta.rows.len()).filter(|r| !paired_rows.contains(r)) {
        changes.push(Change::new(
            Kind::Table,
            Status::OnlyBase,
            Some(at(ai, ra, Some(r), None, row_text(ta, r))),
            None,
        ));
    }
    for r in (0..tb.rows.len()).filter(|r| !paired_rows_b.contains(r)) {
        changes.push(Change::new(
            Kind::Table,
            Status::OnlyOther,
            None,
            Some(at(bi, rb, Some(r), None, row_text(tb, r))),
        ));
    }
    let mut cell_pairs: Vec<(usize, usize, usize, usize)> = Vec::new();
    for &(r, s) in &row_pairs {
        for (&c, &d) in &col_map {
            cell_pairs.push((r, c, s, d));
        }
    }
    cell_pairs.sort_unstable();
    for (r, c, s, d) in cell_pairs {
        if c < ta.rows[r].len() && d < tb.rows[s].len() {
            work.compared_cells += 1;
            work.interior_cells += usize::from(r > 0 && c > 0 && s > 0 && d > 0);
        }
        let (x, y) = (cell_text(ta, r, c), cell_text(tb, s, d));
        let merged = |t: &Table, r: usize, c: usize| t.rows[r].get(c).is_some_and(|cell| cell.merged);
        let mut props = Vec::new();
        if merged(ta, r, c) != merged(tb, s, d) {
            props.push(Property { name: "merged", base: json!(merged(ta, r, c)), other: json!(merged(tb, s, d)) });
        }
        // A covered cell shows none of its own fill.
        let fill = |t: &Table, r: usize, c: usize| {
            t.rows[r].get(c).filter(|cell| !cell.merged).and_then(|cell| cell.fill.clone())
        };
        let (fa, fb) = (fill(ta, r, c), fill(tb, s, d));
        let same_text = x == y;
        // A cell's fill, like the formatting of its text, is a format change
        // located at the cell, so the report's formatting toggle hides it.
        let fill_change = (props.is_empty() && fa != fb).then(|| {
            let p = Property { name: "fill", base: opt(fa.as_deref()), other: opt(fb.as_deref()) };
            changed(
                Kind::Format,
                at(ai, ra, Some(r), Some(c), x.clone()),
                at(bi, rb, Some(s), Some(d), y.clone()),
                vec![p],
            )
        });
        if !same_text || !props.is_empty() {
            changes.push(changed(Kind::Table, at(ai, ra, Some(r), Some(c), x), at(bi, rb, Some(s), Some(d), y), props));
        }
        changes.extend(fill_change);
        if same_text && let (Some(ca), Some(cb)) = (ta.rows[r].get(c), tb.rows[s].get(d)) {
            // Unchanged text: its formatting, located at the cell.
            for mut f in text_format_changes(&ca.text, (ai, ra), &cb.text, (bi, rb), (None, None), work.inherited, work)
            {
                for (side, (row, col)) in [(&mut f.base, (r, c)), (&mut f.other, (s, d))] {
                    if let Some(side) = side {
                        side.row = Some(row + 1);
                        side.column = Some(col + 1);
                    }
                }
                changes.push(f);
            }
        }
    }
    changes
}

// ---------------------------------------------------------------------------
// Charts

fn values(series: &Series) -> Value {
    json!(series.values)
}

/// How many series carry each name.
fn name_counts(s: &[Series]) -> HashMap<&str, usize> {
    let mut n: HashMap<&str, usize> = HashMap::new();
    for x in s {
        *n.entry(x.name.as_deref().unwrap_or_default()).or_default() += 1;
    }
    n
}

/// The series' name, when no other series on its side shares it.
fn unique<'a>(s: &'a Series, n: &HashMap<&str, usize>) -> Option<&'a str> {
    s.name.as_deref().filter(|x| n.get(x) == Some(&1))
}

/// Series pair by name where it is unique on both sides, the rest by
/// position; each paired series reports its changed categories and values.
fn chart_changes(a: &Chart, (ai, ra): (usize, &ShapeRef), b: &Chart, (bi, rb): (usize, &ShapeRef)) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut props = Vec::new();
    if a.kinds != b.kinds {
        props.push(Property { name: "kinds", base: json!(a.kinds), other: json!(b.kinds) });
    }
    if a.title != b.title {
        props.push(Property { name: "title", base: opt(a.title.as_deref()), other: opt(b.title.as_deref()) });
    }
    if !props.is_empty() {
        changes.push(changed(Kind::Chart, side(ai, ra), side(bi, rb), props));
    }
    let (na, nb) = (name_counts(&a.series), name_counts(&b.series));
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, s) in a.series.iter().enumerate() {
        if let Some(name) = unique(s, &na)
            && let Some(j) = b.series.iter().position(|t| unique(t, &nb) == Some(name))
        {
            pairs.push((i, j));
        }
    }
    let (used_a, used_b): (HashSet<usize>, HashSet<usize>) =
        (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect());
    let free_a: Vec<usize> = (0..a.series.len()).filter(|i| !used_a.contains(i)).collect();
    let free_b: Vec<usize> = (0..b.series.len()).filter(|j| !used_b.contains(j)).collect();
    pairs.extend(free_a.iter().zip(&free_b).map(|(&i, &j)| (i, j)));
    let (used_a, used_b): (HashSet<usize>, HashSet<usize>) =
        (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect());
    pairs.sort_unstable();
    let named = |slide, r: &ShapeRef, s: &Series| Side { text: s.name.clone(), ..side(slide, r) };
    for (i, s) in a.series.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyBase, Some(named(ai, ra, s)), None));
        let _ = i;
    }
    for (j, s) in b.series.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyOther, None, Some(named(bi, rb, s))));
        let _ = j;
    }
    // Plot order: paired series outside the longest run kept in order.
    let order: Vec<usize> = pairs.iter().map(|p| p.1).collect();
    let in_order: HashSet<usize> = longest_increasing(&order).into_iter().collect();
    for (k, (i, j)) in pairs.into_iter().enumerate() {
        let (x, y) = (&a.series[i], &b.series[j]);
        let mut props = Vec::new();
        if !in_order.contains(&k) {
            props.push(Property { name: "order", base: json!(i + 1), other: json!(j + 1) });
        }
        if x.name != y.name {
            props.push(Property { name: "name", base: opt(x.name.as_deref()), other: opt(y.name.as_deref()) });
        }
        if x.categories != y.categories {
            props.push(Property { name: "categories", base: json!(x.categories), other: json!(y.categories) });
        }
        if x.values != y.values {
            props.push(Property { name: "values", base: values(x), other: values(y) });
        }
        if !props.is_empty() {
            changes.push(changed(Kind::Chart, named(ai, ra, x), named(bi, rb, y), props));
        }
    }
    changes
}

// ---------------------------------------------------------------------------
// Z-order and groups

/// Paired shapes outside the longest run that keeps its stacking order
/// moved forward or back; a shape that changed groups names both. Returns
/// the properties by shape pair, for the caller to add to that pair's
/// shape change.
pub(super) fn arrangement_properties(
    ga: &[(Option<String>, Vec<Option<u32>>)],
    gb: &[(Option<String>, Vec<Option<u32>>)],
    pairs: &[(usize, usize)],
) -> Vec<((usize, usize), Vec<Property>)> {
    let mut out = Vec::new();
    let order: Vec<usize> = pairs.iter().map(|p| p.1).collect();
    let in_order: HashSet<usize> = longest_increasing(&order).into_iter().collect();
    for (k, &(i, j)) in pairs.iter().enumerate() {
        let mut props = Vec::new();
        if !in_order.contains(&k) {
            props.push(Property { name: "zOrder", base: json!(i + 1), other: json!(j + 1) });
        }
        // Groups compare by their ids where written, so moving between two
        // groups of one name still shows; the names are what is reported.
        if ga[i] != gb[j] {
            props.push(Property { name: "group", base: opt(ga[i].0.as_deref()), other: opt(gb[j].0.as_deref()) });
        }
        if !props.is_empty() {
            out.push(((i, j), props));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Comments

fn comment_text(c: &Comment) -> String {
    match &c.author {
        Some(a) => format!("{a}: {}", c.text),
        None => c.text.clone(),
    }
}

/// Comments pair by their text (exactly, then by shared words); a paired
/// comment reports a changed author or replies.
// Two sides (a, b), their indices (i, j), and their comments (x, y).
#[allow(clippy::many_single_char_names)]
pub(super) fn comment_changes(a: &[Comment], ai: usize, b: &[Comment], bi: usize, work: &mut Work) -> Vec<Change> {
    let item = |c: &Comment| {
        let mut tokens: Vec<u64> = words(&c.text).map(|w| hash(&w)).collect();
        tokens.sort_unstable();
        Item { key: None, tokens, shape: 0 }
    };
    let (ia, ib): (Vec<Item>, Vec<Item>) = (a.iter().map(item).collect(), b.iter().map(item).collect());
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut used_b = HashSet::new();
    for (i, x) in a.iter().enumerate() {
        if let Some(j) = (0..b.len()).find(|j| !used_b.contains(j) && b[*j].text == x.text) {
            used_b.insert(j);
            pairs.push((i, j));
        }
    }
    let used_a: HashSet<usize> = pairs.iter().map(|p| p.0).collect();
    let free_a: Vec<usize> = (0..a.len()).filter(|i| !used_a.contains(i)).collect();
    let free_b: Vec<usize> = (0..b.len()).filter(|j| !used_b.contains(j)).collect();
    pairs.extend(best_first(
        &free_a,
        &free_b,
        |i, j| containment(&ia[i], &ib[j]).min(align::similarity(&ia[i], &ib[j]) * 2.0),
        work,
    ));
    pairs.sort_unstable();
    let (used_a, used_b): (HashSet<usize>, HashSet<usize>) =
        (pairs.iter().map(|p| p.0).collect(), pairs.iter().map(|p| p.1).collect());
    let at = |slide, c: &Comment| Side {
        slide,
        shape: None,
        paragraph: None,
        text: Some(comment_text(c)),
        row: None,
        column: None,
    };
    let mut changes = Vec::new();
    for (i, c) in a.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        changes.push(Change::new(Kind::Comment, Status::OnlyBase, Some(at(ai, c)), None));
        let _ = i;
    }
    for (j, c) in b.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(Change::new(Kind::Comment, Status::OnlyOther, None, Some(at(bi, c))));
        let _ = j;
    }
    for (i, j) in pairs {
        let (x, y) = (&a[i], &b[j]);
        let mut props = Vec::new();
        if x.author != y.author {
            props.push(Property { name: "author", base: opt(x.author.as_deref()), other: opt(y.author.as_deref()) });
        }
        if x.replies != y.replies {
            props.push(Property { name: "replies", base: json!(x.replies), other: json!(y.replies) });
        }
        if x.text != y.text || !props.is_empty() {
            let mut c = Change::new(Kind::Comment, Status::Changed, Some(at(ai, x)), Some(at(bi, y)));
            c.properties = props;
            changes.push(c);
        }
    }
    changes
}

// ---------------------------------------------------------------------------
// Sections

/// Sections pair by name, the k-th of a name with the k-th; a paired
/// section whose slides are not the same slides (through the slide
/// pairing) lists both. Ids carry the occurrence (`name#k`), so sections
/// sharing a name keep distinct ids.
pub(super) fn section_changes(
    base: &Presentation,
    other: &Presentation,
    slide_pairs: &[(usize, usize)],
) -> Vec<ObjectChange> {
    let position = |deck: &Presentation| -> HashMap<u32, usize> {
        deck.slides.iter().enumerate().map(|(i, s)| (s.id, i)).collect()
    };
    let (pa, pb) = (position(base), position(other));
    let to_other: HashMap<usize, usize> = slide_pairs.iter().copied().collect();
    let slides_of = |ids: &[u32], pos: &HashMap<u32, usize>| -> Vec<usize> {
        ids.iter().filter_map(|id| pos.get(id).copied()).collect()
    };
    let mut changes = Vec::new();
    let occurrences = |deck: &Presentation| -> Vec<String> {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        deck.sections
            .iter()
            .map(|s| {
                let k = seen.entry(s.name.as_str()).or_default();
                *k += 1;
                format!("{}#{k}", s.name)
            })
            .collect()
    };
    let (oa, ob) = (occurrences(base), occurrences(other));
    let named_b: HashMap<&str, usize> = ob.iter().enumerate().map(|(j, n)| (n.as_str(), j)).collect();
    let mut used_b = HashSet::new();
    for (s, key) in base.sections.iter().zip(&oa) {
        let Some(&j) = named_b.get(key.as_str()) else {
            changes.push(ObjectChange {
                id: format!("section:{key}:-"),
                kind: Kind::Section,
                status: Status::OnlyBase,
                base: Some(json!(s.name)),
                other: None,
                properties: Vec::new(),
            });
            continue;
        };
        used_b.insert(j);
        let t = &other.sections[j];
        let mine: Vec<usize> = slides_of(&s.slide_ids, &pa);
        let theirs: Vec<usize> = slides_of(&t.slide_ids, &pb);
        let mapped: Vec<Option<usize>> = mine.iter().map(|i| to_other.get(i).copied()).collect();
        if mapped != theirs.iter().map(|j| Some(*j)).collect::<Vec<_>>() {
            let one_based = |v: &[usize]| json!(v.iter().map(|x| x + 1).collect::<Vec<_>>());
            changes.push(ObjectChange {
                id: format!("section:{key}:{key}"),
                kind: Kind::Section,
                status: Status::Changed,
                base: Some(json!(s.name)),
                other: Some(json!(t.name)),
                properties: vec![Property { name: "slides", base: one_based(&mine), other: one_based(&theirs) }],
            });
        }
    }
    for (j, t) in other.sections.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(ObjectChange {
            id: format!("section:-:{}", ob[j]),
            kind: Kind::Section,
            status: Status::OnlyOther,
            base: None,
            other: Some(json!(t.name)),
            properties: Vec::new(),
        });
    }
    changes
}

// ---------------------------------------------------------------------------
// Layouts, masters, and themes

/// The k-th of each name, as `name#k`: how template parts pair.
fn occurrence_keys<'a>(names: impl Iterator<Item = Option<&'a str>>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    names
        .map(|n| {
            let n = n.unwrap_or_default().to_owned();
            let k = seen.entry(n.clone()).or_default();
            *k += 1;
            format!("{n}#{k}")
        })
        .collect()
}

fn levels_json(levels: &Levels, only: &[usize]) -> Value {
    json!(
        only.iter()
            .filter_map(|&n| levels.get(n).map(|l| json!({"level": n + 1, "paragraph": l.paragraph, "run": l.run})))
            .collect::<Vec<_>>()
    )
}

/// The levels two list styles differ at.
fn differing_levels(a: &Levels, b: &Levels) -> Vec<usize> {
    let empty = LevelStyle::default();
    (0..a.len().max(b.len())).filter(|&n| a.get(n).unwrap_or(&empty) != b.get(n).unwrap_or(&empty)).collect()
}

fn placeholder_json(s: &Shape) -> Value {
    let key =
        s.placeholder.as_ref().map(|p| if p.index == 0 { p.kind.clone() } else { format!("{}:{}", p.kind, p.index) });
    let g = s.geometry.map(|g| {
        json!({"x": points(g.x), "y": points(g.y), "width": points(g.cx), "height": points(g.cy),
               "rotation": g.rotation as f64 / 60_000.0, "flipH": g.flip_h, "flipV": g.flip_v})
    });
    json!({"placeholder": key, "name": s.name, "geometry": g})
}

/// Two placeholders' geometry differs beyond the tolerance (or one has
/// none).
fn moved(a: Option<&Geometry>, b: Option<&Geometry>, tolerance: i64) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => !geometry_properties(x, y, tolerance).is_empty(),
        (x, y) => x != y,
    }
}

/// What two shapes' styles (`p:style`) give them differently, by part,
/// leaving out a part neither shape shows: a fill both write themselves, a
/// line both leave out or write in full, and the fill of a connector or
/// the font of a shape without text. An effect always counts: a shape's
/// own (`a:effectLst`), which would hide it, is not read (TODO.md).
fn style_properties(a: &Shape, b: &Shape) -> Vec<Property> {
    let none = ShapeStyle::default();
    let (x, y) = (a.style.as_ref().unwrap_or(&none), b.style.as_ref().unwrap_or(&none));
    let both = |test: &dyn Fn(&Shape) -> bool| test(a) && test(b);
    let own_line = |s: &Shape| {
        s.line.as_ref().is_some_and(|l| l.is_none() || (l.attributes.contains_key("w") && l.parts.contains_key(&0)))
    };
    let textless = |s: &Shape| s.text.iter().flatten().all(|p| p.runs.is_empty());
    let mut props = Vec::new();
    for (name, p, q, hidden) in [
        ("lineStyle", &x.line, &y.line, both(&own_line)),
        ("fillStyle", &x.fill, &y.fill, both(&|s| s.fill.is_some() || s.kind == ShapeKind::Connector)),
        ("effectStyle", &x.effect, &y.effect, false),
        ("fontStyle", &x.font, &y.font, both(&textless)),
    ] {
        if p != q && !hidden {
            props.push(Property { name, base: opt(p.as_deref()), other: opt(q.as_deref()) });
        }
    }
    props
}

/// What a table sets for all its cells: its style, the parts of the style
/// it turns on, and its background. Styles are told apart by id, since
/// PowerPoint names its own in the language it runs in, and shown by name
/// where the names tell them apart.
fn table_properties(a: &Table, b: &Table) -> Vec<Property> {
    let mut props = Vec::new();
    if a.style != b.style {
        let named = a.style_name != b.style_name;
        let shown = |t: &Table| opt(t.style_name.as_deref().filter(|_| named).or(t.style.as_deref()));
        props.push(Property { name: "style", base: shown(a), other: shown(b) });
    }
    for ((name, x), y) in TABLE_OPTIONS.into_iter().zip(a.options).zip(b.options) {
        if x != y {
            props.push(Property { name, base: json!(x), other: json!(y) });
        }
    }
    if a.fill != b.fill {
        props.push(Property { name: "fill", base: opt(a.fill.as_deref()), other: opt(b.fill.as_deref()) });
    }
    props
}

/// Placeholders of two template parts paired by type and index (the k-th of
/// a key with the k-th, so repeated keys pair the same way whichever side
/// is the base); each pair whose geometry (beyond the tolerance), fill,
/// line, or list style differs, and each one on one side only.
// Two sides (a, b), their placeholders (x, y), and an occurrence (n).
#[allow(clippy::many_single_char_names)]
fn placeholder_properties(a: &[Shape], b: &[Shape], tolerance: i64) -> Vec<Property> {
    type Key = (String, u32);
    let of = |shapes: &[Shape]| -> (Vec<Key>, HashMap<Key, Vec<Shape>>) {
        let mut order = Vec::new();
        let mut map: HashMap<Key, Vec<Shape>> = HashMap::new();
        for s in shapes.iter().flat_map(Shape::walk) {
            let Some(p) = &s.placeholder else { continue };
            let k = (p.kind.clone(), p.index);
            if !map.contains_key(&k) {
                order.push(k.clone());
            }
            map.entry(k).or_default().push(s.clone());
        }
        (order, map)
    };
    let ((oa, ma), (ob, mb)) = (of(a), of(b));
    let none: Vec<Shape> = Vec::new();
    let mut props = Vec::new();
    for k in oa.iter().chain(ob.iter().filter(|k| !ma.contains_key(*k))) {
        let (xs, ys) = (ma.get(k).unwrap_or(&none), mb.get(k).unwrap_or(&none));
        for n in 0..xs.len().max(ys.len()) {
            match (xs.get(n), ys.get(n)) {
                (Some(x), Some(y)) => {
                    let styles = |s: &Shape| s.list_style.clone().unwrap_or_default();
                    let levels = differing_levels(&styles(x), &styles(y));
                    // A line drawn on neither side still counts here: a slide
                    // that writes only a colour takes its width.
                    let (fill, line) = (x.fill != y.fill, x.line != y.line);
                    if moved(x.geometry.as_ref(), y.geometry.as_ref(), tolerance) || fill || line || !levels.is_empty()
                    {
                        let with = |s: &Shape| {
                            let mut v = placeholder_json(s);
                            v["style"] = levels_json(&styles(s), &levels);
                            if fill {
                                v["fill"] = opt(s.fill.as_deref());
                            }
                            if line {
                                v["line"] = line_json(s.line.as_ref());
                            }
                            v
                        };
                        props.push(Property { name: "placeholder", base: with(x), other: with(y) });
                    }
                }
                (Some(x), None) => {
                    props.push(Property { name: "placeholder", base: placeholder_json(x), other: Value::Null });
                }
                (None, Some(y)) => {
                    props.push(Property { name: "placeholder", base: Value::Null, other: placeholder_json(y) });
                }
                (None, None) => {}
            }
        }
    }
    props
}

fn theme_properties(a: Option<&Theme>, b: Option<&Theme>) -> Vec<Property> {
    let empty = Theme::default();
    let (a, b) = (a.unwrap_or(&empty), b.unwrap_or(&empty));
    let mut props = Vec::new();
    for (name, x, y) in [
        ("name", &a.name, &b.name),
        ("majorFont", &a.major, &b.major),
        ("minorFont", &a.minor, &b.minor),
        ("majorFontEastAsian", &a.major_east_asian, &b.major_east_asian),
        ("minorFontEastAsian", &a.minor_east_asian, &b.minor_east_asian),
        ("majorFontComplex", &a.major_complex, &b.major_complex),
        ("minorFontComplex", &a.minor_complex, &b.minor_complex),
    ] {
        if x != y {
            props.push(Property { name, base: opt(x.as_deref()), other: opt(y.as_deref()) });
        }
    }
    for slot in crate::model::THEME_COLORS {
        let (x, y) = (a.colors.get(slot), b.colors.get(slot));
        if x != y {
            props.push(Property { name: slot, base: opt(x.map(String::as_str)), other: opt(y.map(String::as_str)) });
        }
    }
    props
}

fn object(
    kind: Kind,
    status: Status,
    id: String,
    base: Option<&str>,
    other: Option<&str>,
    properties: Vec<Property>,
) -> ObjectChange {
    ObjectChange { id, kind, status, base: base.map(|s| json!(s)), other: other.map(|s| json!(s)), properties }
}

/// A template part's shapes other than placeholders (a logo, a band), as a
/// fingerprint of what they show and a count: they show on every slide.
/// Relationship ids and part names are left out, so a picture re-saved
/// under another name with the same bytes is the same.
fn decoration(shapes: &[Shape]) -> (u64, usize) {
    let mut seen = String::new();
    let mut count = 0;
    for s in shapes.iter().filter(|s| s.placeholder.is_none()).flat_map(Shape::walk) {
        count += 1;
        let text: Vec<String> = s.text.iter().flatten().map(Paragraph::compared).collect();
        let _ = write!(
            seen,
            "{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?};",
            s.kind,
            s.name,
            s.geometry,
            s.outline,
            s.fill,
            s.line,
            s.style,
            text,
            s.image.as_ref().map(|i| (i.hash, i.crop.clone())),
            s.table,
            s.chart.as_ref().map(|c| &c.data)
        );
    }
    (super::hash(&seen), count)
}

fn decoration_property(a: &[Shape], b: &[Shape]) -> Option<Property> {
    let (da, db) = (decoration(a), decoration(b));
    (da.0 != db.0).then(|| Property { name: "shapes", base: json!(da.1), other: json!(db.1) })
}

fn master_properties(a: &MasterDef, b: &MasterDef, tolerance: i64) -> Vec<Property> {
    let mut props = placeholder_properties(&a.shapes, &b.shapes, tolerance);
    props.extend(decoration_property(&a.shapes, &b.shapes));
    for (name, x, y) in [
        ("titleStyle", &a.title_style, &b.title_style),
        ("bodyStyle", &a.body_style, &b.body_style),
        ("otherStyle", &a.other_style, &b.other_style),
    ] {
        let levels = differing_levels(x, y);
        if !levels.is_empty() {
            props.push(Property { name, base: levels_json(x, &levels), other: levels_json(y, &levels) });
        }
    }
    props
}

/// Masters pair by name (the k-th of a name with the k-th), their layouts
/// by name within paired masters; a changed master, layout, or theme is
/// one change here, not one per slide that inherits from it.
pub(super) fn template_changes(base: &Presentation, other: &Presentation, tolerance: i64) -> Vec<ObjectChange> {
    let (ta, tb) = (&base.template, &other.template);
    let ka = occurrence_keys(ta.masters.iter().map(|m| m.name.as_deref()));
    let kb = occurrence_keys(tb.masters.iter().map(|m| m.name.as_deref()));
    let mut changes = Vec::new();
    let mut master_pairs: Vec<(usize, usize)> = Vec::new();
    for (i, key) in ka.iter().enumerate() {
        match kb.iter().position(|k| k == key) {
            Some(j) => master_pairs.push((i, j)),
            None => changes.push(object(
                Kind::Master,
                Status::OnlyBase,
                format!("master:{key}:-"),
                Some(key),
                None,
                Vec::new(),
            )),
        }
    }
    for (j, key) in kb.iter().enumerate() {
        if !master_pairs.iter().any(|p| p.1 == j) {
            changes.push(object(
                Kind::Master,
                Status::OnlyOther,
                format!("master:-:{key}"),
                None,
                Some(key),
                Vec::new(),
            ));
        }
    }
    let levels = differing_levels(&ta.default_style, &tb.default_style);
    if !levels.is_empty() {
        let p = Property {
            name: "defaultTextStyle",
            base: levels_json(&ta.default_style, &levels),
            other: levels_json(&tb.default_style, &levels),
        };
        changes.push(object(Kind::Master, Status::Changed, "defaultTextStyle".to_owned(), None, None, vec![p]));
    }
    // Layouts no master lists pair among themselves, under master `-`.
    let pairs: Vec<(Option<usize>, Option<usize>, String)> = master_pairs
        .iter()
        .map(|&(i, j)| (Some(i), Some(j), ka[i].clone()))
        .chain(std::iter::once((None, None, "-".to_owned())))
        .collect();
    for (mi, mj, key) in &pairs {
        let (i, j) = (*mi, *mj);
        if let (Some(i), Some(j)) = (i, j) {
            let (ma, mb) = (&ta.masters[i], &tb.masters[j]);
            let props = master_properties(ma, mb, tolerance);
            if !props.is_empty() {
                changes.push(object(
                    Kind::Master,
                    Status::Changed,
                    format!("master:{key}:{key}"),
                    Some(key),
                    Some(key),
                    props,
                ));
            }
            let props = theme_properties(ma.theme.as_ref(), mb.theme.as_ref());
            if !props.is_empty() {
                changes.push(object(
                    Kind::Theme,
                    Status::Changed,
                    format!("theme:{key}:{key}"),
                    Some(key),
                    Some(key),
                    props,
                ));
            }
        }
        // This master's layouts, by name.
        let layouts = |t: &crate::model::Template, m: Option<usize>| -> Vec<usize> {
            (0..t.layouts.len()).filter(|&l| t.layouts[l].master == m).collect()
        };
        let (la, lb) = (layouts(ta, i), layouts(tb, j));
        let lka = occurrence_keys(la.iter().map(|&l| ta.layouts[l].name.as_deref()));
        let lkb = occurrence_keys(lb.iter().map(|&l| tb.layouts[l].name.as_deref()));
        for (x, lkey) in la.iter().zip(&lka) {
            let id = |a: &str, b: &str| format!("layout:{key}/{a}:{key}/{b}");
            match lkb.iter().position(|k| k == lkey) {
                Some(y) => {
                    let (sa, sb) = (&ta.layouts[*x].shapes, &tb.layouts[lb[y]].shapes);
                    let mut props = placeholder_properties(sa, sb, tolerance);
                    props.extend(decoration_property(sa, sb));
                    if !props.is_empty() {
                        changes.push(object(
                            Kind::Layout,
                            Status::Changed,
                            id(lkey, lkey),
                            Some(lkey),
                            Some(lkey),
                            props,
                        ));
                    }
                }
                None => {
                    changes.push(object(Kind::Layout, Status::OnlyBase, id(lkey, "-"), Some(lkey), None, Vec::new()));
                }
            }
        }
        for lkey in lkb.iter().filter(|k| !lka.contains(k)) {
            changes.push(object(
                Kind::Layout,
                Status::OnlyOther,
                format!("layout:{key}/-:{key}/{lkey}"),
                None,
                Some(lkey),
                Vec::new(),
            ));
        }
    }
    changes
}

/// A paired group's own geometry, where what it writes differs.
pub(super) fn group_changes(
    ga: &Shape,
    (ai, ra): (usize, &ShapeRef),
    gb: &Shape,
    (bi, rb): (usize, &ShapeRef),
    tolerance: i64,
) -> Vec<Change> {
    match (&ga.geometry, &gb.geometry) {
        (Some(x), Some(y)) if x != y => {
            let props = geometry_properties(x, y, tolerance);
            if props.is_empty() { Vec::new() } else { vec![changed(Kind::Geometry, side(ai, ra), side(bi, rb), props)] }
        }
        _ => Vec::new(),
    }
}

/// Each slide's layout as template comparison names it (`master/layout`,
/// each the k-th of its name), so a slide that moves between two layouts of
/// one name is seen to move.
pub(super) fn layout_keys(deck: &Presentation) -> Vec<Option<String>> {
    let t = &deck.template;
    let masters = occurrence_keys(t.masters.iter().map(|m| m.name.as_deref()));
    let mut seen: HashMap<(Option<usize>, String), usize> = HashMap::new();
    let mut keys: HashMap<&str, String> = HashMap::new();
    for l in &t.layouts {
        let name = l.name.as_deref().unwrap_or_default().to_owned();
        let k = seen.entry((l.master, name.clone())).or_default();
        *k += 1;
        let master = l.master.and_then(|m| masters.get(m)).map_or("-", String::as_str);
        keys.insert(l.part.as_str(), format!("{master}/{name}#{k}"));
    }
    deck.slides.iter().map(|s| s.layout_part.as_deref().and_then(|p| keys.get(p).cloned())).collect()
}
