//! The comparison: slides paired by content, shapes paired within each
//! slide pair, and changes reported where they are.
//!
//! - **Slides** are aligned as a sequence ([`dif_core::align`]): a slide's
//!   label is its title, its tokens its paragraphs, and its shape its
//!   layout. Slides left unpaired on both sides are then paired by
//!   similarity regardless of order, so a slide that moved and was edited
//!   is still one slide. The rewrite pass can recover remaining pairs
//!   from distinctive fragments and table labels. A pair outside the longest in-order run is moved.
//! - **Shapes** are a set: they pair by placeholder, then by id and name,
//!   then by name, then by content, and tables then by their row and
//!   column labels ([`pair_shapes`]). Copies that nothing tells apart pair
//!   in order ([`pair_copies`]).
//! - **Paragraphs** of a paired shape, and of the notes, align as a
//!   sequence, so a new bullet is one change.
//!
//! Every pairing runs in a fixed orientation (by a content hash of the two
//! sides) and is turned round when that is not the order given, so swapping
//! the files mirrors the result. Ties break by index, never by hash order.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use dif_core::align::{self, Item, MIN_SIMILARITY, Options, fnv, longest_increasing};
use dif_core::textdiff::{Marker, Marks, Part};
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::model::{Key, Paragraph, Presentation, Shape, ShapeKind, Slide, Table};
use crate::node::Hash;

mod charts;
mod deck;
mod grid;
mod objects;
mod rewrite;
mod text;
mod values;

use text::{ParagraphPair, Shared};
use values::Names;

/// One vocabulary for `--kind` and the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// What belongs to the deck as a whole: its slide size, its custom
    /// shows, its macros.
    Deck,
    /// A slide added, removed, or moved, or what it says besides its
    /// shapes: its visibility, layout, background, transition, animations.
    Slide,
    /// A shape added or removed, or its kind, name, links, or what it
    /// embeds.
    Shape,
    /// A paragraph of a shape's text, or a link on it.
    Text,
    /// A paragraph of the speaker notes.
    Notes,
    /// A shape's position, size, rotation, or flip, or a table's column
    /// widths and row heights, beyond the tolerance.
    Geometry,
    /// Formatting as written: a run's or paragraph's, a shape's outline,
    /// fill, line, effects, and text box, or what only changes how a chart
    /// looks.
    Format,
    /// A table's rows, columns, or cells.
    Table,
    /// A picture's image, crop, or recolouring.
    Picture,
    /// What one reads off a chart: its kinds, titles, series, and figures,
    /// its axes, labels, and legend, and the workbook behind it.
    Chart,
    /// A slide's comments and their replies.
    Comment,
    /// The deck's sections.
    Section,
    /// A slide layout's shapes and what else it says (deck-level).
    Layout,
    /// A slide master's shapes, text styles, and what else it says
    /// (deck-level).
    Master,
    /// A master's theme: its fonts, colours, and styles (deck-level).
    Theme,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::Deck,
        Kind::Slide,
        Kind::Shape,
        Kind::Text,
        Kind::Notes,
        Kind::Geometry,
        Kind::Format,
        Kind::Table,
        Kind::Picture,
        Kind::Chart,
        Kind::Comment,
        Kind::Section,
        Kind::Layout,
        Kind::Master,
        Kind::Theme,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Deck => "deck",
            Kind::Slide => "slide",
            Kind::Shape => "shape",
            Kind::Text => "text",
            Kind::Notes => "notes",
            Kind::Geometry => "geometry",
            Kind::Format => "format",
            Kind::Table => "table",
            Kind::Picture => "picture",
            Kind::Chart => "chart",
            Kind::Comment => "comment",
            Kind::Section => "section",
            Kind::Layout => "layout",
            Kind::Master => "master",
            Kind::Theme => "theme",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Same,
    Changed,
    OnlyBase,
    OnlyOther,
    Moved,
}

impl Status {
    const fn mirrored(self) -> Self {
        match self {
            Status::OnlyBase => Status::OnlyOther,
            Status::OnlyOther => Status::OnlyBase,
            s => s,
        }
    }
}

/// Which shape a change is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShapeRef {
    /// `cNvPr` id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub name: String,
    /// `type` or `type:idx` for a placeholder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// Position among the slide's shapes (groups' members included,
    /// depth first), 1-based: names and ids may repeat.
    #[serde(skip)]
    pub position: usize,
}

/// One side of a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Side {
    /// 1-based position of the slide in its deck.
    pub slide: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<ShapeRef>,
    /// 1-based paragraph, for text and notes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraph: Option<usize>,
    /// 1-based table row and column, for table changes and the formatting
    /// of a cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Side {
    fn slide(slide: usize) -> Self {
        Self { slide, shape: None, paragraph: None, row: None, column: None, text: None }
    }

    fn shape(slide: usize, shape: &ShapeRef) -> Self {
        Self { shape: Some(shape.clone()), ..Self::slide(slide) }
    }
}

/// One thing that differs. The two sides never read the same.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Property {
    /// A word for what readers meet often, else the path in the file.
    pub name: Key,
    pub base: Value,
    pub other: Value,
}

impl Property {
    fn new(name: impl Into<Key>, base: impl Into<Value>, other: impl Into<Value>) -> Self {
        Self { name: name.into(), base: base.into(), other: other.into() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    /// Stable: built from the change's locations, never from list order.
    pub id: String,
    pub kind: Kind,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<Side>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<Property>,
    /// For a paragraph whose text changed: which parts of each side's text did,
    /// when the two share enough words. The output has `[start, end)` UTF-16
    /// ranges for each side.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "marks_by_side")]
    pub marks: Option<Marks>,
}

#[expect(clippy::ref_option, reason = "serde passes the field as it is")]
fn marks_by_side<S: Serializer>(marks: &Option<Marks>, serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Sides {
        base: Vec<(u32, u32)>,
        other: Vec<(u32, u32)>,
    }
    marks.as_ref().map(|m| Sides { base: m.ranges(Part::Removed), other: m.ranges(Part::Added) }).serialize(serializer)
}

impl Change {
    fn new(kind: Kind, status: Status, base: Option<Side>, other: Option<Side>) -> Self {
        Self { id: String::new(), kind, status, base, other, properties: Vec::new(), marks: None }
    }

    fn mirrored(mut self) -> Self {
        std::mem::swap(&mut self.base, &mut self.other);
        self.status = self.status.mirrored();
        for p in &mut self.properties {
            std::mem::swap(&mut p.base, &mut p.other);
        }
        self.marks = self.marks.map(text::mirrored);
        self
    }
}

fn changed(kind: Kind, a: Side, b: Side, properties: Vec<Property>) -> Change {
    let mut c = Change::new(kind, Status::Changed, Some(a), Some(b));
    c.properties = properties;
    c
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlideRef {
    /// 1-based position in the deck.
    pub index: usize,
    /// `sldId` id.
    pub id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TablePair {
    pub base: ShapeRef,
    pub other: ShapeRef,
    pub inferred: bool,
    pub compared_cells: usize,
    pub interior_cells: usize,
    /// None of the data cells correspond, and each side has rows or columns
    /// the other lacks: the table was replaced rather than edited.
    pub replaced: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlidePair {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_pairs: Vec<TablePair>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<String>,
    /// `p<n>`: base slides in order, then slides only in the other deck.
    pub id: String,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<SlideRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<SlideRef>,
    pub moved: bool,
    /// Content evidence recovered a pair after primary slide alignment.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inferred: bool,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeckRef {
    pub file: String,
    pub slides: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignMode {
    /// Slides pair by content.
    #[default]
    Content,
    /// Slide n pairs with slide n.
    Position,
}

#[derive(Debug, Clone, Copy)]
pub struct CompareOptions {
    pub align: AlignMode,
    /// Positions and sizes closer than this, in EMU, are equal.
    pub tolerance: i64,
}

/// Half a point: well under a visible nudge, well over unit-conversion
/// noise.
pub const DEFAULT_TOLERANCE: i64 = 6_350;

impl Default for CompareOptions {
    fn default() -> Self {
        Self { align: AlignMode::Content, tolerance: DEFAULT_TOLERANCE }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub base: DeckRef,
    pub other: DeckRef,
    pub slides: Vec<SlidePair>,
    /// Changes to the deck itself, its sections, layouts, masters, and
    /// themes.
    pub objects: Vec<ObjectChange>,
    /// A slide, shape, paragraph, or table row pairing exceeded its work
    /// bounds somewhere and may have missed the best pairing.
    pub fell_back: bool,
    /// A table was too large to compare by cell: only its text was.
    pub tables_by_text: bool,
}

/// A change to the deck rather than a slide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObjectChange {
    pub id: String,
    pub kind: Kind,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<Property>,
}

// ---------------------------------------------------------------------------
// Tokens

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split_whitespace().map(str::to_lowercase)
}

fn hash(text: &str) -> u64 {
    fnv(&[text.as_bytes()])
}

/// A slide's title: its title or centered-title placeholder's text.
fn title_of(slide: &Slide) -> Option<String> {
    slide
        .all_shapes()
        .find(|s| s.placeholder.as_ref().is_some_and(|p| p.kind == "title" || p.kind == "ctrTitle"))
        .and_then(|s| s.text.as_ref())
        .map(|ps| ps.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n"))
        .filter(|t| !t.trim().is_empty())
}

/// Labels drop whitespace and case, so a title re-spaced or re-cased still
/// pairs.
fn normalize(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// The groups among `shapes`, nested ones included, depth first.
fn groups(shapes: &[Shape]) -> Vec<&Shape> {
    shapes.iter().flat_map(Shape::walk).filter(|s| s.kind == ShapeKind::Group).collect()
}

/// The shapes compared one by one: every shape except groups, whose
/// members stand for them.
fn leaves(shapes: &[Shape]) -> Vec<&Shape> {
    shapes.iter().flat_map(Shape::walk).filter(|s| s.kind != ShapeKind::Group).collect()
}

/// For each of [`leaves`], the groups holding it, outermost first, as
/// indices into [`groups`].
fn group_paths(shapes: &[Shape]) -> Vec<Vec<usize>> {
    fn walk(shapes: &[Shape], path: &mut Vec<usize>, groups: &mut usize, out: &mut Vec<Vec<usize>>) {
        for shape in shapes {
            if shape.kind == ShapeKind::Group {
                path.push(*groups);
                *groups += 1;
                walk(&shape.children, path, groups, out);
                path.pop();
            } else {
                out.push(path.clone());
            }
        }
    }
    let mut out = Vec::new();
    walk(shapes, &mut Vec::new(), &mut 0, &mut out);
    out
}

/// What a shape holds, as tokens: each paragraph (of its text or its table
/// cells), its image, and its chart's title and series names.
fn content_tokens(shape: &Shape) -> Vec<u64> {
    let mut tokens = Vec::new();
    let mut paragraph = |p: &Paragraph| {
        let text = normalize(&p.compared());
        if !text.is_empty() {
            tokens.push(hash(&text));
        }
    };
    shape.text.iter().flatten().for_each(&mut paragraph);
    for cell in shape.table.iter().flat_map(|t| t.rows.iter().flatten()) {
        cell.text.iter().for_each(&mut paragraph);
    }
    if let Some((_, h)) = shape.image.as_ref().and_then(|i| i.content) {
        tokens.push(fnv(&[b"image", &h.to_le_bytes()]));
    }
    if let Some(chart) = &shape.chart {
        for name in chart.title.iter().chain(chart.series.iter().filter_map(|s| s.name.as_ref())) {
            tokens.push(fnv(&[b"chart", normalize(name).as_bytes()]));
        }
    }
    tokens
}

// Keep header and footer placeholders in the actual diff, but never let a common
// footer be the only evidence for an in-place edit.
fn is_running_placeholder(shape: &Shape) -> bool {
    matches!(shape.placeholder.as_ref().map(|p| p.kind.as_str()), Some("sldNum" | "dt" | "ftr" | "hdr"))
}

fn slide_item(slide: &Slide) -> Item {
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

/// What every pairing in one comparison shares: whether any of them ran
/// out of work and settled for less, and the budget for text marks.
#[allow(clippy::struct_excessive_bools)] // Independent per-comparison and per-shape flags.
struct Work<'a> {
    names: Names<'a>,
    strict_table: bool,
    inferred_slide: bool,
    compared_cells: usize,
    interior_cells: usize,
    table_pairs: Vec<TablePair>,
    fell_back: bool,
    tables_by_text: bool,
    marker: Marker,
    /// The slide pair being compared sits on layouts of different names,
    /// so what its shapes inherit differs and is reported on the slide.
    inherited: bool,
    /// Shapes of a layout or master are being compared, which others take
    /// after: what they write counts even where it doesn't show.
    template: bool,
}

/// The most item pairs an order-free pairing scores in full. Beyond it,
/// each item is scored only against items near its own position, and the
/// comparison says it fell back.
const MAX_PAIRING_WORK: usize = 4_000_000;

// ---------------------------------------------------------------------------
// Slide pairing

/// Paired slides `(base, other)`, in base order, and which of them moved.
struct SlideMatch {
    alternatives: Vec<(usize, usize)>,
    inferred: HashSet<(usize, usize)>,
    pairs: Vec<(usize, usize)>,
    moved: HashSet<(usize, usize)>,
    fell_back: bool,
}

fn match_slides(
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
    let alignment = align::align(a, b, Options { positional_equal_gaps: false });
    let mut pairs: Vec<(usize, usize)> = alignment.pairs.iter().chain(&alignment.moves).copied().collect();

    // Slides left on both sides pair by similarity, best first, wherever
    // they sit: a slide moved and edited is still one slide.
    let used_a: HashSet<usize> = pairs.iter().map(|p| p.0).collect();
    let used_b: HashSet<usize> = pairs.iter().map(|p| p.1).collect();
    let free_a: Vec<usize> = (0..a.len()).filter(|i| !used_a.contains(i)).collect();
    let free_b: Vec<usize> = (0..b.len()).filter(|j| !used_b.contains(j)).collect();
    pairs.extend(best_first(&free_a, &free_b, |i, j| align::similarity(&a[i], &b[j]), work));

    // Slides with no title and no content (blank, or holding only what is
    // not compared) say nothing to pair on but their layout: those left on
    // both sides pair in order, layout for layout.
    let used_a: HashSet<usize> = pairs.iter().map(|p| p.0).collect();
    let used_b: HashSet<usize> = pairs.iter().map(|p| p.1).collect();
    let empty = |it: &Item| it.key.is_none() && it.tokens.is_empty();
    let blank_b: Vec<usize> = (0..b.len()).filter(|j| !used_b.contains(j) && empty(&b[*j])).collect();
    let mut next = 0;
    for i in (0..a.len()).filter(|i| !used_a.contains(i) && empty(&a[*i])) {
        if let Some(k) = blank_b[next..].iter().position(|&j| b[j].shape == a[i].shape) {
            pairs.push((i, blank_b[next + k]));
            next += k + 1;
        }
    }

    let (first, second) = if flip { (decks.1, decks.0) } else { decks };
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
    SlideMatch { alternatives, inferred: inferred.into_iter().collect(), pairs, moved, fell_back: alignment.fell_back }
}

/// Pairs items greedily by similarity (at least [`MIN_SIMILARITY`]), the
/// most similar first, ties by index. Within [`MAX_PAIRING_WORK`] every
/// pair is scored; beyond it each item only against those near its own
/// position in the list, and `work` records the fallback.
fn best_first(a: &[usize], b: &[usize], sim: impl Fn(usize, usize) -> f64, work: &mut Work<'_>) -> Vec<(usize, usize)> {
    let band = if a.len().saturating_mul(b.len()) > MAX_PAIRING_WORK {
        work.fell_back = true;
        MAX_PAIRING_WORK / a.len().max(b.len()).max(1) / 2
    } else {
        usize::MAX
    };
    let mut candidates: Vec<(f64, usize, usize)> = Vec::new();
    for (x, &i) in a.iter().enumerate() {
        // Positions scale, so lists of different lengths keep their diagonal.
        let centre = x * b.len() / a.len().max(1);
        let (lo, hi) = (centre.saturating_sub(band), centre.saturating_add(band).min(b.len().saturating_sub(1)));
        for &j in b.get(lo..=hi).unwrap_or_default() {
            let s = sim(i, j);
            if s >= MIN_SIMILARITY {
                candidates.push((s, i, j));
            }
        }
    }
    candidates.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let (mut used_a, mut used_b) = (HashSet::new(), HashSet::new());
    let mut out = Vec::new();
    for (_, i, j) in candidates {
        if !used_a.contains(&i) && !used_b.contains(&j) {
            used_a.insert(i);
            used_b.insert(j);
            out.push((i, j));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Shape pairing

fn placeholder_key(shape: &Shape) -> Option<String> {
    shape.placeholder.as_ref().map(|p| format!("{}:{}", p.kind, p.index))
}

fn shape_ref(shape: &Shape, position: usize) -> ShapeRef {
    ShapeRef {
        id: shape.id,
        name: shape.name.clone(),
        placeholder: shape
            .placeholder
            .as_ref()
            .map(|p| if p.index == 0 { p.kind.clone() } else { format!("{}:{}", p.kind, p.index) }),
        position,
    }
}

fn shape_item(shape: &Shape) -> Item {
    let mut tokens: Vec<u64> = vec![fnv(&[b"kind", &[shape.kind as u8]])];
    for p in shape.text.iter().flatten() {
        tokens.extend(words(&p.compared()).map(|w| hash(&w)));
    }
    // Tables, pictures, and charts weigh in by what they hold.
    if shape.text.is_none() {
        tokens.extend(content_tokens(shape));
    }
    tokens.sort_unstable();
    Item { key: None, tokens, shape: 0 }
}

/// Pairs shapes in steps, each over what is still unpaired, and each only
/// where the key is unique on both sides: placeholder type and index; id
/// and name; name; then content similarity among shapes of one kind; then,
/// for tables, their row and column labels.
fn pair_shapes(a: &[&Shape], b: &[&Shape], work: &mut Work<'_>) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let (mut used_a, mut used_b) = (HashSet::new(), HashSet::new());
    let by_key = |key: &dyn Fn(&Shape) -> Option<String>,
                  pairs: &mut Vec<(usize, usize)>,
                  used_a: &mut HashSet<usize>,
                  used_b: &mut HashSet<usize>| {
        let index = |side: &[&Shape], used: &HashSet<usize>| {
            let mut map: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, s) in side.iter().enumerate() {
                if !used.contains(&i)
                    && let Some(k) = key(s)
                {
                    map.entry(k).or_default().push(i);
                }
            }
            map
        };
        let (ma, mb) = (index(a, used_a), index(b, used_b));
        let mut found: Vec<(usize, usize)> = ma
            .iter()
            .filter_map(|(k, ia)| match (ia.as_slice(), mb.get(k).map(Vec::as_slice)) {
                ([i], Some([j])) => Some((*i, *j)),
                _ => None,
            })
            .collect();
        found.sort_unstable();
        for (i, j) in found {
            used_a.insert(i);
            used_b.insert(j);
            pairs.push((i, j));
        }
    };
    by_key(&placeholder_key, &mut pairs, &mut used_a, &mut used_b);
    by_key(&|s| s.id.map(|id| format!("{id}\u{0}{}", s.name)), &mut pairs, &mut used_a, &mut used_b);
    by_key(
        &|s| (!s.name.is_empty()).then(|| format!("{:?}\u{0}{}", s.kind, s.name)),
        &mut pairs,
        &mut used_a,
        &mut used_b,
    );

    let free_a: Vec<usize> = (0..a.len()).filter(|i| !used_a.contains(i)).collect();
    let free_b: Vec<usize> = (0..b.len()).filter(|j| !used_b.contains(j)).collect();
    let items_a: Vec<Item> = a.iter().map(|s| shape_item(s)).collect();
    let items_b: Vec<Item> = b.iter().map(|s| shape_item(s)).collect();
    // A shape with nothing in it (only its kind token) has nothing to be
    // recognised by once its identity failed to match: it stays unpaired.
    let telling = |it: &Item| it.tokens.len() > 1;
    let alike = best_first(
        &free_a,
        &free_b,
        |i, j| {
            let (x, y) = (&items_a[i], &items_b[j]);
            if a[i].kind == b[j].kind && telling(x) && telling(y) { align::similarity(x, y) } else { 0.0 }
        },
        work,
    );
    for &(i, j) in &alike {
        used_a.insert(i);
        used_b.insert(j);
    }
    pairs.extend(alike);

    // A table pasted again with new figures keeps neither its identity nor
    // most of its cells, only its labels. Content ranks the candidates, so
    // of several tables with the same labels the closest pair.
    let labels = |side: &[&Shape]| -> Vec<Option<(Item, Item)>> {
        side.iter().map(|s| s.table.as_ref().map(objects::table_labels)).collect()
    };
    let (labels_a, labels_b) = (labels(a), labels(b));
    let tables_a: Vec<usize> = free_a.into_iter().filter(|i| !used_a.contains(i) && labels_a[*i].is_some()).collect();
    let tables_b: Vec<usize> = free_b.into_iter().filter(|j| !used_b.contains(j) && labels_b[*j].is_some()).collect();
    pairs.extend(best_first(
        &tables_a,
        &tables_b,
        |i, j| {
            let (Some((rows_a, columns_a)), Some((rows_b, columns_b))) = (&labels_a[i], &labels_b[j]) else {
                return 0.0;
            };
            let labels = align::similarity(rows_a, rows_b).min(align::similarity(columns_a, columns_b));
            if labels >= MIN_SIMILARITY { labels + align::similarity(&items_a[i], &items_b[j]) } else { 0.0 }
        },
        work,
    ));
    pairs.sort_unstable();
    pairs
}

/// Pairs what is still unpaired and shares kind, id, and name, the k-th of
/// them with the k-th: nothing else tells such copies (python-pptx makes
/// them) apart.
fn pair_copies(a: &[&Shape], b: &[&Shape], pairs: &mut Vec<(usize, usize)>) {
    let (used_a, used_b): (HashSet<usize>, HashSet<usize>) = pairs.iter().copied().unzip();
    let key = |s: &Shape| (s.kind as u8, s.id, s.name.clone());
    let mut waiting: HashMap<_, VecDeque<usize>> = HashMap::new();
    for (j, s) in b.iter().enumerate().filter(|(j, _)| !used_b.contains(j)) {
        waiting.entry(key(s)).or_default().push_back(j);
    }
    for (i, s) in a.iter().enumerate().filter(|(i, _)| !used_a.contains(i)) {
        pairs.extend(waiting.get_mut(&key(s)).and_then(VecDeque::pop_front).map(|j| (i, j)));
    }
    pairs.sort_unstable();
}

// ---------------------------------------------------------------------------
// Paragraphs

/// Two paragraphs, or one that only one side has: `(base, other)` 0-based
/// indices with the status, which is `Same` for a pair whose text did not
/// change.
type AlignedParagraph = (Status, Option<usize>, Option<usize>);

/// What two paragraph lists differ by. A blank line added or removed is not
/// reported, unless it counts: see [`blank_lines`].
fn diff_paragraphs(a: &[Paragraph], b: &[Paragraph], work: &mut Work<'_>) -> Vec<AlignedParagraph> {
    let keep = |ps: &[Paragraph]| -> Vec<usize> { (0..ps.len()).filter(|&i| !ps[i].is_blank()).collect() };
    let (ka, kb) = (keep(a), keep(b));
    // The whole text is the label, so an unchanged paragraph anchors as
    // itself; the words let an edited one still pair.
    let item = |p: &Paragraph| {
        let text = p.compared();
        let mut tokens: Vec<u64> = words(&text).map(|w| hash(&w)).collect();
        tokens.sort_unstable();
        Item { key: Some(normalize(&text)), tokens, shape: 0 }
    };
    let ia: Vec<Item> = ka.iter().map(|&i| item(&a[i])).collect();
    let ib: Vec<Item> = kb.iter().map(|&j| item(&b[j])).collect();
    let alignment = align::align(&ia, &ib, Options { positional_equal_gaps: true });
    work.fell_back |= alignment.fell_back;
    let mut out = Vec::new();
    let (mut used_a, mut used_b) = (HashSet::new(), HashSet::new());
    for &(i, j) in &alignment.pairs {
        used_a.insert(i);
        used_b.insert(j);
        let status = if a[ka[i]].compared() == b[kb[j]].compared() { Status::Same } else { Status::Changed };
        out.push((status, Some(ka[i]), Some(kb[j])));
    }
    for &(i, j) in &alignment.moves {
        used_a.insert(i);
        used_b.insert(j);
        out.push((Status::Moved, Some(ka[i]), Some(kb[j])));
    }
    // A paragraph that grew or shrank shares too few words to align, but
    // most of the shorter one's words are in the longer: within each gap
    // between aligned paragraphs, those pair as one edit, without crossing.
    let free_a: Vec<usize> = (0..ka.len()).filter(|i| !used_a.contains(i)).collect();
    let free_b: Vec<usize> = (0..kb.len()).filter(|j| !used_b.contains(j)).collect();
    for (i, j) in ordered_pairs(&free_a, &free_b, &alignment.pairs, |i, j| containment(&ia[i], &ib[j]), work) {
        used_a.insert(i);
        used_b.insert(j);
        out.push((Status::Changed, Some(ka[i]), Some(kb[j])));
    }
    out.extend((0..ka.len()).filter(|i| !used_a.contains(i)).map(|i| (Status::OnlyBase, Some(ka[i]), None)));
    out.extend((0..kb.len()).filter(|j| !used_b.contains(j)).map(|j| (Status::OnlyOther, None, Some(kb[j]))));
    out.sort_by_key(|(_, i, j)| (i.unwrap_or(usize::MAX), j.unwrap_or(usize::MAX)));
    out
}

/// What there is between the same two aligned paragraphs, by side.
#[derive(Default)]
struct Gap {
    /// Blank lines that show, being underlined, struck through, or
    /// highlighted: lines to sign on.
    lines: [Vec<usize>; 2],
    /// Blank lines that don't.
    unseen: [Vec<usize>; 2],
    /// The empty boxes of a `SmartArt`, and by their first text the boxes that
    /// the other side doesn't have.
    boxes: [Vec<usize>; 2],
}

/// Adds the blank paragraphs that count to the `aligned` ones: lines to sign
/// on, and the empty boxes of a `SmartArt`. Between the same two aligned
/// paragraphs, those alike at the start and at the end pair, and the others by
/// their order. A line left over pairs with a blank one of the same length
/// that doesn't show, and an empty box may pair with one whose text the other
/// side doesn't have: somebody filled it, or emptied it.
fn blank_lines(a: &[Paragraph], b: &[Paragraph], aligned: &mut Vec<AlignedParagraph>) {
    let is_empty_box = |p: &Paragraph| p.within.as_ref().is_some_and(|b| b.empty);
    let counts = |p: &Paragraph| is_empty_box(p) || p.is_blank() && p.marks_blanks(|run| &run.effective);
    if !a.iter().chain(b).any(counts) {
        return;
    }
    // Where the aligned ones are, and what only one side has.
    let (mut at, mut alone) = ([Vec::new(), Vec::new()], [HashSet::new(), HashSet::new()]);
    for &(status, i, j) in aligned.iter() {
        match (i, j) {
            (Some(i), Some(j)) if status != Status::Moved => {
                at[0].push(i);
                at[1].push(j);
            }
            (Some(i), None) => _ = alone[0].insert(i),
            (None, Some(j)) => _ = alone[1].insert(j),
            _ => {}
        }
    }
    let mut gaps: BTreeMap<usize, Gap> = BTreeMap::new();
    for (side, ps) in [a, b].into_iter().enumerate() {
        at[side].sort_unstable();
        let begins_box = |i: usize| {
            let Some(own) = &ps[i].within else { return false };
            let mut before = ps[..i].iter().rev().take_while(|p| p.within.as_ref() == Some(own));
            !own.is_connector() && before.all(Paragraph::is_blank)
        };
        for (i, p) in ps.iter().enumerate() {
            let is_new_box = alone[side].contains(&i) && begins_box(i);
            if !is_new_box && !p.is_blank() {
                continue;
            }
            let gap = gaps.entry(at[side].partition_point(|&at| at < i)).or_default();
            let list = if is_new_box || is_empty_box(p) {
                &mut gap.boxes
            } else if counts(p) {
                &mut gap.lines
            } else {
                &mut gap.unseen
            };
            list[side].push(i);
        }
    }

    let same_box = |i: usize, j: usize| {
        let (x, y) = (&a[i], &b[j]);
        x.level == y.level && x.within.as_ref().map(|b| &b.says) == y.within.as_ref().map(|b| &b.says)
    };
    let alike = |i: usize, j: usize| {
        let (x, y) = (&a[i], &b[j]);
        x.is_blank() && y.is_blank() && same_box(i, j) && x.runs == y.runs && x.effective == y.effective
    };
    // Two texts that didn't align are two boxes.
    let one_empty = |i: usize, j: usize| a[i].is_blank() || b[j].is_blank();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for Gap { lines, unseen, boxes } in gaps.values() {
        let [mut x, mut y] = lines.each_ref().map(Vec::as_slice);
        pairs.extend(take_alike(&mut x, &mut y, alike));
        pairs.extend(x.iter().copied().zip(y.iter().copied()));
        let both = x.len().min(y.len());
        pairs.extend(of_one_length((a, &x[both..]), (b, &unseen[1])));
        pairs.extend(of_one_length((b, &y[both..]), (a, &unseen[0])).into_iter().map(|(j, i)| (i, j)));

        let [mut x, mut y] = boxes.each_ref().map(Vec::as_slice);
        pairs.extend(take_alike(&mut x, &mut y, alike));
        pairs.extend(take_alike(&mut x, &mut y, |i, j| one_empty(i, j) && same_box(i, j)));
        pairs.extend(x.iter().copied().zip(y.iter().copied()).filter(|&(i, j)| one_empty(i, j)));
    }
    let (in_a, in_b): (HashSet<usize>, HashSet<usize>) = pairs.iter().copied().unzip();
    aligned.retain(|&(_, i, j)| match (i, j) {
        (Some(i), None) => !in_a.contains(&i),
        (None, Some(j)) => !in_b.contains(&j),
        _ => true,
    });
    aligned.extend(pairs.into_iter().map(|(i, j)| {
        let same = a[i].compared() == b[j].compared();
        (if same { Status::Same } else { Status::Changed }, Some(i), Some(j))
    }));
    let left = |ps: &[Paragraph], paired: &HashSet<usize>| -> Vec<usize> {
        (0..ps.len()).filter(|i| counts(&ps[*i]) && !paired.contains(i)).collect()
    };
    aligned.extend(left(a, &in_a).into_iter().map(|i| (Status::OnlyBase, Some(i), None)));
    aligned.extend(left(b, &in_b).into_iter().map(|j| (Status::OnlyOther, None, Some(j))));
}

/// Takes off two lists what is alike at their starts, and then at their ends.
fn take_alike(a: &mut &[usize], b: &mut &[usize], alike: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    while let ([i, rest_a @ ..], [j, rest_b @ ..]) = (*a, *b)
        && alike(*i, *j)
    {
        out.push((*i, *j));
        (*a, *b) = (rest_a, rest_b);
    }
    while let ([rest_a @ .., i], [rest_b @ .., j]) = (*a, *b)
        && alike(*i, *j)
    {
        out.push((*i, *j));
        (*a, *b) = (rest_a, rest_b);
    }
    out
}

/// Pairs blank lines, by their indices, with the first left on the other side
/// that hold the same blanks.
fn of_one_length(lines: (&[Paragraph], &[usize]), others: (&[Paragraph], &[usize])) -> Vec<(usize, usize)> {
    let mut waiting: HashMap<String, VecDeque<usize>> = HashMap::new();
    if !lines.1.is_empty() {
        for &j in others.1 {
            waiting.entry(others.0[j].compared()).or_default().push_back(j);
        }
    }
    let mut out = Vec::new();
    for &i in lines.1 {
        let other = waiting.get_mut(&lines.0[i].compared()).and_then(VecDeque::pop_front);
        out.extend(other.map(|j| (i, j)));
    }
    out
}

/// Pairs left-over items within each gap between aligned `pairs`, never
/// crossing, for the greatest total score (at least [`MIN_SIMILARITY`]
/// each): a weighted longest common subsequence per gap. A gap beyond
/// [`MAX_PAIRING_WORK`] is left unpaired and `work` records the fallback.
// Dynamic-programming indices (n, m, p, q, s) read best short here.
#[allow(clippy::many_single_char_names)]
fn ordered_pairs(
    free_a: &[usize],
    free_b: &[usize],
    pairs: &[(usize, usize)],
    score: impl Fn(usize, usize) -> f64,
    work: &mut Work<'_>,
) -> Vec<(usize, usize)> {
    // An item's gap is how many aligned pairs come before it.
    let gap_a = |i: usize| pairs.iter().filter(|p| p.0 < i).count();
    let gap_b = |j: usize| pairs.iter().filter(|p| p.1 < j).count();
    let mut gaps: HashMap<usize, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for &i in free_a {
        gaps.entry(gap_a(i)).or_default().0.push(i);
    }
    for &j in free_b {
        gaps.entry(gap_b(j)).or_default().1.push(j);
    }
    let mut keys: Vec<usize> = gaps.keys().copied().collect();
    keys.sort_unstable();
    let mut out = Vec::new();
    for key in keys {
        let (xs, ys) = &gaps[&key];
        if xs.is_empty() || ys.is_empty() {
            continue;
        }
        if xs.len().saturating_mul(ys.len()) > MAX_PAIRING_WORK {
            work.fell_back = true;
            continue;
        }
        let (n, m) = (xs.len(), ys.len());
        let mut best = vec![vec![0.0f64; m + 1]; n + 1];
        for p in (0..n).rev() {
            for q in (0..m).rev() {
                let s = score(xs[p], ys[q]);
                let take = if s >= MIN_SIMILARITY { s + best[p + 1][q + 1] } else { f64::NEG_INFINITY };
                best[p][q] = take.max(best[p + 1][q]).max(best[p][q + 1]);
            }
        }
        let (mut p, mut q) = (0, 0);
        while p < n && q < m {
            let s = score(xs[p], ys[q]);
            if s >= MIN_SIMILARITY && (s + best[p + 1][q + 1] - best[p][q]).abs() < 1e-12 {
                out.push((xs[p], ys[q]));
                (p, q) = (p + 1, q + 1);
            } else if (best[p + 1][q] - best[p][q]).abs() < 1e-12 {
                p += 1;
            } else {
                q += 1;
            }
        }
    }
    out
}

/// The share of the smaller item's tokens found in the larger.
fn containment(a: &Item, b: &Item) -> f64 {
    let small = a.tokens.len().min(b.tokens.len());
    if small == 0 {
        return 0.0;
    }
    let (mut i, mut j, mut shared) = (0, 0, 0usize);
    while i < a.tokens.len() && j < b.tokens.len() {
        match a.tokens[i].cmp(&b.tokens[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                shared += 1;
                i += 1;
                j += 1;
            }
        }
    }
    shared as f64 / small as f64
}

/// What two lists of paragraphs differ in as changes of `kind`: their
/// words, with marks where enough of them are the same, and the links on
/// them. With them the pairs whose formatting compares.
fn paragraph_changes(
    kind: Kind,
    a: (&[Paragraph], usize, Option<&ShapeRef>),
    b: (&[Paragraph], usize, Option<&ShapeRef>),
    work: &mut Work<'_>,
) -> (Vec<Change>, Vec<ParagraphPair>) {
    let side = |(ps, slide, shape): (&[Paragraph], usize, Option<&ShapeRef>), i: usize| Side {
        shape: shape.cloned(),
        paragraph: Some(i + 1),
        text: Some(ps[i].text()),
        ..Side::slide(slide)
    };
    let (mut changes, mut pairs) = (Vec::new(), Vec::new());
    let mut aligned = diff_paragraphs(a.0, b.0, work);
    // How notes are formatted doesn't count.
    if kind != Kind::Notes {
        blank_lines(a.0, b.0, &mut aligned);
        aligned.sort_by_key(|(_, i, j)| (i.unwrap_or(usize::MAX), j.unwrap_or(usize::MAX)));
    }
    for (status, i, j) in aligned {
        let mut change = Change::new(kind, status, i.map(|i| side(a, i)), j.map(|j| side(b, j)));
        if let (Some(i), Some(j)) = (i, j) {
            let (pa, pb) = (&a.0[i], &b.0[j]);
            // A paragraph that moved may be spaced differently as well.
            let words = pa.compared() != pb.compared();
            let mut marks = || work.marker.marks(&pa.text(), &pb.text());
            let shared = if words {
                change.marks = marks();
                Shared::of(change.marks.as_ref())
            } else {
                Shared::All
            };
            change.properties = text::link_properties(pa, pb, &shared, &work.names);
            if words && pa.text() == pb.text() {
                // A number that is typed on one side, or a date in another form.
                change.properties.push(Property::new("fields", text::with_fields(pa), text::with_fields(pb)));
            }
            if status == Status::Same && !change.properties.is_empty() {
                change.status = Status::Changed;
            }
            if !words && change.status != Status::Same {
                change.marks = marks();
            }
            pairs.push(ParagraphPair { base: i, other: j, moved: status == Status::Moved, shared });
        }
        if change.status != Status::Same {
            changes.push(change);
        }
    }
    (changes, pairs)
}

// ---------------------------------------------------------------------------
// One slide pair

fn shape_text(shape: &Shape) -> Option<String> {
    let text: Vec<String> = shape.text.iter().flatten().map(Paragraph::text).collect();
    (!text.is_empty()).then(|| text.join("\n")).filter(|t| !t.trim().is_empty())
}

/// Everything a slide comparison reads, in order, as a hash: two slides
/// with equal fingerprints compare as equal whichever is the base.
fn fingerprint(slide: &Slide) -> u64 {
    let Slide { part: _, layout_part: _, id: _, hidden, layout, shapes, notes, comments, page } = slide;
    let mut hash = Hash::new();
    let _ = write!(hash, "{hidden:?}{layout:?}{shapes:?}{notes:?}{comments:?}{page:?}");
    hash.finish()
}

/// What a slide says, as a hash. It tells most slides apart, for a fraction
/// of what a [`fingerprint`] of a long table costs.
fn text_print(slide: &Slide) -> u64 {
    let mut hash = Hash::new();
    for shape in slide.all_shapes() {
        let cells = shape.table.iter().flat_map(|t| t.rows.iter().flatten()).flat_map(|c| &c.text);
        for paragraph in shape.text.iter().flatten().chain(cells) {
            for run in &paragraph.runs {
                let _ = hash.write_str(&run.text);
            }
            let _ = hash.write_str("\n");
        }
    }
    hash.finish()
}

/// Two slides, layouts, or masters with their shapes paired.
struct Paired<'s> {
    leaves: [Vec<&'s Shape>; 2],
    pairs: Vec<(usize, usize)>,
    groups: [Vec<&'s Shape>; 2],
    group_pairs: Vec<(usize, usize)>,
    /// The groups each leaf is in, as [`group_paths`] gives them.
    paths: [Vec<Vec<usize>>; 2],
}

impl<'s> Paired<'s> {
    fn new(a: &'s [Shape], b: &'s [Shape]) -> Self {
        Self {
            leaves: [leaves(a), leaves(b)],
            pairs: Vec::new(),
            groups: [groups(a), groups(b)],
            group_pairs: Vec::new(),
            paths: [group_paths(a), group_paths(b)],
        }
    }

    /// Lets values name these shapes from here on.
    fn name_shapes(&self, names: &mut Names<'_>) {
        let [a, b] = [0, 1].map(|side| [self.leaves[side].as_slice(), self.groups[side].as_slice()].concat());
        let (la, lb) = (self.leaves[0].len(), self.leaves[1].len());
        let groups = self.group_pairs.iter().map(|&(i, j)| (la + i, lb + j));
        let pairs: Vec<(usize, usize)> = self.pairs.iter().copied().chain(groups).collect();
        names.set_shapes(&a, &b, &pairs);
    }
}

fn compare_slide(
    a: &Slide,
    ai: usize,
    b: &Slide,
    bi: usize,
    tolerance: i64,
    layouts: (Option<&String>, Option<&String>),
    work: &mut Work<'_>,
) -> Vec<Change> {
    // A fixed orientation, as for the slides.
    let in_order = a == b || {
        let (x, y) = (text_print(a), text_print(b));
        if x == y { fingerprint(a) <= fingerprint(b) } else { x < y }
    };
    if in_order {
        return compare_slide_oriented(a, ai, b, bi, tolerance, layouts, work);
    }
    work.names.flip();
    let changes = compare_slide_oriented(b, bi, a, ai, tolerance, (layouts.1, layouts.0), work);
    work.names.flip();
    for pair in &mut work.table_pairs {
        std::mem::swap(&mut pair.base, &mut pair.other);
    }
    changes.into_iter().map(Change::mirrored).collect()
}

fn compare_slide_oriented(
    a: &Slide,
    ai: usize,
    b: &Slide,
    bi: usize,
    tolerance: i64,
    (ka, kb): (Option<&String>, Option<&String>),
    work: &mut Work<'_>,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut paired = Paired::new(&a.shapes, &b.shapes);
    let [la, lb] = &paired.leaves;
    // A slide on another layout (by name, or one of two of a name)
    // inherits from something else: what it inherits is reported.
    work.inherited = a.layout != b.layout || ka != kb;
    let mut pairs = pair_shapes(la, lb, work);
    let inferred = grid::recover(la, lb, &pairs, work);
    pairs.extend(&inferred);
    pair_copies(la, lb, &mut pairs);
    let [ga, gb] = &paired.groups;
    paired.group_pairs = pair_shapes(ga, gb, work);
    pair_copies(ga, gb, &mut paired.group_pairs);
    paired.pairs = pairs;
    paired.name_shapes(&mut work.names);

    let mut props = Vec::new();
    if a.hidden != b.hidden {
        props.push(Property::new("hidden", a.hidden, b.hidden));
    }
    if a.layout != b.layout {
        props.push(Property::new("layout", a.layout.as_deref(), b.layout.as_deref()));
    } else if ka != kb {
        // Two layouts of one name: told apart by master and occurrence.
        props.push(Property::new("layout", ka.cloned(), kb.cloned()));
    }
    props.extend(work.names.page_differences(&a.page, &b.page));
    if !props.is_empty() {
        changes.push(changed(Kind::Slide, Side::slide(ai), Side::slide(bi), props));
    }

    let [la, lb] = &paired.leaves;
    for &(i, j) in &paired.group_pairs {
        let (ga, gb) = (paired.groups[0][i], paired.groups[1][j]);
        let (ra, rb) = (shape_ref(ga, 0), shape_ref(gb, 0));
        changes.extend(objects::shape_changes(ga, (ai, &ra), gb, (bi, &rb), Vec::new(), tolerance, work));
    }
    let (pa, pb): (HashSet<usize>, HashSet<usize>) =
        (paired.pairs.iter().map(|p| p.0).collect(), paired.pairs.iter().map(|p| p.1).collect());
    let shape_side = |slide: usize, shape: &Shape, k: usize| Side {
        text: shape_text(shape),
        ..Side::shape(slide, &shape_ref(shape, k + 1))
    };
    for (i, s) in la.iter().enumerate().filter(|(i, _)| !pa.contains(i)) {
        changes.push(Change::new(Kind::Shape, Status::OnlyBase, Some(shape_side(ai, s, i)), None));
    }
    for (j, s) in lb.iter().enumerate().filter(|(j, _)| !pb.contains(j)) {
        changes.push(Change::new(Kind::Shape, Status::OnlyOther, None, Some(shape_side(bi, s, j))));
    }
    // The members of a group stand for it. One without any is listed itself.
    let empty = |g: &Shape| g.walk().all(|s| s.kind == ShapeKind::Group);
    let (pa, pb): (HashSet<usize>, HashSet<usize>) = paired.group_pairs.iter().copied().unzip();
    let [ga, gb] = &paired.groups;
    for (_, g) in ga.iter().enumerate().filter(|(i, g)| !pa.contains(i) && empty(g)) {
        let side = Side::shape(ai, &shape_ref(g, 0));
        changes.push(Change::new(Kind::Shape, Status::OnlyBase, Some(side), None));
    }
    for (_, g) in gb.iter().enumerate().filter(|(j, g)| !pb.contains(j) && empty(g)) {
        let side = Side::shape(bi, &shape_ref(g, 0));
        changes.push(Change::new(Kind::Shape, Status::OnlyOther, None, Some(side)));
    }
    // Z-order and group moves join the pair's shape change, one per shape.
    let mut arranged = objects::arrangement_properties(&paired);
    for &(i, j) in &paired.pairs {
        let (sa, sb) = (la[i], lb[j]);
        let (ra, rb) = (shape_ref(sa, i + 1), shape_ref(sb, j + 1));
        work.strict_table = work.inferred_slide || inferred.contains(&(i, j));
        work.compared_cells = 0;
        work.interior_cells = 0;
        let arranged = arranged.remove(&(i, j)).unwrap_or_default();
        let found = objects::shape_changes(sa, (ai, &ra), sb, (bi, &rb), arranged, tolerance, work);
        if let (Some(ta), Some(tb)) = (&sa.table, &sb.table) {
            // A single row or column has no data cells to correspond.
            let has_data = |t: &Table| t.rows.len() > 1 && t.rows.iter().any(|r| r.len() > 1);
            let unmatched = |status| found.iter().any(|c| c.kind == Kind::Table && c.status == status);
            work.table_pairs.push(TablePair {
                base: ra,
                other: rb,
                inferred: inferred.contains(&(i, j)),
                compared_cells: work.compared_cells,
                interior_cells: work.interior_cells,
                replaced: work.interior_cells == 0
                    && has_data(ta)
                    && has_data(tb)
                    && unmatched(Status::OnlyBase)
                    && unmatched(Status::OnlyOther),
            });
        }
        changes.extend(found);
    }

    let (na, nb) = (a.notes.as_deref().unwrap_or_default(), b.notes.as_deref().unwrap_or_default());
    changes.extend(paragraph_changes(Kind::Notes, (na, ai, None), (nb, bi, None), work).0);
    changes.extend(objects::comment_changes(&a.comments, ai, &b.comments, bi, work));
    changes
}

// ---------------------------------------------------------------------------
// The whole comparison

fn slide_ref(slide: &Slide, index: usize) -> SlideRef {
    SlideRef { index, id: slide.id, title: title_of(slide) }
}

fn locator(side: Option<&Side>) -> String {
    let Some(side) = side else { return "-".to_owned() };
    let mut out = String::new();
    if let Some(shape) = &side.shape {
        match shape.id {
            Some(id) => {
                let _ = write!(out, "s{id}");
            }
            None => {
                let _ = write!(out, "n{}", shape.position);
            }
        }
    } else {
        out.push_str("slide");
    }
    if let Some(p) = side.paragraph {
        let _ = write!(out, ".{p}");
    }
    match (side.row, side.column) {
        (Some(r), Some(c)) => {
            let _ = write!(out, ".r{r}c{c}");
        }
        (Some(r), None) => {
            let _ = write!(out, ".r{r}");
        }
        (None, Some(c)) => {
            let _ = write!(out, ".c{c}");
        }
        (None, None) => {}
    }
    out
}

/// Gives every change an id from its locations, unique within the
/// comparison: a shape id repeated on one slide gets a `~n` suffix.
fn assign_ids(pair: &mut SlidePair) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for c in &mut pair.changes {
        let id = format!("{}:{}:{}:{}", pair.id, c.kind.as_str(), locator(c.base.as_ref()), locator(c.other.as_ref()));
        let n = seen.entry(id.clone()).or_insert(0);
        *n += 1;
        c.id = if *n == 1 { id } else { format!("{id}~{n}") };
    }
}

pub fn compare(
    base_file: &str,
    base: &Presentation,
    other_file: &str,
    other: &Presentation,
    options: CompareOptions,
) -> Comparison {
    let ia: Vec<Item> = base.slides.iter().map(slide_item).collect();
    let ib: Vec<Item> = other.slides.iter().map(slide_item).collect();
    let mut work = Work {
        names: Names::new(base, other, &[]),
        strict_table: false,
        inferred_slide: false,
        compared_cells: 0,
        interior_cells: 0,
        table_pairs: Vec::new(),
        fell_back: false,
        tables_by_text: false,
        marker: Marker::default(),
        inherited: false,
        template: false,
    };
    let (layout_a, layout_b) = (deck::layout_keys(base), deck::layout_keys(other));
    let matched = match_slides((base, other), &ia, &ib, options.align, &mut work);
    work.names = Names::new(base, other, &matched.pairs);
    let by_base: HashMap<usize, usize> = matched.pairs.iter().copied().collect();
    let paired_other: HashSet<usize> = matched.pairs.iter().map(|p| p.1).collect();

    let mut slides = Vec::new();
    for (i, a) in base.slides.iter().enumerate() {
        let n = slides.len() + 1;
        let (status, other_ref, moved, mut changes) = if let Some(&j) = by_base.get(&i) {
            {
                let b = &other.slides[j];
                let moved = matched.moved.contains(&(i, j));
                let keys = (layout_a.get(i).and_then(Option::as_ref), layout_b.get(j).and_then(Option::as_ref));
                work.inferred_slide = matched.inferred.contains(&(i, j));
                let changes = compare_slide(a, i + 1, b, j + 1, options.tolerance, keys, &mut work);
                let status = if moved {
                    Status::Moved
                } else if changes.is_empty() {
                    Status::Same
                } else {
                    Status::Changed
                };
                (status, Some(slide_ref(b, j + 1)), moved, changes)
            }
        } else {
            {
                let side = Side { text: title_of(a), ..Side::slide(i + 1) };
                (Status::OnlyBase, None, false, vec![Change::new(Kind::Slide, Status::OnlyBase, Some(side), None)])
            }
        };
        if moved {
            let j = by_base[&i];
            let from = Side { text: title_of(a), ..Side::slide(i + 1) };
            let to = Side { text: title_of(&other.slides[j]), ..Side::slide(j + 1) };
            changes.insert(0, Change::new(Kind::Slide, Status::Moved, Some(from), Some(to)));
        }
        slides.push(SlidePair {
            id: format!("p{n}"),
            status,
            base: Some(slide_ref(a, i + 1)),
            other: other_ref,
            table_pairs: std::mem::take(&mut work.table_pairs),
            related: Vec::new(),
            inferred: by_base.get(&i).is_some_and(|&j| matched.inferred.contains(&(i, j))),
            moved,
            changes,
        });
    }
    for (j, b) in other.slides.iter().enumerate().filter(|(j, _)| !paired_other.contains(j)) {
        let n = slides.len() + 1;
        let side = Side { text: title_of(b), ..Side::slide(j + 1) };
        slides.push(SlidePair {
            id: format!("p{n}"),
            status: Status::OnlyOther,
            base: None,
            other: Some(slide_ref(b, j + 1)),
            moved: false,
            inferred: false,
            table_pairs: Vec::new(),
            related: Vec::new(),
            changes: vec![Change::new(Kind::Slide, Status::OnlyOther, None, Some(side))],
        });
    }
    let other_positions: HashMap<_, _> =
        slides.iter().enumerate().filter_map(|(i, p)| Some((p.other.as_ref()?.index - 1, i))).collect();
    for (i, j) in matched.alternatives {
        let k = other_positions[&j];
        for (from, to) in [(i, k), (k, i)] {
            let id = slides[to].id.clone();
            slides[from].related.push(id);
        }
    }
    for pair in &mut slides {
        pair.related.sort_unstable();
        assign_ids(pair);
    }
    let objects = deck::changes(base, other, &matched.pairs, options.tolerance, &mut work);
    Comparison {
        base: DeckRef { file: base_file.to_owned(), slides: base.slides.len() },
        other: DeckRef { file: other_file.to_owned(), slides: other.slides.len() },
        slides,
        objects,
        fell_back: matched.fell_back || work.fell_back,
        tables_by_text: work.tables_by_text,
    }
}

// ---------------------------------------------------------------------------
// The listing: filters, limits, and the summary

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub slides_changed: usize,
    pub slides_only_base: usize,
    pub slides_only_other: usize,
    pub slides_moved: usize,
    /// Changes by kind, every kind listed.
    pub changes: BTreeMap<&'static str, usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    /// Only slide pairs with this 1-based slide on either side.
    pub slide: Option<usize>,
    /// Only these kinds; empty means all.
    pub kinds: Vec<Kind>,
    /// The most changes to list; 0 lists every change.
    pub limit: usize,
    /// Also list slide pairs with no changes.
    pub all: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub base: DeckRef,
    pub other: DeckRef,
    pub summary: Summary,
    /// Changes listed after filters and the limit.
    pub listed: usize,
    /// Changes the limit cut, by slide pair (or `objects`) and kind.
    pub omitted: BTreeMap<String, BTreeMap<&'static str, usize>>,
    pub slides: Vec<SlidePair>,
    /// Deck-level changes; `--slide` leaves them out.
    pub objects: Vec<ObjectChange>,
}

pub fn summarize(comparison: &Comparison) -> Summary {
    let mut summary = Summary { changes: Kind::ALL.iter().map(|k| (k.as_str(), 0)).collect(), ..Summary::default() };
    for pair in &comparison.slides {
        match pair.status {
            Status::Changed => summary.slides_changed += 1,
            Status::OnlyBase => summary.slides_only_base += 1,
            Status::OnlyOther => summary.slides_only_other += 1,
            Status::Moved => {
                summary.slides_moved += 1;
                // A moved slide may be edited as well.
                if pair.changes.iter().any(|c| c.status != Status::Moved || c.kind != Kind::Slide) {
                    summary.slides_changed += 1;
                }
            }
            Status::Same => {}
        }
        for c in &pair.changes {
            *summary.changes.entry(c.kind.as_str()).or_default() += 1;
        }
    }
    for o in &comparison.objects {
        *summary.changes.entry(o.kind.as_str()).or_default() += 1;
    }
    summary
}

pub fn listing(comparison: &Comparison, filter: &Filter) -> Listing {
    let mut listed = 0;
    let mut omitted: BTreeMap<String, BTreeMap<&'static str, usize>> = BTreeMap::new();
    let mut slides = Vec::new();
    for pair in &comparison.slides {
        let on = |r: &Option<SlideRef>| r.as_ref().map(|r| r.index);
        if let Some(n) = filter.slide
            && on(&pair.base) != Some(n)
            && on(&pair.other) != Some(n)
        {
            continue;
        }
        let wanted: Vec<&Change> =
            pair.changes.iter().filter(|c| filter.kinds.is_empty() || filter.kinds.contains(&c.kind)).collect();
        // `--all` lists slides with no changes at all, whatever the kinds.
        if wanted.is_empty() && !(filter.all && pair.changes.is_empty()) {
            continue;
        }
        let mut kept = Vec::new();
        for c in wanted {
            if filter.limit == 0 || listed < filter.limit {
                listed += 1;
                kept.push(c.clone());
            } else {
                *omitted.entry(pair.id.clone()).or_default().entry(c.kind.as_str()).or_default() += 1;
            }
        }
        slides.push(SlidePair {
            id: pair.id.clone(),
            status: pair.status,
            base: pair.base.clone(),
            other: pair.other.clone(),
            moved: pair.moved,
            inferred: pair.inferred,
            table_pairs: pair.table_pairs.clone(),
            related: pair.related.clone(),
            changes: kept,
        });
    }
    // Deck-level changes share the limit; `--slide` leaves them out.
    let mut objects: Vec<ObjectChange> = Vec::new();
    if filter.slide.is_none() {
        for o in comparison.objects.iter().filter(|o| filter.kinds.is_empty() || filter.kinds.contains(&o.kind)) {
            if filter.limit == 0 || listed < filter.limit {
                listed += 1;
                objects.push(o.clone());
            } else {
                *omitted.entry("objects".to_owned()).or_default().entry(o.kind.as_str()).or_default() += 1;
            }
        }
    }
    Listing {
        base: comparison.base.clone(),
        other: comparison.other.clone(),
        summary: summarize(comparison),
        listed,
        omitted,
        slides,
        objects,
    }
}
