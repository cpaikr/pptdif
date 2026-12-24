//! What a paired shape differs in (what it is, its text, geometry,
//! formatting, picture, table, chart), where shapes sit (z-order, groups),
//! and the slide's comments.
//!
//! Every function here runs inside one slide pair's fixed orientation (see
//! the parent module), so ties broken by index still mirror.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

use dif_core::align::{self, Item, Options, longest_increasing};
use serde_json::{Value, json};

use super::text::{format_changes, local_differences};
use super::values::{Names, below};
use super::{
    Change, Kind, Paired, Property, ShapeRef, Side, Status, Work, best_first, changed, containment, hash, normalize,
    paragraph_changes, placeholder_key, words,
};
use crate::model::{
    Cell, Chart, ChartRef, Comment, Geometry, Image, Line, Paragraph, Series, Shape, ShapeKind, ShapeStyle,
    TABLE_OPTIONS, Table,
};
use crate::node::{Hash, short, size_and_hash};

const EMU_PER_POINT: f64 = 12_700.0;

fn line_json(line: Option<&Line>) -> Value {
    line.map(Line::to_string).into()
}

/// Points, rounded to hundredths.
pub(super) fn points(emu: i64) -> Value {
    json!((emu as f64 / EMU_PER_POINT * 100.0).round() / 100.0)
}

/// Two different lengths in points, with as many digits as it takes to see
/// that they differ.
fn points_apart(name: &'static str, a: i64, b: i64) -> Property {
    let exact = |emu: i64| json!(emu as f64 / EMU_PER_POINT);
    let (x, y) = (points(a), points(b));
    if x == y { Property::new(name, exact(a), exact(b)) } else { Property::new(name, x, y) }
}

fn degrees(rotation: i64) -> Value {
    json!(rotation as f64 / 60_000.0)
}

/// A position in one value, for a shape that has one on one side only.
pub(super) fn geometry_json(g: Geometry) -> Value {
    json!({"x": points(g.x), "y": points(g.y), "width": points(g.cx), "height": points(g.cy),
           "rotation": degrees(g.rotation), "flipH": g.flip_h, "flipV": g.flip_v})
}

fn geometry_properties(a: Option<Geometry>, b: Option<Geometry>, tolerance: i64) -> Vec<Property> {
    let (Some(a), Some(b)) = (a, b) else {
        if a == b {
            return Vec::new();
        }
        return vec![Property::new("geometry", a.map(geometry_json), b.map(geometry_json))];
    };
    let mut props = Vec::new();
    for (name, x, y) in [("x", a.x, b.x), ("y", a.y, b.y), ("width", a.cx, b.cx), ("height", a.cy, b.cy)] {
        if x.abs_diff(y) > tolerance.unsigned_abs() {
            props.push(points_apart(name, x, y));
        }
    }
    if a.rotation != b.rotation {
        props.push(Property::new("rotation", degrees(a.rotation), degrees(b.rotation)));
    }
    if a.flip_h != b.flip_h {
        props.push(Property::new("flipH", a.flip_h, b.flip_h));
    }
    if a.flip_v != b.flip_v {
        props.push(Property::new("flipV", a.flip_v, b.flip_v));
    }
    // A group draws its members where its own frame and the one their
    // positions are in put them. One that is moved takes both along.
    let apart = |g: Geometry| {
        let along = |inner: i64, own: i64| inner.wrapping_sub(own);
        g.child.map(|(x, y, cx, cy)| [along(x, g.x), along(y, g.y), along(cx, g.cx), along(cy, g.cy)])
    };
    if a.child != b.child && apart(a) != apart(b) {
        let frame = |g: Geometry| {
            g.child.map(
                |(x, y, cx, cy)| json!({"x": points(x), "y": points(y), "width": points(cx), "height": points(cy)}),
            )
        };
        let exact = |g: Geometry| g.child.map(|(x, y, cx, cy)| json!([x, y, cx, cy]));
        let (x, y) = if frame(a) == frame(b) { (exact(a), exact(b)) } else { (frame(a), frame(b)) };
        props.push(Property::new("childFrame", x, y));
    }
    props
}

/// Everything two shapes of a pair differ in. `more` joins what the shapes
/// are: their place among the others.
pub(super) fn shape_changes(
    sa: &Shape,
    (ai, ra): (usize, &ShapeRef),
    sb: &Shape,
    (bi, rb): (usize, &ShapeRef),
    more: Vec<Property>,
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<Change> {
    let own = |kind, props: Vec<Property>| {
        (!props.is_empty()).then(|| changed(kind, Side::shape(ai, ra), Side::shape(bi, rb), props))
    };
    let mut changes = Vec::new();
    let mut props = identity_properties(sa, sb, work);
    props.extend(more);
    changes.extend(own(Kind::Shape, props));
    // What a shape inherits changed when the slide's layout did or the
    // shape now takes after another placeholder.
    let inherited = work.inherited || sa.placeholder != sb.placeholder;
    let (ta, tb) = (sa.text.as_deref().unwrap_or_default(), sb.text.as_deref().unwrap_or_default());
    let (words, pairs) = paragraph_changes(Kind::Text, (ta, ai, Some(ra)), (tb, bi, Some(rb)), work);
    changes.extend(words);

    // Geometry the slide writes differently, compared as it takes effect. A
    // placeholder that writes none on either side sits where its layout
    // puts it, and a layout change is reported once, on the layout.
    if sa.geometry != sb.geometry || inherited {
        let props = geometry_properties(sa.effective_geometry, sb.effective_geometry, tolerance);
        changes.extend(own(Kind::Geometry, props));
    }
    changes.extend(own(Kind::Format, look_properties(sa, sb, inherited, work)));
    // Layouts and masters name the levels of a list style that differ.
    let styles = if work.template { (None, None) } else { (sa.list_style.as_ref(), sb.list_style.as_ref()) };
    changes.extend(format_changes((ta, ai, ra), (tb, bi, rb), &pairs, styles, inherited, &work.names));

    changes.extend(own(Kind::Picture, picture_properties(sa.image.as_ref(), sb.image.as_ref(), work)));
    match (&sa.table, &sb.table) {
        (Some(x), Some(y)) => changes.extend(table_changes(x, (ai, ra), y, (bi, rb), tolerance, work)),
        (None, None) => {}
        (x, y) => {
            let size = |t: &Table| format!("{} x {}", t.rows.len(), columns(t));
            changes.extend(own(Kind::Table, vec![Property::new("table", x.as_ref().map(size), y.as_ref().map(size))]));
        }
    }
    match (&sa.chart, &sb.chart) {
        (Some(x), Some(y)) => changes.extend(chart_changes(x, (ai, ra), y, (bi, rb))),
        (None, None) => {}
        (x, y) => {
            let p = Property::new("chart", x.as_ref().map(chart_shown), y.as_ref().map(chart_shown));
            changes.extend(own(Kind::Chart, vec![p]));
        }
    }
    changes
}

/// What a shape is: its kind, name, and placeholder, whether it shows, and
/// what it says or embeds besides its text.
fn identity_properties(sa: &Shape, sb: &Shape, work: &Work<'_>) -> Vec<Property> {
    let mut props = Vec::new();
    if sa.kind != sb.kind {
        props.push(Property::new("kind", json!(sa.kind), json!(sb.kind)));
    }
    if sa.hidden != sb.hidden {
        props.push(Property::new("hidden", sa.hidden, sb.hidden));
    }
    if sa.name != sb.name {
        props.push(Property::new("name", sa.name.as_str(), sb.name.as_str()));
    }
    // A slide on another layout has that layout's placeholders.
    let (pa, pb) = (placeholder_key(sa), placeholder_key(sb));
    if pa != pb && !work.inherited {
        props.push(Property::new("placeholder", pa, pb));
    }
    props.extend(work.names.differences(&sa.about, &sb.about));
    props
}

/// What a shape looks like apart from its text's formatting.
fn look_properties(sa: &Shape, sb: &Shape, inherited: bool, work: &Work<'_>) -> Vec<Property> {
    let mut props = Vec::new();
    if sa.outline != sb.outline {
        props.push(Property::new("outline", sa.outline.as_deref(), sb.outline.as_deref()));
    }
    // Fill and line as geometry: where the slide writes them differently,
    // the ones in effect. A style on one side only stops what that side
    // would inherit.
    let inherited_paint = inherited || sa.style.is_some() != sb.style.is_some();
    let (fa, fb) = (&sa.effective_fill, &sb.effective_fill);
    let (painted_a, painted_b) = (&sa.painted, &sb.painted);
    if (sa.fill != sb.fill || inherited_paint) && fa != fb && painted_a.0 != painted_b.0 {
        props.push(Property::new("fill", fa.as_deref(), fb.as_deref()));
    }
    let (la, lb) = (&sa.effective_line, &sb.effective_line);
    let invisible = |l: &Option<Line>| l.as_ref().is_some_and(Line::is_none) && !work.template;
    if (sa.line != sb.line || inherited_paint)
        && la != lb
        && painted_a.1 != painted_b.1
        && !(invisible(la) && invisible(lb))
    {
        props.push(Property::new("line", line_json(la.as_ref()), line_json(lb.as_ref())));
    }
    props.extend(work.names.differences(&sa.look, &sb.look));
    props.extend(style_properties(sa, sb));
    let (written, effective) = ((&*sa.text_box, &*sb.text_box), (&*sa.effective_text_box, &*sb.effective_text_box));
    props.extend(
        local_differences(written, effective, inherited, &work.names)
            .into_iter()
            .map(|p| Property { name: format!("textBox.{}", p.name).into(), ..p }),
    );
    props
}

/// `ppt/media/image1.png (24,680 bytes, 5f3a90c1)`: another picture may
/// have the same name.
fn image_shown(image: &Image) -> String {
    match image.content {
        Some((size, hash)) => format!("{} ({})", image.part, size_and_hash(size, hash)),
        None => image.part.clone(),
    }
}

fn picture_properties(a: Option<&Image>, b: Option<&Image>, work: &Work<'_>) -> Vec<Property> {
    let (Some(ia), Some(ib)) = (a, b) else {
        if a == b {
            return Vec::new();
        }
        return vec![Property::new("image", a.map(image_shown), b.map(image_shown))];
    };
    let mut props = Vec::new();
    // Images the deck holds compare by content, others by address or name.
    let what = |i: &Image| (i.content, i.content.is_none().then(|| i.part.clone()));
    if what(ia) != what(ib) {
        props.push(Property::new("image", image_shown(ia), image_shown(ib)));
    }
    if ia.crop != ib.crop {
        props.push(Property::new("crop", ia.crop.as_deref(), ib.crop.as_deref()));
    }
    props.extend(work.names.differences(&ia.look, &ib.look));
    props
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

/// The sizes of a table's columns or rows, all of them, where two that
/// correspond differ beyond the tolerance.
fn size_property(
    name: &'static str,
    (a, b): (&[i64], &[i64]),
    mut pairs: impl Iterator<Item = (usize, usize)>,
    tolerance: i64,
) -> Option<Property> {
    let differs = pairs.any(|(i, j)| match (a.get(i), b.get(j)) {
        (Some(x), Some(y)) => x.abs_diff(*y) > tolerance.unsigned_abs(),
        (x, y) => x.is_some() != y.is_some(),
    });
    let all = |sizes: &[i64]| sizes.iter().map(|&s| points(s)).collect::<Value>();
    let exact = |sizes: &[i64]| sizes.iter().map(|&s| json!(s as f64 / EMU_PER_POINT)).collect::<Value>();
    let sides = if all(a) == all(b) { (exact(a), exact(b)) } else { (all(a), all(b)) };
    differs.then(|| Property::new(name, sides.0, sides.1))
}

/// What two cells look like differently: fill, borders, margins, and the
/// like. A cell covered by a merged neighbour shows none of its own.
fn cell_properties(a: Option<&Cell>, b: Option<&Cell>, work: &Work<'_>) -> Vec<Property> {
    let shown = |c: Option<&Cell>| c.filter(|c| !c.merged).map(|c| c.fill.clone()).unwrap_or_default();
    let (fa, fb) = (shown(a), shown(b));
    let mut props = Vec::new();
    if fa != fb {
        props.push(Property::new("fill", fa, fb));
    }
    let look = |c: Option<&Cell>| c.filter(|c| !c.merged).map(|c| Arc::clone(&c.look)).unwrap_or_default();
    props.extend(work.names.differences(&look(a), &look(b)));
    props
}

fn table_changes(
    ta: &Table,
    (ai, ra): (usize, &ShapeRef),
    tb: &Table,
    (bi, rb): (usize, &ShapeRef),
    tolerance: i64,
    work: &mut Work<'_>,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut props = table_properties(ta, tb);
    props.extend(work.names.differences(&ta.look, &tb.look));
    if !props.is_empty() {
        changes.push(changed(Kind::Table, Side::shape(ai, ra), Side::shape(bi, rb), props));
    }
    let cells = |t: &Table| t.rows.len().saturating_mul(columns(t));
    if cells(ta) > MAX_TABLE_CELLS || cells(tb) > MAX_TABLE_CELLS {
        // Too large to compare cell by cell: one change when anything
        // differs, so the table is never taken as unchanged unread.
        work.tables_by_text = true;
        let content = |t: &Table| {
            let mut hash = Hash::new();
            let _ = write!(hash, "{t:?}");
            hash.finish()
        };
        let hashes = [content(ta), content(tb)];
        if hashes[0] != hashes[1] {
            let rows = [ta.rows.len(), tb.rows.len()];
            let shown = |side: usize| format!("{} rows, {}", rows[side], short(hashes[side]));
            let p = if rows[0] == rows[1] {
                Property::new("cells", shown(0), shown(1))
            } else {
                Property::new("cells", rows[0], rows[1])
            };
            changes.push(changed(Kind::Table, Side::shape(ai, ra), Side::shape(bi, rb), vec![p]));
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
        ..Side::shape(slide, r)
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
    let grid: Vec<Property> = [
        size_property("columnWidths", (&ta.widths, &tb.widths), col_map.iter().map(|(&c, &d)| (c, d)), tolerance),
        size_property("rowHeights", (&ta.heights, &tb.heights), row_pairs.iter().copied(), tolerance),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !grid.is_empty() {
        changes.push(changed(Kind::Geometry, Side::shape(ai, ra), Side::shape(bi, rb), grid));
    }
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
        let (cell_a, cell_b) = (ta.rows[r].get(c), tb.rows[s].get(d));
        // What a cell spans belongs to where it is covered: one that is
        // covered now spans nothing any more.
        let span = |cell: Option<&Cell>| cell.map(|c| json!({"columns": c.span.0, "rows": c.span.1}));
        if merged(ta, r, c) != merged(tb, s, d) {
            props.push(Property::new("merged", merged(ta, r, c), merged(tb, s, d)));
        } else if cell_a.map(|c| c.span) != cell_b.map(|c| c.span) {
            props.push(Property::new("span", span(cell_a), span(cell_b)));
        }
        let same_text = x == y;
        let none: &[Paragraph] = &[];
        let (pa, pb) = (cell_a.map_or(none, |c| &c.text), cell_b.map_or(none, |c| &c.text));
        // The cell stands for its paragraphs: what differs in them besides
        // the words joins its own change.
        let (words, pairs) = paragraph_changes(Kind::Table, (pa, ai, Some(ra)), (pb, bi, Some(rb)), work);
        props.extend(words.into_iter().flat_map(|c| c.properties));
        // A cell's look, like the formatting of its text, is a format change
        // located at the cell, so the report's formatting toggle hides it.
        let look =
            if merged(ta, r, c) == merged(tb, s, d) { cell_properties(cell_a, cell_b, work) } else { Vec::new() };
        let (base, other) = (at(ai, ra, Some(r), Some(c), x), at(bi, rb, Some(s), Some(d), y));
        let look = (!look.is_empty()).then(|| changed(Kind::Format, base.clone(), other.clone(), look));
        let styles = (cell_a.and_then(|c| c.list_style.as_ref()), cell_b.and_then(|c| c.list_style.as_ref()));
        let formats = format_changes((pa, ai, ra), (pb, bi, rb), &pairs, styles, work.inherited, &work.names);
        if !same_text || !props.is_empty() {
            changes.push(changed(Kind::Table, base, other, props));
        }
        changes.extend(look);
        for mut f in formats {
            for (side, (row, col)) in [(&mut f.base, (r, c)), (&mut f.other, (s, d))] {
                if let Some(side) = side {
                    side.row = Some(row + 1);
                    side.column = Some(col + 1);
                }
            }
            changes.push(f);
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

/// `barChart, 3 series, 5f3a90c1`.
fn chart_shown(chart: &ChartRef) -> String {
    let data = chart.data.iter().map(|d| format!("{}, {} series", d.kinds.join(" and "), d.series.len()));
    data.chain(chart.content.map(short)).collect::<Vec<_>>().join(", ")
}

/// Series pair by name where it is unique on both sides, the rest by
/// position; each paired series reports its changed categories and values.
/// What else differs about a chart is reported as one change where its data
/// is the same.
fn chart_changes(
    ca: &ChartRef,
    (ai, ra): (usize, &ShapeRef),
    cb: &ChartRef,
    (bi, rb): (usize, &ShapeRef),
) -> Vec<Change> {
    let changes = match (&ca.data, &cb.data) {
        (Some(a), Some(b)) => data_changes(a, (ai, ra), b, (bi, rb)),
        _ => Vec::new(),
    };
    if changes.is_empty() && ca.content != cb.content {
        let p = Property::new("chart", chart_shown(ca), chart_shown(cb));
        return vec![changed(Kind::Chart, Side::shape(ai, ra), Side::shape(bi, rb), vec![p])];
    }
    changes
}

fn data_changes(a: &Chart, (ai, ra): (usize, &ShapeRef), b: &Chart, (bi, rb): (usize, &ShapeRef)) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut props = Vec::new();
    if a.kinds != b.kinds {
        props.push(Property::new("kinds", json!(a.kinds), json!(b.kinds)));
    }
    if a.title != b.title {
        props.push(Property::new("title", a.title.as_deref(), b.title.as_deref()));
    }
    if !props.is_empty() {
        changes.push(changed(Kind::Chart, Side::shape(ai, ra), Side::shape(bi, rb), props));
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
    let named = |slide, r: &ShapeRef, s: &Series| Side { text: s.name.clone(), ..Side::shape(slide, r) };
    for (i, s) in a.series.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyBase, Some(named(ai, ra, s)), None));
        let _ = i;
    }
    for (j, s) in b.series.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        changes.push(Change::new(Kind::Chart, Status::OnlyOther, None, Some(named(bi, rb, s))));
        let _ = j;
    }
    // Plot order: paired series outside the longest run kept in order.
    let mut moved = out_of_order("order", &pairs);
    for (i, j) in pairs {
        let (x, y) = (&a.series[i], &b.series[j]);
        let mut props: Vec<Property> = moved.remove(&(i, j)).into_iter().collect();
        if x.name != y.name {
            props.push(Property::new("name", x.name.as_deref(), y.name.as_deref()));
        }
        if x.categories != y.categories {
            props.push(Property::new("categories", json!(x.categories), json!(y.categories)));
        }
        if x.values != y.values {
            props.push(Property::new("values", values(x), values(y)));
        }
        if !props.is_empty() {
            changes.push(changed(Kind::Chart, named(ai, ra, x), named(bi, rb, y), props));
        }
    }
    changes
}

// ---------------------------------------------------------------------------
// Z-order and groups

/// Of pairs in base order, those outside the longest run that keeps its
/// order, each with its two places as the property `name`. A place counts
/// what is on one side only, so the two may be one number; then the places
/// among the pairs are told. One whose places there are the same too moved
/// only because the others did.
pub(super) fn out_of_order(name: &'static str, pairs: &[(usize, usize)]) -> HashMap<(usize, usize), Property> {
    let order: Vec<usize> = pairs.iter().map(|p| p.1).collect();
    let in_order: HashSet<usize> = longest_increasing(&order).into_iter().collect();
    let mut sorted = order;
    sorted.sort_unstable();
    let moved = pairs.iter().enumerate().filter(|(k, _)| !in_order.contains(k));
    let places = moved.map(|(k, &(i, j))| {
        let among = (k, sorted.binary_search(&j).unwrap_or(k));
        ((i, j), if i == j { among } else { (i, j) })
    });
    places.filter(|(_, (x, y))| x != y).map(|(pair, (x, y))| (pair, Property::new(name, x + 1, y + 1))).collect()
}

/// Paired shapes that moved forward or back in the stacking order, and
/// those that changed groups, by pair.
pub(super) fn arrangement_properties(paired: &Paired<'_>) -> HashMap<(usize, usize), Vec<Property>> {
    let mut out: HashMap<(usize, usize), Vec<Property>> = HashMap::new();
    for (pair, property) in out_of_order("zOrder", &paired.pairs) {
        out.entry(pair).or_default().push(property);
    }
    let group_pairs: HashSet<(usize, usize)> = paired.group_pairs.iter().copied().collect();
    for &(i, j) in &paired.pairs {
        let paths = [&paired.paths[0][i], &paired.paths[1][j]];
        if paths[0].len() == paths[1].len()
            && paths[0].iter().zip(paths[1]).all(|(&x, &y)| group_pairs.contains(&(x, y)))
        {
            continue;
        }
        // Names tell groups apart, or else ids, or else which of the slide's
        // groups they are.
        let property = Names::told_apart("group".into(), |side, detail| {
            let one = |&g: &usize| {
                let group = paired.groups[side][g];
                match (detail, group.id) {
                    (0, _) | (1, None) => group.name.clone(),
                    (1, Some(id)) => format!("{} (id {id})", group.name),
                    _ => format!("{} (group {} of the slide)", group.name, g + 1),
                }
            };
            let path = paths[side];
            (!path.is_empty()).then(|| path.iter().map(one).collect::<Vec<_>>().join(" / ")).into()
        });
        out.entry((i, j)).or_default().extend(property);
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
    let at = |slide, c: &Comment| Side { text: Some(comment_text(c)), ..Side::slide(slide) };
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
            props.push(Property::new("author", x.author.as_deref(), y.author.as_deref()));
        }
        if x.replies != y.replies {
            props.push(Property::new("replies", json!(x.replies), json!(y.replies)));
        }
        if x.resolved != y.resolved {
            props.push(Property::new("resolved", x.resolved, y.resolved));
        }
        props.extend(work.names.differences(&x.about, &y.about));
        if x.text != y.text || !props.is_empty() {
            changes.push(changed(Kind::Comment, at(ai, x), at(bi, y), props));
        }
    }
    changes
}

// ---------------------------------------------------------------------------
// Styles

/// Where a shape's look has effects of its own.
const EFFECTS: [&str; 2] = ["effects", "effectDag"];

/// What two shapes' styles (`p:style`) give them differently, by part,
/// leaving out a part neither shape shows: a fill both write themselves, a
/// line both leave out or write in full, and the fill of a connector or
/// the font of a shape without text, and an effect where both write their
/// own.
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
        ("effectStyle", &x.effect, &y.effect, both(&|s| EFFECTS.iter().any(|e| below(&s.look, e).next().is_some()))),
        ("fontStyle", &x.font, &y.font, both(&textless)),
    ] {
        if p != q && !hidden {
            props.push(Property::new(name, p.as_deref(), q.as_deref()));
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
        let shown = |t: &Table| t.style_name.clone().filter(|_| named).or_else(|| t.style.clone());
        props.push(Property::new("style", shown(a), shown(b)));
    }
    for ((name, x), y) in TABLE_OPTIONS.into_iter().zip(a.options).zip(b.options) {
        if x != y {
            props.push(Property::new(name, x, y));
        }
    }
    if a.fill != b.fill {
        props.push(Property::new("fill", a.fill.as_deref(), b.fill.as_deref()));
    }
    props
}
