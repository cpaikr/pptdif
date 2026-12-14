//! The immutable presentation model: slides in show order, each with its
//! shape tree, and the masters and layouts they use.
//!
//! As built so far, the model holds structure only (shape kinds, names,
//! placeholders, notes and comment presence). Text, geometry, and
//! formatting arrive with M1 and M2 (PLAN.md, "Model").

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

/// Which kind of package the presentation part declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeckFormat {
    Pptx,
    /// Macro-enabled; the macros are not compared.
    Pptm,
    Potx,
    Potm,
    Ppsx,
    Ppsm,
}

/// A size in EMU (914,400 per inch, 12,700 per point).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    pub cx: i64,
    pub cy: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeKind {
    /// `p:sp`: an autoshape or text box, placeholders included.
    Shape,
    /// `p:grpSp`, whose members are its children.
    Group,
    /// `p:pic`, including video and audio, which also count as media.
    Picture,
    /// `p:cxnSp`.
    Connector,
    /// A graphic frame holding a table.
    Table,
    /// A graphic frame holding a chart (classic or `chartex`).
    Chart,
    /// A graphic frame holding SmartArt.
    Diagram,
    /// A graphic frame holding an embedded or linked OLE object.
    OleObject,
    /// A graphic frame holding anything else.
    OtherFrame,
    /// `p:contentPart`: ink.
    Ink,
}

/// A placeholder's identity on its layout (`<p:ph>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placeholder {
    /// `type`, defaulting to `obj` as the schema does.
    #[serde(rename = "type")]
    pub kind: String,
    /// `idx`, defaulting to 0.
    pub index: u32,
    /// `idx` was written (an explicit 0 matches the layout's index 0).
    #[serde(skip)]
    pub explicit_index: bool,
}

/// Formatting as written, by property name (`bold`, `size`, `color`, ...),
/// values as text. Only what the file states is here: an absent property
/// is inherited from the shape, layout, or master (resolved in M3).
pub type Format = BTreeMap<&'static str, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunKind {
    Text,
    /// `a:br`: a line break inside the paragraph.
    Break,
    /// `a:fld`: text PowerPoint fills in (slide number, date), by its
    /// `type`; the run's text is what it showed when saved.
    Field(String),
}

/// One piece of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub kind: RunKind,
    /// Empty for a break.
    pub text: String,
    /// `a:rPr` as written.
    pub format: Format,
    /// The formatting in effect: `format`, then what the shape, its layout
    /// and master placeholders, the master's text styles, and the
    /// presentation's default style give, with theme fonts named.
    pub effective: Format,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    /// Outline level, 0 for the top (`a:pPr` `lvl`).
    pub level: u8,
    /// `a:pPr` as written (alignment, bullet), apart from the level.
    pub format: Format,
    /// The paragraph formatting in effect, inherited as for runs.
    pub effective: Format,
    pub runs: Vec<Run>,
}

impl Paragraph {
    /// The text as shown: field text as saved, line breaks as `\n`.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for run in &self.runs {
            match run.kind {
                RunKind::Break => out.push('\n'),
                _ => out.push_str(&run.text),
            }
        }
        out
    }

    /// The text as compared: a field by its kind, since PowerPoint rewrites
    /// its text (renumbering every footer after an inserted slide). The
    /// kind sits between NUL characters, which XML text cannot hold, so no
    /// typed text compares equal to a field.
    pub fn compared(&self) -> String {
        let mut out = String::new();
        for run in &self.runs {
            match &run.kind {
                RunKind::Text => out.push_str(&run.text),
                RunKind::Field(kind) => {
                    out.push('\0');
                    out.push_str(kind);
                    out.push('\0');
                }
                RunKind::Break => out.push('\n'),
            }
        }
        out
    }
}

/// A shape's position and size in EMU, as written in its `xfrm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Geometry {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
    /// Clockwise, in 60,000ths of a degree.
    pub rotation: i64,
    pub flip_h: bool,
    pub flip_v: bool,
    /// A group's child frame (`chOff`, `chExt`): the coordinates its
    /// members' geometry is written in, mapped onto `x, y, cx, cy`.
    pub child: Option<(i64, i64, i64, i64)>,
}

/// A shape's line (`a:ln`), by part: a placeholder that writes only the
/// colour keeps the width its layout gives it. `Display` is the canonical
/// description.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    /// Width, cap, compound type, and alignment, as attributes.
    pub attributes: BTreeMap<String, String>,
    /// Its child elements, described, by [`Line::PARTS`] position.
    pub parts: BTreeMap<usize, String>,
}

impl Line {
    /// A line's children in schema order: names that replace one another
    /// share a position.
    pub const PARTS: [&[&str]; 6] = [
        &["noFill", "solidFill", "gradFill", "pattFill"],
        &["prstDash", "custDash"],
        &["round", "bevel", "miter"],
        &["headEnd"],
        &["tailEnd"],
        // Holds the sketched outline styles.
        &["extLst"],
    ];

    /// Written as no line, whatever its width.
    pub(crate) fn is_none(&self) -> bool {
        self.parts.get(&0).is_some_and(|fill| fill.starts_with("noFill"))
    }

    /// Fills in what `from` has that this line lacks.
    pub(crate) fn inherit(&mut self, from: &Self) {
        for (k, v) in &from.attributes {
            self.attributes.entry(k.clone()).or_insert_with(|| v.clone());
        }
        for (k, v) in &from.parts {
            self.parts.entry(*k).or_insert_with(|| v.clone());
        }
    }
}

impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ln")?;
        if !self.attributes.is_empty() {
            let attributes: Vec<String> = self.attributes.iter().map(|(k, v)| format!("{k}={v}")).collect();
            write!(f, "({})", attributes.join(","))?;
        }
        write!(f, "{{{}}}", self.parts.values().map(String::as_str).collect::<String>())
    }
}

/// A shape style (`p:style`), which the shape style gallery writes: the
/// theme line, fill, effect, and font the shape uses, and their colours,
/// each described canonically. A theme index of 0 gives nothing, so it is
/// `None`, whatever its colour.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapeStyle {
    pub line: Option<String>,
    pub fill: Option<String>,
    pub effect: Option<String>,
    pub font: Option<String>,
}

/// A picture's image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// The `blip`'s relationship id.
    pub rid: String,
    /// The image part, when the picture embeds one (a linked picture has
    /// none).
    pub part: Option<String>,
    /// A content hash of the image part's bytes: the same picture under
    /// another part name compares equal.
    pub hash: Option<u64>,
    /// `a:srcRect` as written, when the picture is cropped.
    pub crop: Option<String>,
}

/// `Debug` leaves out `span`: comparison fingerprints hash a shape's
/// `Debug` text, and drawing fields must not count as content.
#[derive(Clone, PartialEq, Eq)]
pub struct Cell {
    pub text: Vec<Paragraph>,
    /// Covered by a merged neighbour (`hMerge` or `vMerge`).
    pub merged: bool,
    /// Columns and rows a merged cell spans (`gridSpan`, `rowSpan`), at
    /// least 1, for drawing; `merged` is what compares.
    pub span: (usize, usize),
    /// The cell's own fill (`a:tcPr`), described canonically; without one
    /// the table style decides.
    pub fill: Option<String>,
}

/// The parts of its style a table turns on (`a:tblPr`), by attribute.
pub const TABLE_OPTIONS: [&str; 6] = ["firstRow", "lastRow", "firstCol", "lastCol", "bandRow", "bandCol"];

/// `Debug` leaves out `widths` and `heights`, as `Cell` leaves out `span`,
/// and `style_name`, which depends on the language that saved the deck.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Table {
    /// Rows of cells, one cell per grid column.
    pub rows: Vec<Vec<Cell>>,
    /// Grid column widths (`a:gridCol` `w`, EMU), for drawing; not compared.
    pub widths: Vec<i64>,
    /// Row heights (`a:tr` `h`, EMU) as saved, for drawing; not compared.
    /// PowerPoint grows a row to fit its text, so these are minimums.
    pub heights: Vec<i64>,
    /// The table style's GUID (`a:tableStyleId`), in upper case. What the
    /// style gives each cell is not resolved.
    pub style: Option<String>,
    /// The style's name, when the deck defines the style.
    pub style_name: Option<String>,
    /// Which of [`TABLE_OPTIONS`] are on, in that order.
    pub options: [bool; 6],
    /// The table's background (a fill in `a:tblPr`), described canonically.
    pub fill: Option<String>,
}

impl std::fmt::Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cell")
            .field("text", &self.text)
            .field("merged", &self.merged)
            .field("fill", &self.fill)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows)
            .field("style", &self.style)
            .field("options", &self.options)
            .field("fill", &self.fill)
            .finish_non_exhaustive()
    }
}

/// `Debug` leaves out the number formats: comparison fingerprints hash it,
/// and they are for reading, not compared.
#[derive(Clone, PartialEq, Default)]
pub struct Series {
    pub name: Option<String>,
    /// Category labels (or x values) as cached in the chart part.
    pub categories: Vec<String>,
    /// Values as cached; `None` for a point with no value.
    pub values: Vec<Option<f64>>,
    /// The number format cached with the values (`c:formatCode`): the source
    /// cells', which an axis or data label may override when drawing.
    pub format_code: Option<String>,
    /// Points with a number format of their own (`c:pt` `formatCode`), by
    /// index.
    pub point_formats: BTreeMap<usize, String>,
}

impl std::fmt::Debug for Series {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Series")
            .field("name", &self.name)
            .field("categories", &self.categories)
            .field("values", &self.values)
            .finish_non_exhaustive()
    }
}

/// A chart's cached data: what PowerPoint last drew, not its workbook.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    /// The plot kinds, such as `barChart` or `lineChart`.
    pub kinds: Vec<String>,
    pub title: Option<String>,
    pub series: Vec<Series>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartRef {
    /// The `c:chart` relationship id.
    pub rid: String,
    /// The chart part's data, when it could be read (`chartex` charts are
    /// not).
    pub data: Option<Chart>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    /// `cNvPr` `id`, unique within one slide as written.
    pub id: Option<u32>,
    pub name: String,
    pub hidden: bool,
    pub placeholder: Option<Placeholder>,
    /// A shape that plays video or audio.
    pub media: bool,
    /// The `xfrm` as written; `None` for a placeholder that takes its
    /// geometry from the layout.
    pub geometry: Option<Geometry>,
    /// The geometry in effect: `geometry`, else the layout placeholder's,
    /// else the master placeholder's.
    pub effective_geometry: Option<Geometry>,
    /// The text body's own list styles (`a:lstStyle`), by level.
    pub list_style: Option<Levels>,
    /// The preset outline (`prstGeom` `prst`), or `custom`.
    pub outline: Option<String>,
    /// The shape's own fill, described canonically, and line.
    pub fill: Option<String>,
    pub line: Option<Line>,
    /// What the shape takes from the theme where it writes nothing itself.
    pub style: Option<ShapeStyle>,
    /// The fill and line in effect: a placeholder takes what it does not
    /// write from its layout placeholder, then the master's, unless it has
    /// a `style`, which comes first. What a style gives is in `style`.
    pub effective_fill: Option<String>,
    pub effective_line: Option<Line>,
    /// The text body of an autoshape or text box, when it has one.
    pub text: Option<Vec<Paragraph>>,
    pub image: Option<Image>,
    pub table: Option<Table>,
    pub chart: Option<ChartRef>,
    /// A group's members, in z-order.
    pub children: Vec<Shape>,
}

impl Shape {
    pub(crate) fn new(kind: ShapeKind) -> Self {
        Self {
            kind,
            id: None,
            name: String::new(),
            hidden: false,
            placeholder: None,
            media: false,
            geometry: None,
            effective_geometry: None,
            list_style: None,
            outline: None,
            fill: None,
            line: None,
            style: None,
            effective_fill: None,
            effective_line: None,
            text: None,
            image: None,
            table: None,
            chart: None,
            children: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub author: Option<String>,
    pub text: String,
    /// Replies in order, as `author: text` when the author is known.
    pub replies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slide {
    /// The slide part's member name.
    pub part: String,
    /// The layout part's member name.
    pub layout_part: Option<String>,
    /// `sldId` `id`: stable while the slide stays in this file.
    pub id: u32,
    pub hidden: bool,
    /// The layout's name (`cSld` `name`), when it has one; shared with the
    /// master's list.
    pub layout: Option<Arc<str>>,
    /// Shapes in z-order (back to front).
    pub shapes: Vec<Shape>,
    /// The speaker notes' text (the notes page's body placeholder), when the
    /// slide has a notes page.
    pub notes: Option<Vec<Paragraph>>,
    /// Comments in file order, without their replies.
    pub comments: Vec<Comment>,
    /// The slide carries a `<p:timing>` tree (animations).
    pub animated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub name: String,
    /// The `sldId` ids of its slides, in order.
    pub slide_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Master {
    pub name: Option<Arc<str>>,
    /// Its layouts' names in the master's order (`None` for a nameless one).
    pub layouts: Vec<Option<Arc<str>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub code: &'static str,
    pub message: String,
}

/// One outline level's defaults in a list style (`a:lvlNpPr`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LevelStyle {
    /// The level's paragraph properties (alignment, bullet).
    pub paragraph: Format,
    /// Its default run properties (`a:defRPr`).
    pub run: Format,
}

/// A list style: levels 1 to 9 at indices 0 to 8.
pub type Levels = Vec<LevelStyle>;

/// The colour slots of a theme's colour scheme.
pub const THEME_COLORS: [&str; 12] =
    ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Theme {
    pub name: Option<String>,
    /// Latin and East Asian typefaces of the major (headings) and minor
    /// (body) fonts.
    pub major: Option<String>,
    pub minor: Option<String>,
    pub major_east_asian: Option<String>,
    pub minor_east_asian: Option<String>,
    pub major_complex: Option<String>,
    pub minor_complex: Option<String>,
    /// Colours by slot, described canonically.
    pub colors: BTreeMap<&'static str, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterDef {
    pub part: String,
    pub name: Option<Arc<str>>,
    /// The master's shapes, placeholders among them.
    pub shapes: Vec<Shape>,
    /// `p:txStyles`: for titles, for bodies, and for everything else.
    pub title_style: Levels,
    pub body_style: Levels,
    pub other_style: Levels,
    pub theme: Option<Theme>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDef {
    pub part: String,
    pub name: Option<Arc<str>>,
    /// Index into [`Template::masters`].
    pub master: Option<usize>,
    pub shapes: Vec<Shape>,
}

/// What slides inherit from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Template {
    pub masters: Vec<MasterDef>,
    pub layouts: Vec<LayoutDef>,
    /// `p:defaultTextStyle` in `presentation.xml`.
    pub default_style: Levels,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Presentation {
    pub format: DeckFormat,
    pub slide_size: Option<Size>,
    /// In show order (`sldIdLst`).
    pub slides: Vec<Slide>,
    pub sections: Vec<Section>,
    pub masters: Vec<Master>,
    pub template: Template,
    pub warnings: Vec<Warning>,
}

impl Shape {
    /// This shape and every shape inside it, depth first.
    pub fn walk(&self) -> impl Iterator<Item = &Shape> {
        let mut stack = vec![self];
        std::iter::from_fn(move || {
            let shape = stack.pop()?;
            stack.extend(shape.children.iter().rev());
            Some(shape)
        })
    }
}

impl Slide {
    /// Every shape on the slide, group members included, depth first.
    pub fn all_shapes(&self) -> impl Iterator<Item = &Shape> {
        self.shapes.iter().flat_map(Shape::walk)
    }
}
