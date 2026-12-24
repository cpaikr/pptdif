//! The immutable presentation model: slides in show order, each with its
//! shape tree, and the masters and layouts they use.
//!
//! What a comparison or a drawing works with has a field of its own.
//! Everything else in the file that counts is in a [`Format`] beside those
//! fields, by its path in the file (`about`, `look`, `Page::properties`).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

/// Which kind of package the presentation part declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeckFormat {
    Pptx,
    /// Macro-enabled; the macros compare as one file.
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

/// The name of a property: a word for what readers meet often (`bold`,
/// `altText`), else the path in the file (`scene3d.camera.prst`).
pub type Key = Cow<'static, str>;

/// Properties by name, values as text. Only what the file states is here:
/// in formatting an absent property is inherited from the shape, layout,
/// or master. An element that says something only by being there is `1`.
pub type Format = BTreeMap<Key, String>;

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
    /// `a:rPr` as written. Runs that say the same share it: a deck has many
    /// runs and few ways to format them.
    pub format: Arc<Format>,
    /// The formatting in effect: `format`, then what the shape, its layout
    /// and master placeholders, the master's text styles, and the
    /// presentation's default style give, with theme fonts named.
    pub effective: Arc<Format>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paragraph {
    /// Outline level, 0 for the top (`a:pPr` `lvl`).
    pub level: u8,
    /// `a:pPr` as written (alignment, bullet), apart from the level.
    pub format: Arc<Format>,
    /// The paragraph formatting in effect, inherited as for runs.
    pub effective: Arc<Format>,
    pub runs: Vec<Run>,
    /// In a `SmartArt`, the box it is in, shared by all that are in it.
    pub within: Option<Arc<DiagramBox>>,
}

/// A box of a `SmartArt`, or a connector with a text of its own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagramBox {
    /// Which one it is: no two in a shape have the same.
    pub number: usize,
    /// Without a text. A paragraph stands for it all the same.
    pub empty: bool,
    /// What it is besides its text, and what somebody did to it by hand.
    pub says: Format,
}

impl DiagramBox {
    /// A connector, which PowerPoint draws by itself between two boxes.
    pub(crate) fn is_connector(&self) -> bool {
        self.says.contains_key("connector")
    }
}

/// What shows on blank text: a line drawn through or under it, or behind.
pub(crate) const ON_BLANKS: [&str; 3] = ["underline", "strike", "highlight"];

impl Paragraph {
    /// It says nothing. A field does, whatever it shows.
    pub(crate) fn is_blank(&self) -> bool {
        self.runs.iter().all(|run| match run.kind {
            RunKind::Text => run.text.trim().is_empty(),
            RunKind::Field(_) => false,
            RunKind::Break => true,
        })
    }

    /// Something shows on its blanks, by what `format` gives of a run.
    pub(crate) fn marks_blanks(&self, format: fn(&Run) -> &Format) -> bool {
        let shows = |run: &Run| {
            let on = |name: &&str| format(run).get(*name).is_some_and(|v| v != "none" && v != "noStrike");
            run.kind != RunKind::Break && !run.text.is_empty() && ON_BLANKS.iter().any(on)
        };
        self.runs.iter().any(shows)
    }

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

/// How a fill that isn't there is described.
pub(crate) const NO_FILL: &str = "noFill{}";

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
        // Whatever else a line holds (a sketched outline's style).
        &[],
    ];

    /// Written as no line, whatever its width.
    pub(crate) fn is_none(&self) -> bool {
        self.parts.get(&0).is_some_and(|fill| fill == NO_FILL)
    }

    pub(crate) fn has_fill(&self) -> bool {
        self.parts.contains_key(&0)
    }

    /// Takes out what a line is without being told so: solid, single, flat at
    /// its ends and round at its corners, centred on the outline, without
    /// arrowheads, and not drawn at all. Only for a line that has taken what
    /// it leaves out from wherever it does.
    pub(crate) fn leave_out_defaults(&mut self) {
        self.attributes.retain(|name, value| !Self::DEFAULTS.contains(&(name, value)));
        self.parts.retain(|&part, value| match part {
            0 => value != NO_FILL,
            1 => value != "prstDash(val=solid){}",
            2 => value != "round{}",
            // The length and width of no arrowhead.
            3 | 4 => value.contains("type="),
            _ => true,
        });
    }

    const DEFAULTS: [(&str, &str); 3] = [("algn", "ctr"), ("cap", "flat"), ("cmpd", "sng")];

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
    /// Which of the theme's lines `line` is, from 1.
    pub line_index: Option<usize>,
    pub fill: Option<String>,
    pub effect: Option<String>,
    pub font: Option<String>,
}

/// A picture's image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// The image part, and whether the deck lacks it; the address of a linked
    /// picture; the relationship id where the slide has no such relationship.
    pub part: String,
    /// The size and a content hash of the image part's bytes, when the deck
    /// holds it: the same picture under another part name compares equal.
    pub content: Option<(u64, u64)>,
    /// `a:srcRect` as written, when the picture is cropped.
    pub crop: Option<String>,
    /// What else is done to the picture: recolouring, transparency.
    pub look: Arc<Format>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub text: Vec<Paragraph>,
    /// Covered by a merged neighbour (`hMerge` or `vMerge`).
    pub merged: bool,
    /// Columns and rows the cell spans (`gridSpan`, `rowSpan`), at least 1.
    pub span: (usize, usize),
    /// The cell's own list style (`a:lstStyle`), by level, when it says
    /// anything.
    pub list_style: Option<Levels>,
    /// The cell's own fill (`a:tcPr`), described canonically; without one
    /// the table style decides.
    pub fill: Option<String>,
    /// The cell's borders, margins, anchoring, and the like (`a:tcPr`).
    pub look: Arc<Format>,
}

/// The parts of its style a table turns on (`a:tblPr`), by attribute.
pub const TABLE_OPTIONS: [&str; 6] = ["firstRow", "lastRow", "firstCol", "lastCol", "bandRow", "bandCol"];

/// `Debug` leaves out `style_name`, which depends on the language that saved
/// the deck.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Table {
    /// Rows of cells, one cell per grid column.
    pub rows: Vec<Vec<Cell>>,
    /// Grid column widths (`a:gridCol` `w`, EMU).
    pub widths: Vec<i64>,
    /// Row heights (`a:tr` `h`, EMU) as saved. PowerPoint grows a row to fit
    /// its text, so for drawing these are minimums.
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
    /// What else is set for the whole table.
    pub look: Arc<Format>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows)
            .field("widths", &self.widths)
            .field("heights", &self.heights)
            .field("style", &self.style)
            .field("options", &self.options)
            .field("fill", &self.fill)
            .field("look", &self.look)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Series {
    pub name: Option<String>,
    /// The kind of plot it is in, or its own in the newer charts.
    pub kind: String,
    /// It goes by the secondary value axis.
    pub secondary: bool,
    /// Filtered out: PowerPoint keeps it and doesn't draw it.
    pub hidden: bool,
    /// Category labels (or x values) as cached in the chart part, a date as
    /// `2023-12-31`. Series that have the same ones share them.
    pub categories: Arc<Vec<String>>,
    /// The number format of the categories, and what else there is to them.
    pub category_format: Arc<Format>,
    /// Values as cached; `None` for a point with no value.
    pub values: Vec<Option<f64>>,
    /// The number format cached with the values (`c:formatCode`): the source
    /// cells', which an axis or data label may override when drawing.
    pub format_code: Option<String>,
    /// Points with a number format of their own (`c:pt` `formatCode`), by
    /// index.
    pub point_formats: BTreeMap<usize, String>,
    /// Values that are no numbers (`#N/A`), by point.
    pub no_numbers: BTreeMap<usize, String>,
    /// What else it says: its number formats, labels, trendlines, error bars.
    pub about: Arc<Format>,
    /// What it looks like: its fill, line, markers, and those of its points.
    pub look: Arc<Format>,
}

/// What one plot of a chart says besides its series: whether they are
/// stacked, how wide the gaps between bars are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plot {
    pub about: Arc<Format>,
    pub look: Arc<Format>,
}

/// A chart as PowerPoint last drew it, not its workbook.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    /// The kinds of its plots, such as `barChart` or `lineChart`, or of the
    /// series of a newer chart, such as `waterfall`.
    pub kinds: Vec<String>,
    /// Its plots, by the position of their kind. The newer charts have none.
    pub plots: Vec<Plot>,
    /// Its paragraphs joined by a line break.
    pub title: Option<String>,
    /// In the order PowerPoint draws and lists them.
    pub series: Vec<Series>,
    /// What else changes what one reads off it: its axes and legend, the
    /// workbook behind it, and shapes drawn on it.
    pub about: Arc<Format>,
    /// What only changes how it looks.
    pub look: Arc<Format>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    /// `cNvPr` `id`, unique within one slide as written.
    pub id: Option<u32>,
    pub name: String,
    pub hidden: bool,
    /// What else the shape is, by name: its alternative text, its links,
    /// what it embeds (`object`, `media`, `ink`, `diagram`).
    pub about: Arc<Format>,
    pub placeholder: Option<Placeholder>,
    /// A shape that plays video or audio.
    pub media: bool,
    /// The `xfrm` as written; `None` for a placeholder that takes its
    /// geometry from the layout.
    pub geometry: Option<Geometry>,
    /// The geometry in effect: `geometry`, else the layout placeholder's,
    /// else the master placeholder's.
    pub effective_geometry: Option<Geometry>,
    /// The text body's own list styles (`a:lstStyle`), by level, when they
    /// say anything.
    pub list_style: Option<Levels>,
    /// The preset outline (`prstGeom` `prst`), or `custom` and a hash.
    pub outline: Option<String>,
    /// What else the shape looks like, by name: how its outline is adjusted,
    /// its effects, its 3-D settings.
    pub look: Arc<Format>,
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
    /// The fill and the line in effect without what says nothing: two shapes
    /// that have the same here look the same, however they write it.
    pub(crate) painted: (Option<String>, Line),
    /// The text body of an autoshape or text box, when it has one.
    pub text: Option<Vec<Paragraph>>,
    /// The box around that text (`a:bodyPr`) as written: anchoring, insets,
    /// columns, wrapping.
    pub text_box: Arc<Format>,
    /// The text box in effect: `text_box`, then the layout's and the
    /// master's placeholder, then the schema's defaults.
    pub effective_text_box: Arc<Format>,
    pub image: Option<Image>,
    pub table: Option<Table>,
    /// Frames that show one part share it. A frame that names none has none.
    pub chart: Option<Arc<Chart>>,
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
            about: Arc::default(),
            placeholder: None,
            media: false,
            geometry: None,
            effective_geometry: None,
            list_style: None,
            outline: None,
            look: Arc::default(),
            fill: None,
            line: None,
            style: None,
            effective_fill: None,
            effective_line: None,
            painted: (None, Line::default()),
            text: None,
            text_box: Arc::default(),
            effective_text_box: Arc::default(),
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
    /// Marked as resolved.
    pub resolved: bool,
    /// What else it says (a task's due date).
    pub about: Format,
}

/// One effect of a slide's animations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animation {
    /// What it does: `entrance: fade`.
    pub effect: String,
    /// The `cNvPr` id of the shape it is on.
    pub shape: Option<u32>,
    /// What starts it: `on click`.
    pub start: String,
}

/// What a slide, a layout, and a master each say besides their shapes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// The background, transition, colour map, and whatever else there is.
    pub properties: Format,
    /// The animations in order.
    pub animations: Vec<Animation>,
    /// Everything the timeline holds, each effect under
    /// `animations[n]`; empty when nothing on the page is animated.
    pub timeline: Format,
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
    pub page: Page,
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
    /// Fonts by script (`majorFont.Hang`), and the line, fill, and effect
    /// styles.
    pub styles: Format,
    /// The line styles by part, for the shapes whose style names one.
    pub(crate) lines: Vec<Line>,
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
    pub page: Page,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDef {
    pub part: String,
    pub name: Option<Arc<str>>,
    /// Index into [`Template::masters`].
    pub master: Option<usize>,
    pub shapes: Vec<Shape>,
    pub page: Page,
}

/// What slides inherit from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Template {
    pub masters: Vec<MasterDef>,
    pub layouts: Vec<LayoutDef>,
    /// `p:defaultTextStyle` in `presentation.xml`.
    pub default_style: Levels,
}

/// Where [`Presentation::properties`] has the deck's custom shows, by name.
pub const CUSTOM_SHOWS: &str = "customShows";

/// A table style the deck defines (`ppt/tableStyles.xml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableStyle {
    pub name: String,
    pub look: Format,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Presentation {
    pub format: DeckFormat,
    pub slide_size: Option<Size>,
    /// In show order (`sldIdLst`).
    pub slides: Vec<Slide>,
    pub sections: Vec<Section>,
    /// What else the deck itself says, by name: the first slide's number,
    /// custom shows, embedded fonts, its macros.
    pub properties: Format,
    /// By GUID in upper case.
    pub table_styles: BTreeMap<String, TableStyle>,
    pub masters: Vec<Master>,
    pub template: Template,
    /// Files inside the deck that could not be read, by the names of their
    /// parts. The reader went on without them.
    pub unread: Vec<String>,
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

impl Page {
    /// Something on the page moves, appears, or plays.
    pub fn is_animated(&self) -> bool {
        !self.timeline.is_empty()
    }
}
