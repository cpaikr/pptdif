//! Read views over a [`Presentation`]: serializable results the CLI prints.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;

use crate::model::{CUSTOM_SHOWS, Cell, Chart, DeckFormat, Master, Presentation, ShapeKind, Slide, Table, Warning};

/// Points per EMU.
const EMU_PER_POINT: f64 = 12_700.0;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideSize {
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideSummary {
    /// 1-based position in the show.
    pub index: usize,
    /// `sldId` id: stable while the slide stays in this file.
    pub id: u32,
    pub hidden: bool,
    pub layout: Option<Arc<str>>,
    pub section: Option<String>,
    /// Shapes other than groups, group members included.
    pub shapes: usize,
    pub groups: usize,
    pub placeholders: usize,
    pub pictures: usize,
    pub tables: usize,
    pub charts: usize,
    pub notes: bool,
    pub comments: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSummary {
    pub name: String,
    pub slides: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub file: String,
    pub format: DeckFormat,
    pub slide_size: Option<SlideSize>,
    pub slides: Vec<SlideSummary>,
    pub sections: Vec<SectionSummary>,
    pub masters: Vec<Master>,
}

/// What a deck holds that neither [`inspect`] nor [`text`] shows, though a
/// comparison lists it where it differs.
pub fn not_shown(deck: &Presentation) -> Option<Warning> {
    let shapes = || deck.slides.iter().flat_map(Slide::all_shapes);
    let of_kind = |kind| shapes().filter(|s| s.kind == kind).count();
    let counted = [
        (of_kind(ShapeKind::Diagram), "SmartArt diagram", "SmartArt diagrams"),
        (of_kind(ShapeKind::OleObject), "embedded or linked object", "embedded or linked objects"),
        (shapes().filter(|s| s.media).count(), "video or audio clip", "video or audio clips"),
        (of_kind(ShapeKind::Ink), "ink drawing", "ink drawings"),
        (of_kind(ShapeKind::OtherFrame), "other graphic frame", "other graphic frames"),
        (deck.slides.iter().filter(|s| s.page.is_animated()).count(), "slide's animations", "slides' animations"),
    ];
    let counted = counted.into_iter().filter(|(n, ..)| *n > 0);
    let mut parts: Vec<String> =
        counted.map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many })).collect();
    if deck.properties.keys().any(|k| k.starts_with(CUSTOM_SHOWS)) {
        parts.push("custom shows".to_owned());
    }
    if deck.properties.contains_key("macros") {
        parts.push("VBA macros".to_owned());
    }
    (!parts.is_empty()).then(|| Warning {
        code: "not_compared",
        message: format!("not shown here: {}; `pptdif compare` lists them where they differ", parts.join(", ")),
    })
}

fn summarize(index: usize, slide: &Slide, section: Option<&str>) -> SlideSummary {
    let mut summary = SlideSummary {
        index,
        id: slide.id,
        hidden: slide.hidden,
        layout: slide.layout.clone(),
        section: section.map(str::to_owned),
        shapes: 0,
        groups: 0,
        placeholders: 0,
        pictures: 0,
        tables: 0,
        charts: 0,
        notes: slide.notes.is_some(),
        comments: slide.comments.len(),
    };
    for shape in slide.all_shapes() {
        match shape.kind {
            ShapeKind::Group => {
                summary.groups += 1;
                continue;
            }
            ShapeKind::Picture => summary.pictures += 1,
            ShapeKind::Table => summary.tables += 1,
            ShapeKind::Chart => summary.charts += 1,
            _ => {}
        }
        summary.shapes += 1;
        if shape.placeholder.is_some() {
            summary.placeholders += 1;
        }
    }
    summary
}

/// The `inspect` result: structure and counts, no slide text.
pub fn inspect(file: &str, deck: &Presentation) -> Inspection {
    // The first section to list a slide owns it.
    let mut section_of: HashMap<u32, &str> = HashMap::new();
    for section in &deck.sections {
        for id in &section.slide_ids {
            section_of.entry(*id).or_insert(section.name.as_str());
        }
    }
    Inspection {
        file: file.to_owned(),
        format: deck.format,
        slide_size: deck
            .slide_size
            .map(|s| SlideSize { width_pt: s.cx as f64 / EMU_PER_POINT, height_pt: s.cy as f64 / EMU_PER_POINT }),
        slides: deck
            .slides
            .iter()
            .enumerate()
            .map(|(i, s)| summarize(i + 1, s, section_of.get(&s.id).copied()))
            .collect(),
        sections: deck
            .sections
            .iter()
            .map(|s| SectionSummary { name: s.name.clone(), slides: s.slide_ids.len() })
            .collect(),
        masters: deck.masters.clone(),
    }
}

#[derive(Debug, Serialize)]
pub struct ParagraphView {
    pub level: u8,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeText {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub kind: crate::model::ShapeKind,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    pub paragraphs: Vec<ParagraphView>,
    /// A table's cells, which `paragraphs` flattens into one line per row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<TableView>,
    /// A chart's data, which `paragraphs` flattens into one line per series.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart: Option<ChartView>,
}

#[derive(Debug, Serialize)]
pub struct TableView {
    /// One cell per grid column, cells covered by a merge included.
    pub rows: Vec<Vec<CellView>>,
}

#[derive(Debug, Serialize)]
pub struct CellView {
    /// The paragraphs joined by a space.
    pub text: String,
    pub paragraphs: Vec<String>,
    /// Columns, then rows, that the cell spans.
    pub span: (usize, usize),
    /// Covered by a neighbour that spans it.
    pub merged: bool,
}

#[derive(Debug, Serialize)]
pub struct ChartView {
    pub title: Option<String>,
    pub series: Vec<SeriesView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesView {
    pub name: Option<String>,
    /// Filtered out, so not drawn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    pub format_code: Option<String>,
    pub points: Vec<PointView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PointView {
    /// `None` when the point has no label or a blank one.
    pub category: Option<String>,
    pub value: Option<f64>,
    /// Only on a point saved with a number format of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SlideText {
    pub index: usize,
    pub id: u32,
    pub shapes: Vec<ShapeText>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<ParagraphView>>,
}

#[derive(Debug, Serialize)]
pub struct TextListing {
    pub file: String,
    pub slides: Vec<SlideText>,
}

fn paragraphs(ps: &[crate::model::Paragraph]) -> Vec<ParagraphView> {
    ps.iter().map(|p| ParagraphView { level: p.level, text: p.text() }).collect()
}

fn cell_view(cell: &Cell) -> CellView {
    let paragraphs: Vec<String> = cell.text.iter().map(crate::model::Paragraph::text).collect();
    CellView { text: paragraphs.join(" "), paragraphs, span: cell.span, merged: cell.merged }
}

fn table_view(table: &Table) -> TableView {
    TableView { rows: table.rows.iter().map(|row| row.iter().map(cell_view).collect()).collect() }
}

fn chart_view(chart: &Chart) -> ChartView {
    let series = chart.series.iter().map(|s| SeriesView {
        name: s.name.clone(),
        hidden: s.hidden,
        format_code: s.format_code.clone(),
        points: (0..s.values.len().max(s.categories.len()))
            .map(|i| PointView {
                category: s.categories.get(i).filter(|c| !c.is_empty()).cloned(),
                value: s.values.get(i).copied().flatten(),
                format_code: s.point_formats.get(&i).cloned(),
            })
            .collect(),
    });
    ChartView { title: chart.title.clone(), series: series.collect() }
}

/// A shape's text as lines: its paragraphs; a table's rows as `cell | cell`;
/// a chart's title and each series as `name: category value, ...` (as the
/// chart last drew them).
fn shape_lines(shape: &crate::model::Shape) -> Vec<ParagraphView> {
    let line = |text: String| ParagraphView { level: 0, text };
    if let Some(table) = &shape.table {
        return table
            .rows
            .iter()
            .map(|row| {
                let cells: Vec<String> = row
                    .iter()
                    .map(|c| c.text.iter().map(crate::model::Paragraph::text).collect::<Vec<_>>().join(" "))
                    .collect();
                line(cells.join(" | "))
            })
            .collect();
    }
    if let Some(chart) = &shape.chart {
        let mut out: Vec<ParagraphView> = chart.title.iter().map(|t| line(t.clone())).collect();
        for s in &chart.series {
            let points: Vec<String> = s
                .values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let category = s.categories.get(i).map_or_else(|| (i + 1).to_string(), Clone::clone);
                    format!("{category} {}", v.map_or_else(|| "-".to_owned(), |v| v.to_string()))
                })
                .collect();
            let hidden = if s.hidden { " (hidden)" } else { "" };
            out.push(line(format!("{}{hidden}: {}", s.name.as_deref().unwrap_or("series"), points.join(", "))));
        }
        return out;
    }
    shape.text.as_deref().map(paragraphs).unwrap_or_default()
}

/// The `text` result: every shape with text, slide by slide, and the notes.
/// `slide` keeps only that 1-based slide.
pub fn text(file: &str, deck: &Presentation, slide: Option<usize>) -> TextListing {
    let slides = deck
        .slides
        .iter()
        .enumerate()
        .filter(|(i, _)| slide.is_none_or(|n| n == i + 1))
        .map(|(i, s)| SlideText {
            index: i + 1,
            id: s.id,
            shapes: s
                .all_shapes()
                .filter_map(|shape| {
                    let lines = shape_lines(shape);
                    if lines.iter().all(|l| l.text.is_empty()) {
                        return None;
                    }
                    Some(ShapeText {
                        id: shape.id,
                        kind: shape.kind,
                        name: shape.name.clone(),
                        placeholder: shape
                            .placeholder
                            .as_ref()
                            .map(|p| if p.index == 0 { p.kind.clone() } else { format!("{}:{}", p.kind, p.index) }),
                        paragraphs: lines,
                        table: shape.table.as_ref().map(table_view),
                        chart: shape.chart.as_deref().map(chart_view),
                    })
                })
                .collect(),
            notes: s.notes.as_deref().map(paragraphs),
        })
        .collect();
    TextListing { file: file.to_owned(), slides }
}
