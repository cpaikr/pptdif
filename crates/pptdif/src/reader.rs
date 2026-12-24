//! Reads a presentation package into the [`Presentation`] model: slide
//! order, sections, masters and layouts, and each slide's shape tree,
//! notes, and comments.
//!
//! Every function here takes from an element what the model has a field
//! for and files the rest by its path ([`node::rest`]), so no difference is
//! lost on the way in. What doesn't count is on two lists:
//! [`node::UNCOUNTED`] for what is in the parts read here, and [`UNREAD`] for
//! the parts that aren't.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::Arc;

use dif_core::align::fnv;
use dif_core::package::{self, Package, Relationship, Relationships};
use dif_core::xml::{Element, Event, Parser};

use crate::inherit::{NO_SPACE, TEXT_BOX_DEFAULTS};
use crate::model::{
    CUSTOM_SHOWS, Cell, ChartRef, Comment, DeckFormat, Format, Geometry, Image, LayoutDef, LevelStyle, Levels, Line,
    Master, MasterDef, NO_FILL, Page, Paragraph, Placeholder, Presentation, Run, RunKind, Section, Shape, ShapeKind,
    ShapeStyle, Size, Slide, TABLE_OPTIONS, THEME_COLORS, Table, TableStyle, Template, Theme, Warning,
};
use crate::node::{self, Attribute, File, FileContent, Hash, Node, Reference, Source, Target, settled};
use crate::{Error, ErrorCode, animation};

/// The files pptdif reads, as its messages name them.
const PRESENTATION: package::Format =
    package::Format { tool: "pptdif", app: "PowerPoint", noun: "presentation", legacy: ".ppt", extension: ".pptx" };

/// Bounds on what one presentation may make the reader do. The defaults sit
/// far above real decks; tests lower them to exercise each bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// What the container may hold.
    pub package: package::Limits,
    /// Slides, shapes, comments, paragraphs, and runs together, and the
    /// properties of each distinct set of them. A run costs about 200 bytes
    /// besides its text, a property 100, and a shape 1.5 KB, so a deck of
    /// runs at the default takes 4 GB.
    pub max_records: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { package: package::Limits::default(), max_records: 20_000_000 }
    }
}

pub fn read_path(path: &Path) -> Result<Presentation, Error> {
    read_path_with(path, &Limits::default())
}

pub fn read_path_with(path: &Path, limits: &Limits) -> Result<Presentation, Error> {
    read_package(&mut Package::open(path, &PRESENTATION, &limits.package)?, limits)
}

pub fn read_bytes(bytes: Vec<u8>) -> Result<Presentation, Error> {
    read_bytes_with(bytes, &Limits::default())
}

pub fn read_bytes_with(bytes: Vec<u8>, limits: &Limits) -> Result<Presentation, Error> {
    read_package(&mut Package::from_bytes(bytes, &PRESENTATION, &limits.package)?, limits)
}

fn missing(part: &str) -> Error {
    Error::new(ErrorCode::InvalidXml, format!("the presentation has no {part} part"))
}

/// Counts records (slides, shapes, comments) against
/// [`Limits::max_records`], so memory stays proportional to the limit
/// whatever the file's compression ratio, and holds each distinct set of
/// properties once.
pub(crate) struct Budget {
    left: usize,
    limit: usize,
    sets: HashSet<Arc<Format>>,
}

impl Budget {
    pub(crate) fn take(&mut self) -> Result<(), Error> {
        self.take_n(1)
    }

    pub(crate) fn take_n(&mut self, n: usize) -> Result<(), Error> {
        self.left = self.left.checked_sub(n).ok_or_else(|| {
            Error::new(ErrorCode::InvalidArchive, format!("the presentation holds more than {} records", self.limit))
        })?;
        Ok(())
    }

    /// The one copy of these properties, which costs a record for each the
    /// first time.
    pub(crate) fn share(&mut self, format: Format) -> Result<Arc<Format>, Error> {
        if let Some(held) = self.sets.get(&format) {
            return Ok(Arc::clone(held));
        }
        self.take_n(format.len())?;
        let held = Arc::new(format);
        self.sets.insert(Arc::clone(&held));
        Ok(held)
    }
}

/// The main part's content type. Only `.pptx` has been observed in a
/// PowerPoint-saved file; the macro-enabled, template, and show types are
/// taken from ECMA-376 and Office's registrations (unverified; TODO.md).
fn format_of(content_type: Option<&str>) -> Result<DeckFormat, Error> {
    let format = match content_type {
        Some("application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml") => DeckFormat::Pptx,
        Some("application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml") => DeckFormat::Pptm,
        Some("application/vnd.openxmlformats-officedocument.presentationml.template.main+xml") => DeckFormat::Potx,
        Some("application/vnd.ms-powerpoint.template.macroEnabled.main+xml") => DeckFormat::Potm,
        Some("application/vnd.openxmlformats-officedocument.presentationml.slideshow.main+xml") => DeckFormat::Ppsx,
        Some("application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml") => DeckFormat::Ppsm,
        Some(other) if other.contains("spreadsheetml") || other.contains("ms-excel") => {
            return Err(Error::new(ErrorCode::UnsupportedFormat, "this is an Excel workbook, not a presentation")
                .with_hint("compare workbooks with xldif"));
        }
        Some(other) => {
            return Err(Error::new(
                ErrorCode::UnsupportedFormat,
                format!("the main part is {other}, not a PowerPoint presentation"),
            ));
        }
        None => return Err(Error::new(ErrorCode::UnsupportedFormat, "the main part declares no content type")),
    };
    Ok(format)
}

fn read_package<R: Read + Seek>(pkg: &mut Package<R>, limits: &Limits) -> Result<Presentation, Error> {
    let root = pkg.relationships("")?;
    let main = root
        .part("officeDocument")
        .ok_or_else(|| Error::new(ErrorCode::InvalidArchive, "the file is not an Office Open XML package"))?
        .target
        .clone();
    let format = format_of(pkg.content_type(&main)?.as_deref())?;
    let budget = Budget { left: limits.max_records, limit: limits.max_records, sets: HashSet::new() };
    let mut reader = Reader {
        pkg,
        budget,
        template: Template::default(),
        layouts: HashMap::new(),
        masters: HashMap::new(),
        slides: HashMap::new(),
        slide_ids: HashMap::new(),
        sections: HashMap::new(),
        shows: HashMap::new(),
        files: HashMap::new(),
        drawings: HashMap::new(),
        contents: HashMap::new(),
        charts: HashMap::new(),
        diagrams: HashMap::new(),
        overrides: HashMap::new(),
        authors: HashMap::new(),
        ornate_styles: HashSet::new(),
        unread: Vec::new(),
    };
    let mut presentation = reader.presentation(&main, format)?;
    crate::inherit::resolve(&mut presentation, &mut reader.budget)?;
    Ok(presentation)
}

/// What `presentation.xml` lists.
#[derive(Default)]
struct Listing {
    slide_size: Option<Size>,
    /// `(sldId id, slide part)` in show order.
    slides: Vec<(u32, String)>,
    master_rids: Vec<String>,
    sections: Vec<Section>,
    default_style: Levels,
    properties: Format,
}

/// Relationships that say nothing by being there, since what they lead to
/// is read, or an id in the XML names it and it compares there. What a
/// relationship of any other kind leads to is compared as a file, unless it
/// is in [`UNREAD`].
const FOLLOWED: &[&str] = &[
    "activeXControlBinary",
    "audio",
    "authors",
    "chart",
    "chartEx",
    "chartUserShapes",
    "commentAuthors",
    "comments",
    "control",
    "diagramColors",
    "diagramData",
    "diagramDrawing",
    "diagramLayout",
    "diagramQuickStyle",
    "font",
    "hdphoto",
    "hyperlink",
    "image",
    "media",
    "model3d",
    "notesSlide",
    "oleObject",
    "package",
    "slide",
    "slideLayout",
    "slideMaster",
    "tableStyles",
    "theme",
    "themeOverride",
    "video",
];

/// Relationships whose parts don't count, by reason: the second of the two
/// lists of what two decks may differ in without the comparison saying so.
/// The first is [`node::UNCOUNTED`], for what is inside the parts that are
/// read. `comparing.md` tells users of these too.
const UNREAD: &[(&str, &[&str])] = &[
    ("the notes pages' and handouts' looks", &["notesMaster", "handoutMaster"]),
    ("how the show runs, view and print settings", &["presProps", "viewProps", "printerSettings"]),
    ("what add-ins and other programs stored in the file", &["tags", "customXml"]),
    ("the record of who edited what", &["changesInfo", "revisionInfo"]),
    ("where the slide library has a slide's original", &["slideUpdateInfo"]),
    // The picture of an object or a control that is there alone is read, by
    // the shape id that the object names ([`Reader::drawing`]).
    ("what PowerPoint 2007 draws in place of newer content", &["vmlDrawing"]),
];

/// The most elements and attributes one element is read whole with. A
/// freeform's path, which can be long, is not read that way.
const MAX_NODE: usize = 1_000_000;

/// A slide, layout, or master as far as the three are alike.
struct PageParts {
    name: Option<String>,
    shapes: Vec<Shape>,
    page: Page,
    /// What none of the fields took.
    left: Node,
}

/// The text body of a shape or a cell.
#[derive(Default)]
struct Body {
    paragraphs: Vec<Paragraph>,
    levels: Option<Levels>,
    text_box: Format,
    left: Node,
}

/// What the slide says a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FileKind {
    Image,
    /// XML that names the binary with the control's state.
    Control,
    Other,
}

/// Reading one package: what its parts share.
struct Reader<'p, R> {
    pkg: &'p mut Package<R>,
    budget: Budget,
    /// Masters and layouts as read so far, and their indices by part.
    template: Template,
    layouts: HashMap<String, usize>,
    masters: HashMap<String, usize>,
    /// Each slide part's place in the show, from 1, and that by its id.
    slides: HashMap<String, usize>,
    slide_ids: HashMap<String, usize>,
    /// What to call a section, by its GUID in upper case, and a custom show,
    /// by its number.
    sections: HashMap<String, String>,
    shows: HashMap<String, String>,
    /// Files by part and what they are read as, so one used on many slides
    /// is read once.
    files: HashMap<(String, FileKind), Arc<File>>,
    /// What each VML drawing has, by the number of the shape.
    drawings: HashMap<String, Arc<HashMap<String, Drawn>>>,
    /// What a part says, by its name, however many frames, relationships, and
    /// slides name it: a hash of it all, a chart with the records it costs,
    /// what a diagram's part names in turn (by the `r:` attribute that led to
    /// it), and a theme override's settings.
    contents: HashMap<String, u64>,
    charts: HashMap<String, (ChartRef, usize)>,
    diagrams: HashMap<(String, &'static str), Option<String>>,
    overrides: HashMap<String, Format>,
    /// Comment authors: `m:<guid>` for modern comments, `l:<id>` for legacy.
    authors: HashMap<String, String>,
    /// The table styles, by GUID in upper case, that dash a border, double it,
    /// or give it anything else that a cell can turn off.
    ornate_styles: HashSet<String>,
    /// Files that are there and could not be read.
    unread: Vec<String>,
}

impl<R: Read + Seek> Reader<'_, R> {
    // -----------------------------------------------------------------------
    // Parts, files, and elements read whole

    fn text(&mut self, part: &str) -> Result<String, Error> {
        self.pkg.read_text(part)?.ok_or_else(|| missing(part))
    }

    /// An element's attributes, each relationship id with what it stands
    /// for, and without a default that is written out.
    fn start(&mut self, rels: &Relationships, e: Element) -> Result<Node, Error> {
        let mut attrs = Vec::with_capacity(e.attrs.len());
        for a in e.attrs {
            let rel = if a.prefixed { rels.get(&a.value) } else { None };
            let target = match rel {
                Some(rel) => Some(self.target(rel)?),
                None => self.named(&e.name, &a.name, &a.value),
            };
            let value = if a.prefixed { Some(a.value) } else { node::settled_attribute(&e.name, &a.name, a.value) };
            attrs.extend(value.map(|value| Attribute { name: a.name, value, prefixed: a.prefixed, target }));
        }
        Ok(Node { name: e.name, attrs, ..Node::default() })
    }

    /// The element just started, through its end tag.
    fn node(&mut self, xml: &mut Source<'_>, e: Element) -> Result<Node, Error> {
        let mut left = MAX_NODE;
        let name = e.name.clone();
        let mut open = vec![self.start(xml.rels, e)?];
        loop {
            match xml.next()? {
                Event::Start(e) => {
                    left = left.checked_sub(1 + e.attrs.len()).ok_or_else(|| {
                        let detail = format!("{}: <{name}> holds more than {MAX_NODE} elements", xml.part);
                        Error::new(ErrorCode::InvalidArchive, detail)
                    })?;
                    let node = self.start(xml.rels, e)?;
                    open.push(node);
                }
                Event::End(_) | Event::Eof => {
                    let Some(done) = open.pop() else { return Ok(Node::default()) };
                    match open.last_mut() {
                        Some(parent) => parent.children.push(done),
                        None => return Ok(done),
                    }
                }
                Event::Text(text) => {
                    if let Some(node) = open.last_mut() {
                        node.text.push_str(&text);
                    }
                }
            }
        }
    }

    /// What a number that is no relationship stands for: the slide or the
    /// section that a zoom leads to, or a custom show that a link starts
    /// (all unverified; TODO.md). Saving renumbers them.
    fn named(&self, element: &str, name: &str, value: &str) -> Option<Target> {
        match (element, name) {
            ("sldZmObj", "sldId") => self.slide_ids.get(value).map(|&n| Target::Slide(n)),
            (_, "sectionId") => self.sections.get(&value.to_uppercase()).cloned().map(Target::Named),
            (_, "action") => {
                let query = value.strip_prefix("ppaction://customshow?id=")?;
                let (number, more) = query.split_once('&').unwrap_or((query, ""));
                let show = self.shows.get(number)?;
                Some(Target::Named(if more.is_empty() { show.clone() } else { format!("{show}, {more}") }))
            }
            _ => None,
        }
    }

    fn target(&mut self, rel: &Relationship) -> Result<Target, Error> {
        if rel.external {
            return Ok(Target::Address(rel.target.clone()));
        }
        Ok(match rel.kind.as_str() {
            "slide" => match self.slides.get(&rel.target) {
                Some(&n) => Target::Slide(n),
                None => Target::Part(rel.target.clone()),
            },
            "chart" | "chartEx" | "diagramData" | "diagramLayout" | "diagramQuickStyle" | "diagramColors"
            | "diagramDrawing" | "font" | "handoutMaster" | "notesMaster" | "slideLayout" | "slideMaster" | "tags"
            | "theme" => Target::Part(rel.target.clone()),
            "image" => Target::File(self.file(&rel.target, FileKind::Image)?),
            "control" => Target::File(self.file(&rel.target, FileKind::Control)?),
            _ => Target::File(self.file(&rel.target, FileKind::Other)?),
        })
    }

    /// A file by its content. One that is missing is a difference like any
    /// other: PowerPoint opens such a deck.
    fn file(&mut self, part: &str, kind: FileKind) -> Result<Arc<File>, Error> {
        let image = kind == FileKind::Image;
        let key = (part.to_owned(), kind);
        if let Some(file) = self.files.get(&key) {
            return Ok(Arc::clone(file));
        }
        let content = match self.pkg.read_bytes(part) {
            Ok(Some(bytes)) => {
                // XML (ink) by what it says, however it is written.
                let is_xml = Path::new(part).extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"));
                let text = is_xml.then(|| std::str::from_utf8(&bytes).ok()).flatten();
                // Nothing it refers to is followed: files could refer to one
                // another without end.
                let said = text.and_then(|text| self.hash_text(text, part, &Relationships::default()).ok());
                match said {
                    Some(hash) => FileContent::Xml { hash },
                    None => FileContent::Read { size: bytes.len() as u64, hash: fnv(&[&bytes]) },
                }
            }
            Ok(None) => FileContent::Missing,
            Err(e) if image => return Err(e),
            // A video past the limits doesn't keep the rest from comparing.
            Err(_) => {
                self.unread.push(part.to_owned());
                FileContent::Unread
            }
        };
        let content = match content {
            // What a control was set to is in a binary beside its XML.
            FileContent::Xml { hash } if kind == FileKind::Control => {
                let rels = self.pkg.relationships(part)?;
                let mut state = Vec::new();
                for rel in rels.iter().filter(|r| !r.external && r.kind == "activeXControlBinary") {
                    state.push(self.file(&rel.target, FileKind::Other)?.to_string());
                }
                state.sort_unstable();
                FileContent::Xml { hash: fnv(&[&hash.to_le_bytes(), state.join(", ").as_bytes()]) }
            }
            content => content,
        };
        let file = Arc::new(File { part: part.to_owned(), content, image });
        self.files.insert(key, Arc::clone(&file));
        Ok(file)
    }

    /// What the page's VML drawings have for the shape that an object or a
    /// control names by its `spid`. PowerPoint 2007 kept their pictures there.
    /// A drawing that cannot be read leaves them without, which a warning says.
    fn drawing(&mut self, rels: &Relationships, spid: &str) -> Result<Option<Drawn>, Error> {
        for rel in rels.iter().filter(|r| !r.external && r.kind == "vmlDrawing") {
            if !self.drawings.contains_key(&rel.target) {
                let shapes = match self.pkg.read_text(&rel.target) {
                    Ok(Some(text)) => {
                        let own = self.pkg.relationships(&rel.target)?;
                        vml_shapes(&without_conditions(&text), &rel.target, &own).ok()
                    }
                    _ => None,
                };
                let mut found = HashMap::new();
                match shapes {
                    Some(shapes) => {
                        for (number, mut drawn) in shapes {
                            self.budget.take()?;
                            if let Some(part) = &drawn.image {
                                drawn.image = Some(self.file(part, FileKind::Image)?.to_string());
                            }
                            found.insert(number, drawn);
                        }
                    }
                    None => self.unread.push(rel.target.clone()),
                }
                self.drawings.insert(rel.target.clone(), Arc::new(found));
            }
            if let Some(drawn) = self.drawings[&rel.target].get(vml_number(spid)) {
                return Ok(Some(drawn.clone()));
            }
        }
        Ok(None)
    }

    /// Puts what an embedded object or a control shows where [`node::rest`]
    /// files it as its `preview`: the image, and how its picture is cropped,
    /// filled, and outlined. The frame of an object says where it is and what
    /// it is called. A control has none, so that is in its picture as well.
    fn preview(&mut self, rels: &Relationships, node: &mut Node) -> Result<(), Error> {
        let mut preview = Node { name: "preview".to_owned(), ..Node::default() };
        let (mut place, mut about) = (None, None);
        if let Some(picture) = node.children.iter_mut().find(|c| c.name == "pic") {
            if let Some(mut fill) = picture.child("blipFill") {
                if let Some(mut blip) = fill.child("blip") {
                    if let Some((rid, image)) = blip.target("embed").or_else(|| blip.target("link")) {
                        preview.text = image.map_or(rid, |t| t.to_string());
                    }
                    preview.put(blip);
                }
                preview.children.append(&mut fill.children);
            }
            let mut own = picture.child("spPr").unwrap_or_default();
            place = own.child("xfrm").map(|mut at| placed(geometry(&mut at)));
            about = picture.child("nvPicPr").and_then(|mut names| names.child("cNvPr"));
            own.children.retain(|c| match c.name.as_str() {
                "ln" => !line(c).is_none() && line(c) != Line::default(),
                "noFill" => false,
                "effectLst" => !c.children.is_empty(),
                name => FILLS.contains(&name),
            });
            preview.children.append(&mut own.children);
        } else if let Some(shape) = node.attrs.iter().find(|a| a.name == "spid")
            && let Some(drawn) = self.drawing(rels, &shape.value)?
        {
            if let Some(image) = drawn.image {
                preview.text = image;
                // As a picture says it: this one fills the frame too.
                let whole = Node { name: "fillRect".to_owned(), ..Node::default() };
                preview.children.push(Node { name: "stretch".to_owned(), children: vec![whole], ..Node::default() });
            }
            place = drawn.place;
        }
        node.put(preview);
        if node.name == "control" {
            node.children.extend(place);
            if let Some(mut about) = about {
                // PowerPoint gives both the same name.
                let own = node.attrs.iter().find(|a| a.name == "name").map(|a| a.value.clone());
                about.attrs.retain(|a| a.name != "id" && (a.name != "name" || Some(&a.value) != own.as_ref()));
                node.attrs.append(&mut about.attrs);
                node.put(about);
            }
        }
        Ok(())
    }

    /// A hash of all in an XML part that counts.
    fn part_content(&mut self, part: &str) -> Result<u64, Error> {
        if let Some(&hash) = self.contents.get(part) {
            return Ok(hash);
        }
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let hash = self.hash_text(&text, part, &rels)?;
        self.contents.insert(part.to_owned(), hash);
        Ok(hash)
    }

    fn hash_text(&mut self, text: &str, part: &str, rels: &Relationships) -> Result<u64, Error> {
        let mut xml = Source::unopened(text, part, rels);
        loop {
            match xml.next()? {
                Event::Start(root) => return self.hash_element(&mut xml, root),
                Event::Eof => return Err(Error::new(ErrorCode::InvalidXml, format!("{part} is empty"))),
                _ => {}
            }
        }
    }

    /// A hash of the element just started, read through its end tag without
    /// being held: a freeform's path or a chart can be long.
    fn hash_element(&mut self, xml: &mut Source<'_>, e: Element) -> Result<u64, Error> {
        let mut hash = Hash::new();
        // The open elements, and the depth below which nothing counts.
        let mut open: Vec<String> = Vec::new();
        let mut uncounted: Option<usize> = None;
        let mut next = Event::Start(e);
        loop {
            match next {
                Event::Start(e) => {
                    let parent = open.last().map_or("", String::as_str);
                    if uncounted.is_none() && !node::counts(parent, &e.name) {
                        uncounted = Some(open.len());
                    }
                    open.push(e.name.clone());
                    if uncounted.is_none() {
                        let node = self.start(xml.rels, e)?;
                        let mut attrs = node.describe_attrs();
                        attrs.sort_unstable();
                        let _ = write!(hash, "{}({}){{", node.name, attrs.join(","));
                    }
                }
                Event::End(_) => {
                    open.pop();
                    if uncounted.is_none() {
                        let _ = hash.write_str("}");
                    }
                    if uncounted == Some(open.len()) {
                        uncounted = None;
                    }
                    if open.is_empty() {
                        return Ok(hash.finish());
                    }
                }
                Event::Text(text) => {
                    let text = text.trim();
                    if uncounted.is_none() && !text.is_empty() {
                        let _ = write!(hash, "{text:?}");
                    }
                }
                Event::Eof => return Ok(hash.finish()),
            }
            next = xml.next()?;
        }
    }

    // -----------------------------------------------------------------------
    // The deck

    fn presentation(&mut self, main: &str, format: DeckFormat) -> Result<Presentation, Error> {
        let text = self.text(main)?;
        let rels = self.pkg.relationships(main)?;
        let mut listing = self.listing(&text, main, &rels)?;
        self.template.default_style = std::mem::take(&mut listing.default_style);
        self.read_authors(&rels)?;

        let table_styles = match rels.part("tableStyles") {
            Some(rel) => self.table_styles(&rel.target)?,
            None => BTreeMap::new(),
        };
        let mut masters = Vec::new();
        // A master listed twice is read once.
        let mut seen = HashSet::new();
        for rid in listing.master_rids.iter().filter(|rid| seen.insert(rid.as_str())) {
            // An entry without a part leaves the deck without that master,
            // which compares as such.
            let Some(rel) = rels.get(rid).filter(|r| r.kind == "slideMaster" && !r.external) else { continue };
            masters.push(self.master(&rel.target)?);
        }
        let mut slides = Vec::new();
        for (id, part) in &listing.slides {
            let mut slide = self.slide(part, *id)?;
            name_table_styles(&mut slide.shapes, &table_styles);
            slides.push(slide);
        }
        self.other_parts(&rels, &mut listing.properties)?;
        self.budget.take_n(listing.properties.len())?;

        let mut warnings = Vec::new();
        if !self.unread.is_empty() {
            let message = format!("pptdif does not compare what it cannot read: {}", self.unread.join(", "));
            warnings.push(Warning { code: "not_compared", message });
        }
        Ok(Presentation {
            format,
            slide_size: listing.slide_size,
            slides,
            sections: listing.sections,
            properties: listing.properties,
            table_styles,
            masters,
            template: std::mem::take(&mut self.template),
            warnings,
        })
    }

    /// What a part leads to by a relationship of its own: its macros, and
    /// files of a kind the reader doesn't know. Relationships have no order,
    /// so all of one kind are one value.
    fn other_parts(&mut self, rels: &Relationships, properties: &mut Format) -> Result<(), Error> {
        let mut kinds: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let known = |kind: &str| FOLLOWED.contains(&kind) || UNREAD.iter().any(|(_, kinds)| kinds.contains(&kind));
        for rel in rels.iter().filter(|r| !known(&r.kind)) {
            let shown = self.target(rel)?.to_string();
            kinds.entry(&rel.kind).or_default().push(shown);
        }
        for (kind, mut all) in kinds {
            all.sort_unstable();
            let name = if kind == "vbaProject" { "macros".to_owned() } else { format!("parts.{kind}") };
            node::file(properties, name, all.join("; "));
        }
        Ok(())
    }

    fn listing(&mut self, text: &str, part: &str, rels: &Relationships) -> Result<Listing, Error> {
        let (mut xml, root) = Source::open(text, part, rels, &["presentation"])?;
        let mut listing = Listing::default();
        let mut left = self.start(rels, root)?;
        let properties = &mut listing.properties;
        // Both are written where they differ from this.
        properties.insert("firstSlideNumber".into(), left.attr("firstSlideNum").unwrap_or_else(|| "1".to_owned()));
        let rtl = left.flag("rtl").unwrap_or(false);
        properties.insert("direction".into(), if rtl { "rightToLeft" } else { "leftToRight" }.to_owned());
        while let Some(e) = xml.child()? {
            let mut node = self.node(&mut xml, e)?;
            let children = std::mem::take(&mut node.children);
            match node.name.as_str() {
                "sldSz" => {
                    if let (Some(cx), Some(cy)) = (node.number("cx"), node.number("cy")) {
                        listing.slide_size = Some(Size { cx, cy });
                    }
                }
                "sldMasterIdLst" => {
                    for mut entry in children {
                        if let Some((rid, _)) = entry.target("id") {
                            self.budget.take()?;
                            listing.master_rids.push(rid);
                        }
                        node.put(entry);
                    }
                }
                "sldIdLst" => {
                    for mut entry in children {
                        let (Some(id), Some((rid, _))) = (entry.number("id"), entry.target("id")) else {
                            return Err(Error::new(
                                ErrorCode::InvalidXml,
                                format!("{part}: a slide entry lacks id or r:id"),
                            ));
                        };
                        let rel = rels.get(&rid).filter(|r| r.kind == "slide" && !r.external).ok_or_else(|| {
                            Error::new(ErrorCode::InvalidXml, format!("{part}: slide {id} names no slide part ({rid})"))
                        })?;
                        self.budget.take()?;
                        listing.slides.push((id, rel.target.clone()));
                        self.slide_ids.insert(id.to_string(), listing.slides.len());
                        // PowerPoint lists each slide part once; a part
                        // listed again would be read again, so it is refused.
                        if self.slides.insert(rel.target.clone(), listing.slides.len()).is_some() {
                            return Err(Error::new(
                                ErrorCode::InvalidXml,
                                format!("{part}: {} is listed as more than one slide", rel.target),
                            ));
                        }
                        node.put(entry);
                    }
                }
                "sectionLst" => {
                    let mut seen = HashMap::new();
                    for mut entry in children {
                        self.budget.take()?;
                        let mut section =
                            Section { name: entry.attr("name").unwrap_or_default(), slide_ids: Vec::new() };
                        let id = entry.attrs.iter().find(|a| a.name == "id").map(|a| a.value.to_uppercase());
                        self.sections.extend(id.map(|id| (id, called("section", &section.name, &mut seen))));
                        if let Some(list) = entry.child("sldIdLst") {
                            for mut slide in list.children {
                                self.budget.take()?;
                                section.slide_ids.extend(slide.number::<u32>("id"));
                            }
                        }
                        listing.sections.push(section);
                        node.put(entry);
                    }
                }
                "custShowLst" => {
                    let mut seen = HashMap::new();
                    for mut entry in children {
                        self.budget.take()?;
                        let of = |name: &str| entry.attrs.iter().find(|a| a.name == name).map(|a| a.value.clone());
                        let show = called("custom show", &of("name").unwrap_or_default(), &mut seen);
                        self.shows.extend(of("id").map(|id| (id, show)));
                        // The slides by reference, so that they compare as
                        // slides, wherever they are now.
                        let mut slides = Vec::new();
                        if let Some(list) = entry.child("sldLst") {
                            for mut slide in list.children {
                                self.budget.take()?;
                                let shown = slide.target("id").map(|(rid, to)| to.map_or(rid, |t| t.to_string()));
                                slides.extend(shown);
                            }
                        }
                        let name = format!("{CUSTOM_SHOWS}.{}", entry.attr("name").unwrap_or_default());
                        node::file(&mut listing.properties, name, slides.join(", "));
                        node.put(entry);
                    }
                }
                // Unverified; TODO.md.
                "embeddedFontLst" => {
                    for mut entry in children {
                        let name = entry.child("font").and_then(|mut f| f.attr("typeface")).unwrap_or_default();
                        // Regular, bold, italic: which ones are in the deck.
                        let cuts: Vec<&str> = entry.children.iter().map(|c| c.name.as_str()).collect();
                        node::file(&mut listing.properties, format!("embeddedFonts.{name}"), cuts.join(", "));
                    }
                }
                // A password to change the deck: that there is one, and by a
                // hash of its hash whether it is another.
                "modifyVerifier" => {
                    node.children = children;
                    let shown = format!("set, {}", node::short(fnv(&[node.describe().as_bytes()])));
                    node::file(&mut listing.properties, "passwordToModify".to_owned(), shown);
                    continue;
                }
                "defaultTextStyle" => {
                    node.children = children;
                    listing.default_style = self.levels(node)?;
                    continue;
                }
                _ => {
                    node.children = children;
                    left.children.push(node);
                    continue;
                }
            }
            left.put(node);
        }
        node::rest(&mut listing.properties, "", left);
        Ok(listing)
    }

    /// Comment authors from `ppt/authors.xml` (modern) and
    /// `ppt/commentAuthors.xml` (legacy), named by the presentation's
    /// relationships.
    fn read_authors(&mut self, rels: &Relationships) -> Result<(), Error> {
        for rel in rels.iter().filter(|r| !r.external) {
            let (prefix, root) = match rel.kind.as_str() {
                "authors" => ("m", "authorLst"),
                "commentAuthors" => ("l", "cmAuthorLst"),
                _ => continue,
            };
            let text = self.text(&rel.target)?;
            let none = Relationships::default();
            let (mut xml, _) = Source::open(&text, &rel.target, &none, &[root])?;
            while let Some(e) = xml.child()? {
                // Initials, colours, and account ids tell nobody who reads
                // the comments anything.
                let mut author = self.node(&mut xml, e)?;
                if let (Some(id), Some(name)) = (author.attr("id"), author.attr("name")) {
                    self.budget.take()?;
                    self.authors.insert(format!("{prefix}:{id}"), name);
                }
            }
        }
        Ok(())
    }

    /// The table styles the deck defines, by GUID in upper case. PowerPoint
    /// writes the ones its tables use.
    fn table_styles(&mut self, part: &str) -> Result<BTreeMap<String, TableStyle>, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, _) = Source::open(&text, part, &rels, &["tblStyleLst"])?;
        let mut styles = BTreeMap::new();
        while let Some(e) = xml.child()? {
            let mut style = self.node(&mut xml, e)?;
            // Without an id no table has it.
            let Some(id) = style.attr("styleId") else { continue };
            let name = style.attr("styleName").unwrap_or_default();
            if !plain_borders(&style) {
                self.ornate_styles.insert(id.to_uppercase());
            }
            let mut look = Format::new();
            node::rest(&mut look, "", style);
            self.budget.take_n(1 + look.len())?;
            styles.insert(id.to_uppercase(), TableStyle { name, look });
        }
        Ok(styles)
    }

    // -----------------------------------------------------------------------
    // Masters, layouts, and slides

    /// A master part, read whole: its name, layouts, shapes, text styles, and
    /// theme. Returns the view `inspect` shows; the rest joins the template.
    fn master(&mut self, part: &str) -> Result<Master, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["sldMaster"])?;
        let mut parts = self.page(&rels, root)?;
        let (mut title_style, mut body_style, mut other_style) = (Levels::new(), Levels::new(), Levels::new());
        // The master lists its layouts in order (`sldLayoutIdLst`); its
        // relationships alone have no order.
        let mut layout_rids = Vec::new();
        while let Some(e) = xml.child()? {
            match e.name.as_str() {
                "sldLayoutIdLst" => {
                    let mut node = self.node(&mut xml, e)?;
                    for mut entry in std::mem::take(&mut node.children) {
                        if let Some((rid, _)) = entry.target("id") {
                            self.budget.take()?;
                            layout_rids.push(rid);
                        }
                        node.put(entry);
                    }
                    parts.left.put(node);
                }
                "txStyles" => {
                    let mut node = self.node(&mut xml, e)?;
                    for (name, style) in [
                        ("titleStyle", &mut title_style),
                        ("bodyStyle", &mut body_style),
                        ("otherStyle", &mut other_style),
                    ] {
                        if let Some(levels) = node.child(name) {
                            *style = self.levels(levels)?;
                        }
                    }
                    parts.left.put(node);
                }
                _ => self.page_element(&mut xml, e, &mut parts)?,
            }
        }
        self.finish_page(&rels, &mut parts)?;
        let theme = match rels.part("theme") {
            Some(rel) => Some(self.theme(&rel.target)?),
            None => None,
        };
        let name: Option<Arc<str>> = parts.name.map(Arc::from);
        let index = self.template.masters.len();
        self.template.masters.push(MasterDef {
            part: part.to_owned(),
            name: name.clone(),
            shapes: parts.shapes,
            title_style,
            body_style,
            other_style,
            theme,
            page: parts.page,
        });
        self.masters.insert(part.to_owned(), index);
        let mut layouts = Vec::new();
        for rid in layout_rids {
            if let Some(rel) = rels.get(&rid).filter(|r| r.kind == "slideLayout" && !r.external) {
                let layout = self.layout(&rel.target, Some(index))?;
                layouts.push(self.template.layouts[layout].name.clone());
            }
        }
        Ok(Master { name, layouts })
    }

    /// The layout part's index in the template, read the first time it is
    /// named: by its master, or by a slide whose layout no master lists.
    fn layout(&mut self, part: &str, master: Option<usize>) -> Result<usize, Error> {
        if let Some(&index) = self.layouts.get(part) {
            return Ok(index);
        }
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["sldLayout"])?;
        let mut parts = self.page(&rels, root)?;
        while let Some(e) = xml.child()? {
            self.page_element(&mut xml, e, &mut parts)?;
        }
        shows_master(&mut parts);
        self.finish_page(&rels, &mut parts)?;
        let master = master.or_else(|| rels.part("slideMaster").and_then(|r| self.masters.get(&r.target).copied()));
        let index = self.template.layouts.len();
        self.template.layouts.push(LayoutDef {
            part: part.to_owned(),
            name: parts.name.map(Arc::from),
            master,
            shapes: parts.shapes,
            page: parts.page,
        });
        self.layouts.insert(part.to_owned(), index);
        Ok(index)
    }

    fn slide(&mut self, part: &str, id: u32) -> Result<Slide, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["sld"])?;
        let mut parts = self.page(&rels, root)?;
        // Hidden slides carry `show="0"` on the root.
        let hidden = parts.left.flag("show") == Some(false);
        while let Some(e) = xml.child()? {
            self.page_element(&mut xml, e, &mut parts)?;
        }
        shows_master(&mut parts);
        if let Some(name) = parts.name.take() {
            parts.page.properties.insert("name".into(), name);
        }
        self.finish_page(&rels, &mut parts)?;
        let mut slide = Slide {
            part: part.to_owned(),
            layout_part: None,
            id,
            hidden,
            layout: None,
            shapes: parts.shapes,
            notes: None,
            comments: Vec::new(),
            page: parts.page,
        };
        let mut seen = HashSet::new();
        for rel in rels.iter().filter(|r| !r.external && seen.insert(&r.target)) {
            match rel.kind.as_str() {
                "slideLayout" => {
                    let index = self.layout(&rel.target, None)?;
                    slide.layout.clone_from(&self.template.layouts[index].name);
                    slide.layout_part = Some(rel.target.clone());
                }
                "notesSlide" => slide.notes = Some(self.notes(&rel.target)?),
                // Legacy comment lists and modern comments both end their
                // relationship type in `comments` (modern observed, legacy
                // unverified; TODO.md).
                "comments" => slide.comments.extend(self.comments(&rel.target)?),
                _ => {}
            }
        }
        Ok(slide)
    }

    fn page(&mut self, rels: &Relationships, root: Element) -> Result<PageParts, Error> {
        Ok(PageParts { name: None, shapes: Vec::new(), page: Page::default(), left: self.start(rels, root)? })
    }

    /// An element right below the root of a slide, layout, or master.
    fn page_element(&mut self, xml: &mut Source<'_>, e: Element, parts: &mut PageParts) -> Result<(), Error> {
        if e.name == "cSld" {
            let mut common = self.start(xml.rels, e)?;
            parts.name = common.attr("name").filter(|n| !n.is_empty());
            while let Some(e) = xml.child()? {
                if e.name == "spTree" {
                    let tree = self.shape(xml, e, ShapeKind::Group)?;
                    parts.shapes = tree.children;
                    // The tree is a group, though nobody can touch it.
                    let own = tree.about.iter().chain(tree.look.iter());
                    let at = tree.geometry.map(placed_at).filter(|at| at != &placed_at(Geometry::default()));
                    let at = at.map(|at| ("shapeTree.position".into(), at));
                    let own = own.map(|(k, v)| (format!("shapeTree.{k}").into(), v.clone()));
                    parts.page.properties.extend(own.chain(at));
                } else if e.name == "bg" {
                    let node = self.node(xml, e)?;
                    background(node, &mut parts.page.properties);
                } else if e.name == "controls" {
                    let mut node = self.node(xml, e)?;
                    for control in &mut node.children {
                        self.preview(xml.rels, control)?;
                    }
                    common.children.push(node);
                } else {
                    let node = self.node(xml, e)?;
                    common.children.push(node);
                }
            }
            parts.left.put(common);
            return Ok(());
        }
        let mut node = self.node(xml, e)?;
        let properties = &mut parts.page.properties;
        match node.name.as_str() {
            "clrMap" => node::rest(properties, "colorMap", node),
            "clrMapOvr" => {
                // `masterClrMapping`, which PowerPoint writes on every
                // slide, says what an override that is missing says. The
                // override itself is unverified; TODO.md.
                node.child("masterClrMapping");
                if let Some(map) = node.child("overrideClrMapping") {
                    node::rest(properties, "colorMap", map);
                }
                parts.left.put(node);
            }
            "transition" => {
                // What it looks like is an element of that name (unverified;
                // TODO.md).
                let look = node.children.iter().position(|c| c.name != "sndAc").map(|at| node.children.remove(at));
                if let Some(look) = look {
                    properties.insert("transition.effect".into(), look.name.clone());
                    node::rest(properties, "transition.effect", look);
                }
                node::rest(properties, "transition", node);
            }
            "timing" => animation::read(node, &mut parts.page),
            _ => parts.left.children.push(node),
        }
        Ok(())
    }

    fn finish_page(&mut self, rels: &Relationships, parts: &mut PageParts) -> Result<(), Error> {
        for part in theme_overrides(rels) {
            if !self.overrides.contains_key(part) {
                let text = self.text(part)?;
                let own = self.pkg.relationships(part)?;
                let (mut xml, root) = Source::open(&text, part, &own, &["themeOverride"])?;
                let node = self.node(&mut xml, root)?;
                let mut settings = Format::new();
                node::rest(&mut settings, "themeOverride", node);
                self.overrides.insert(part.to_owned(), settings);
            }
            for (path, value) in &self.overrides[part] {
                node::file(&mut parts.page.properties, path.to_string(), value.clone());
            }
        }
        self.other_parts(rels, &mut parts.page.properties)?;
        node::rest(&mut parts.page.properties, "", std::mem::take(&mut parts.left));
        self.budget.take_n(parts.page.properties.len() + parts.page.timeline.len())
    }

    /// A theme part: its name, fonts, colours, and the line, fill, and
    /// effect styles.
    fn theme(&mut self, part: &str) -> Result<Theme, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["theme"])?;
        let mut node = self.node(&mut xml, root)?;
        let mut theme = Theme { name: node.attr("name"), ..Theme::default() };
        let mut elements = node.child("themeElements").unwrap_or_default();
        if let Some(mut scheme) = elements.child("clrScheme") {
            for slot in THEME_COLORS {
                if let Some(color) = scheme.child(slot) {
                    theme.colors.insert(slot, color.describe_inside());
                }
            }
            elements.put(scheme);
        }
        if let Some(mut scheme) = elements.child("fontScheme") {
            let Theme {
                major, minor, major_east_asian, minor_east_asian, major_complex, minor_complex, styles, ..
            } = &mut theme;
            for (name, latin, east_asian, complex) in [
                ("majorFont", major, major_east_asian, major_complex),
                ("minorFont", minor, minor_east_asian, minor_complex),
            ] {
                let Some(mut font) = scheme.child(name) else { continue };
                for (script, face) in [("latin", latin), ("ea", east_asian), ("cs", complex)] {
                    if let Some(mut own) = font.child(script) {
                        *face = own.attr("typeface").filter(|f| !f.is_empty());
                        font.put(own);
                    }
                }
                for mut own in std::mem::take(&mut font.children) {
                    if own.name == "font"
                        && let Some(script) = own.attr("script")
                    {
                        node::file(styles, format!("{name}.{script}"), own.attr("typeface").unwrap_or_default());
                    }
                    font.put(own);
                }
                node::rest(styles, name, font);
            }
            elements.put(scheme);
        }
        if let Some(mut scheme) = elements.child("fmtScheme") {
            for (list, name) in [
                ("fillStyleLst", "fillStyle"),
                ("lnStyleLst", "lineStyle"),
                ("effectStyleLst", "effectStyle"),
                ("bgFillStyleLst", "backgroundStyle"),
            ] {
                for (i, style) in scheme.child(list).into_iter().flat_map(|l| l.children).enumerate() {
                    if name == "lineStyle" {
                        theme.lines.push(line(&style));
                    }
                    theme.styles.insert(format!("{name}[{}]", i + 1).into(), settled(style.describe()));
                }
            }
            elements.put(scheme);
        }
        node.put(elements);
        node::rest(&mut theme.styles, "", node);
        self.budget.take_n(theme.styles.len())?;
        Ok(theme)
    }

    /// The speaker notes: the text of the notes page's body placeholder, then
    /// of anything else written there. How notes pages look, with their
    /// headers and footers, doesn't count.
    fn notes(&mut self, part: &str) -> Result<Vec<Paragraph>, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["notes"])?;
        let mut parts = self.page(&rels, root)?;
        while let Some(e) = xml.child()? {
            self.page_element(&mut xml, e, &mut parts)?;
        }
        let kind = |s: &Shape| s.placeholder.as_ref().map(|p| p.kind.clone());
        let written = |body: bool| {
            let shapes = parts.shapes.iter().flat_map(Shape::walk);
            shapes.filter(move |s| match kind(s).as_deref() {
                Some("body") => body,
                Some("sldImg" | "sldNum" | "hdr" | "ftr" | "dt") => false,
                _ => !body,
            })
        };
        Ok(written(true).chain(written(false)).flat_map(|s| s.text.iter().flatten().cloned()).collect())
    }

    /// A slide's comments, each with its replies. A modern comment keeps its
    /// replies in `p188:replyLst`; a legacy reply is a `cm` of its own whose
    /// `p15:threadingInfo` names a `parentCm` (unverified; TODO.md).
    fn comments(&mut self, part: &str) -> Result<Vec<Comment>, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        // `p:cmLst` or `p188:cmLst`.
        let (mut xml, _) = Source::open(&text, part, &rels, &["cmLst"])?;
        let mut comments: Vec<Comment> = Vec::new();
        // Legacy comments by `(authorId, idx)`, for replies to find them.
        let mut legacy: HashMap<(String, String), usize> = HashMap::new();
        while let Some(e) = xml.child()? {
            self.budget.take()?;
            let mut cm = self.node(&mut xml, e)?;
            let (author_id, index) = (cm.attr("authorId"), cm.attr("idx"));
            let text = comment_text(&mut cm);
            let mut thread = cm.child("threadingInfo");
            if let Some(mut parent) = thread.as_mut().and_then(|t| t.child("parentCm"))
                && let (Some(a), Some(i)) = (parent.attr("authorId"), parent.attr("idx"))
                && let Some(&k) = legacy.get(&(a, i))
            {
                let reply = self.by_author(author_id.as_deref(), text);
                let Comment { replies, about, .. } = &mut comments[k];
                replies.push(reply);
                let before = about.len();
                node::rest(about, &format!("replies[{}]", replies.len()), cm);
                self.budget.take_n(about.len() - before)?;
                continue;
            }
            let mut comment = Comment {
                author: self.author(author_id.as_deref()),
                text,
                replies: Vec::new(),
                resolved: take_resolved(&mut cm),
                about: Format::new(),
            };
            for (n, mut reply) in cm.child("replyLst").into_iter().flat_map(|l| l.children).enumerate() {
                self.budget.take()?;
                let id = reply.attr("authorId");
                let text = comment_text(&mut reply);
                comment.replies.push(self.by_author(id.as_deref(), text));
                node::rest(&mut comment.about, &format!("replies[{}]", n + 1), reply);
            }
            node::rest(&mut comment.about, "", cm);
            self.budget.take_n(comment.about.len())?;
            if let (Some(a), Some(i)) = (author_id, index) {
                legacy.insert((a, i), comments.len());
            }
            comments.push(comment);
        }
        Ok(comments)
    }

    /// Modern author ids are GUIDs and legacy ones numbers, so one lookup in
    /// each table cannot confuse them.
    fn author(&self, id: Option<&str>) -> Option<String> {
        let id = id?;
        self.authors.get(&format!("m:{id}")).or_else(|| self.authors.get(&format!("l:{id}"))).cloned()
    }

    fn by_author(&self, id: Option<&str>, text: String) -> String {
        match self.author(id) {
            Some(name) => format!("{name}: {text}"),
            None => text,
        }
    }

    // -----------------------------------------------------------------------
    // Shapes

    /// One shape, its start tag just read, through its end tag. A group's
    /// members are read into `children`; a slide's `spTree` is read as a
    /// group whose members are the slide's shapes.
    fn shape(&mut self, xml: &mut Source<'_>, e: Element, kind: ShapeKind) -> Result<Shape, Error> {
        let mut shape = Shape::new(kind);
        let (mut about, mut look) = (Format::new(), Format::new());
        let mut left = self.start(xml.rels, e)?;
        if kind == ShapeKind::Ink
            && let Some((rid, ink)) = left.target("id")
        {
            about.insert("ink".into(), ink.map_or(rid, |t| t.to_string()));
        }
        while let Some(e) = xml.child()? {
            // Inside a group every shape element is a member; inside any
            // other shape it is part of that shape.
            if kind == ShapeKind::Group
                && let Some(member) = shape_kind(&e.name)
            {
                self.budget.take()?;
                shape.children.push(self.shape(xml, e, member)?);
                continue;
            }
            match e.name.as_str() {
                "spPr" | "grpSpPr" => self.shape_properties(xml, e, &mut shape, &mut look)?,
                "txBody" if kind == ShapeKind::Shape && shape.text.is_none() => {
                    let body = self.text_body(xml, e)?;
                    shape.text = Some(body.paragraphs);
                    shape.list_style = body.levels;
                    shape.text_box = self.budget.share(body.text_box)?;
                    left.put(body.left);
                }
                "graphic" => self.graphic(xml, e, &mut shape, &mut about)?,
                _ => {
                    let mut node = self.node(xml, e)?;
                    match node.name.as_str() {
                        "style" => {
                            shape.style = Some(shape_style(&mut node));
                            left.put(node);
                        }
                        "xfrm" if shape.geometry.is_none() => {
                            shape.geometry = Some(geometry(&mut node));
                            left.put(node);
                        }
                        "blipFill" if kind == ShapeKind::Picture && shape.image.is_none() => {
                            shape.image = self.image(&mut node)?;
                            left.put(node);
                        }
                        name if name.starts_with("nv") && node::counts(&left.name, name) => {
                            identity(node, &mut shape, &mut about);
                        }
                        _ => left.children.push(node),
                    }
                }
            }
        }
        node::rest(&mut about, "", left);
        shape.about = self.budget.share(about)?;
        shape.look = self.budget.share(look)?;
        Ok(shape)
    }

    /// A shape's own properties (`spPr`, `grpSpPr`): geometry, outline, fill,
    /// line, and effects.
    fn shape_properties(
        &mut self,
        xml: &mut Source<'_>,
        e: Element,
        shape: &mut Shape,
        look: &mut Format,
    ) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        while let Some(e) = xml.child()? {
            // A freeform's path is its outline: compared by a hash, since it
            // can be long.
            if e.name == "custGeom" {
                shape.outline = Some(format!("custom:{:016x}", self.hash_element(xml, e)?));
                continue;
            }
            let mut node = self.node(xml, e)?;
            match node.name.as_str() {
                "xfrm" => {
                    shape.geometry = Some(geometry(&mut node));
                    left.put(node);
                }
                "prstGeom" => {
                    shape.outline = node.attr("prst");
                    adjustments(&mut node, "adjustments", look);
                    left.put(node);
                }
                "ln" => shape.line = Some(line(&node)).filter(|l| *l != Line::default()),
                name if FILLS.contains(&name) => shape.fill = Some(settled(node.describe())),
                _ => left.children.push(node),
            }
        }
        node::rest(look, "", left);
        Ok(())
    }

    /// What a graphic frame holds (`a:graphic`): a table, a chart, `SmartArt`,
    /// an embedded object, or something newer.
    fn graphic(
        &mut self,
        xml: &mut Source<'_>,
        e: Element,
        shape: &mut Shape,
        about: &mut Format,
    ) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        while let Some(e) = xml.child()? {
            let mut data = self.start(xml.rels, e)?;
            let uri = data.attr("uri").unwrap_or_default();
            shape.kind = frame_kind(&uri);
            if shape.kind == ShapeKind::OtherFrame {
                about.insert("content".into(), uri);
            }
            while let Some(e) = xml.child()? {
                if e.name == "tbl" && shape.table.is_none() {
                    shape.table = Some(self.table(xml, e)?);
                    continue;
                }
                let mut node = self.node(xml, e)?;
                match node.name.as_str() {
                    "chart" if shape.chart.is_none() => {
                        shape.chart = Some(self.chart(xml.rels, &mut node)?);
                        data.put(node);
                    }
                    "relIds" => {
                        if let Some(diagram) = self.diagram(xml.rels, &mut node)? {
                            about.insert("diagram".into(), diagram);
                        }
                        data.put(node);
                    }
                    // Unverified; TODO.md.
                    "oleObj" => {
                        if let Some((rid, object)) = node.target("id") {
                            about.insert("object".into(), object.map_or(rid, |t| t.to_string()));
                        }
                        self.preview(xml.rels, &mut node)?;
                        node::rest(about, "object", node);
                    }
                    _ => data.children.push(node),
                }
            }
            left.put(data);
        }
        node::rest(about, "", left);
        Ok(())
    }

    /// The chart a frame names. A frame without a relationship to one holds
    /// none; a relationship to a part that is missing is an error, since
    /// nothing can be said about such a chart.
    fn chart(&mut self, rels: &Relationships, node: &mut Node) -> Result<ChartRef, Error> {
        let rel = node.target("id").and_then(|(rid, _)| rels.get(&rid)).filter(|r| !r.external);
        let Some(rel) = rel else { return Ok(ChartRef { data: None, content: None }) };
        // One that many frames show costs its records for each of them, since
        // it compares in each.
        if let Some((chart, cost)) = self.charts.get(&rel.target) {
            self.budget.take_n(*cost)?;
            return Ok(chart.clone());
        }
        let left = self.budget.left;
        // The newer kinds (`chartEx`) hold their data another way.
        let data = if rel.kind == "chart" {
            let text = self.text(&rel.target)?;
            Some(Arc::new(crate::chart::read_chart(&text, &rel.target, &mut self.budget)?))
        } else {
            None
        };
        let mut hash = self.part_content(&rel.target)?;
        // A chart pasted with its colours has a theme of its own, which
        // nothing in it names.
        let own = self.pkg.relationships(&rel.target)?;
        for part in theme_overrides(&own) {
            let content = self.part_content(part)?;
            hash = fnv(&[&hash.to_le_bytes(), &content.to_le_bytes()]);
        }
        let chart = ChartRef { data, content: Some(hash) };
        self.charts.insert(rel.target.clone(), (chart.clone(), left - self.budget.left));
        Ok(chart)
    }

    /// A `SmartArt` diagram by a hash over its parts: the data, layout, style,
    /// and colours it names, and the drawing its data names.
    fn diagram(&mut self, rels: &Relationships, node: &mut Node) -> Result<Option<String>, Error> {
        let mut parts = Vec::new();
        let mut name = String::from("diagram");
        for id in ["dm", "lo", "qs", "cs"] {
            let Some((_, Some(Target::Part(part)))) = node.target(id) else { continue };
            match (id, self.named_by_diagram(&part, id)?) {
                ("lo", Some(layout)) => name = layout,
                ("dm", Some(drawing)) => {
                    let drawing = rels.get(&drawing).filter(|r| !r.external);
                    parts.extend(drawing.map(|rel| rel.target.clone()));
                }
                _ => {}
            }
            parts.push(part);
        }
        if parts.is_empty() {
            return Ok(None);
        }
        let mut hash = Hash::new();
        for part in parts {
            let _ = write!(hash, "{:016x}", self.part_content(&part)?);
        }
        Ok(Some(format!("{name}, {}", node::short(hash.finish()))))
    }

    /// What a part of a diagram names: a layout (`lo`) itself, and the data
    /// (`dm`) the slide's relationship to the drawing.
    fn named_by_diagram(&mut self, part: &str, id: &'static str) -> Result<Option<String>, Error> {
        let key = (part.to_owned(), id);
        if let Some(known) = self.diagrams.get(&key) {
            return Ok(known.clone());
        }
        let none = Relationships::default();
        let named = match id {
            "lo" => {
                let text = self.text(part)?;
                let (_, root) = Source::open(&text, part, &none, &["layoutDef"])?;
                // `urn:microsoft.com/office/officeart/2005/8/layout/process1`
                root.attr("uniqueId").and_then(|id| id.rsplit('/').next()).map(str::to_owned)
            }
            "dm" => {
                let text = self.text(part)?;
                let mut xml = Source::unopened(&text, part, &none);
                loop {
                    match xml.next()? {
                        Event::Start(e) if e.name == "dataModelExt" => break e.attr("relId").map(str::to_owned),
                        Event::Eof => break None,
                        _ => {}
                    }
                }
            }
            _ => None,
        };
        self.diagrams.insert(key, named.clone());
        Ok(named)
    }

    /// A picture's `blipFill`: its image, any crop, and what is done to it.
    fn image(&mut self, node: &mut Node) -> Result<Option<Image>, Error> {
        let Some(mut blip) = node.child("blip") else { return Ok(None) };
        let mut look = Format::new();
        let (embedded, linked) = (blip.target("embed"), blip.target("link"));
        let shown = embedded.as_ref().or(linked.as_ref());
        let Some((rid, target)) = shown else {
            node.children.insert(0, blip);
            return Ok(None);
        };
        let (part, content) = match target {
            Some(Target::File(file)) => match file.content {
                FileContent::Read { size, hash } => (file.part.clone(), Some((size, hash))),
                _ => (file.to_string(), None),
            },
            Some(target) => (target.to_string(), None),
            None => (rid.clone(), None),
        };
        if embedded.is_some()
            && let Some((rid, target)) = linked
        {
            look.insert("linkedFile".into(), target.map_or(rid, |t| t.to_string()));
        }
        let mut crop = None;
        if let Some(mut rect) = node.child("srcRect") {
            let mut sides = rect.describe_attrs();
            sides.sort_unstable();
            crop = Some(sides.join(",")).filter(|c| !c.is_empty());
            rect.attrs.clear();
            node.put(rect);
        }
        node::rest(&mut look, "", blip);
        node::rest(&mut look, "", std::mem::take(node));
        Ok(Some(Image { part, content, crop, look: self.budget.share(look)? }))
    }

    /// A table (`a:tbl`): rows of cells with text.
    fn table(&mut self, xml: &mut Source<'_>, e: Element) -> Result<Table, Error> {
        let mut table = Table::default();
        let mut look = Format::new();
        let mut plain = true;
        let mut left = self.start(xml.rels, e)?;
        while let Some(e) = xml.child()? {
            if e.name == "tr" {
                self.budget.take()?;
                let mut row = self.start(xml.rels, e)?;
                table.heights.push(row.number("h").unwrap_or(0));
                let mut cells = Vec::new();
                while let Some(e) = xml.child()? {
                    if e.name == "tc" {
                        cells.push(self.cell(xml, e, plain)?);
                    } else {
                        let node = self.node(xml, e)?;
                        row.children.push(node);
                    }
                }
                table.rows.push(cells);
                node::rest(&mut look, &format!("row[{}]", table.rows.len()), row);
                continue;
            }
            let mut node = self.node(xml, e)?;
            match node.name.as_str() {
                "tblPr" => {
                    table.options = TABLE_OPTIONS.map(|name| node.flag(name).unwrap_or(false));
                    table.style = node.child("tableStyleId").map(|id| id.text.trim().to_uppercase());
                    plain = table.style.as_ref().is_none_or(|id| !self.ornate_styles.contains(id));
                    table.fill = node.one_of(FILLS).map(|fill| settled(fill.describe()));
                    node::rest(&mut look, "", node);
                }
                "tblGrid" => {
                    for mut column in std::mem::take(&mut node.children) {
                        table.widths.push(column.number("w").unwrap_or(0));
                        node.put(column);
                    }
                    left.put(node);
                }
                _ => left.children.push(node),
            }
        }
        node::rest(&mut look, "", left);
        table.look = self.budget.share(look)?;
        Ok(table)
    }

    /// A cell of a table whose style has `plain` borders.
    fn cell(&mut self, xml: &mut Source<'_>, e: Element, plain: bool) -> Result<Cell, Error> {
        self.budget.take()?;
        let mut left = self.start(xml.rels, e)?;
        // Both flags are taken, whatever the first one says.
        let covered = [left.flag("hMerge"), left.flag("vMerge")];
        let mut span = |name| left.number::<usize>(name).unwrap_or(1).max(1);
        let span = (span("gridSpan"), span("rowSpan"));
        let mut cell = Cell {
            text: Vec::new(),
            merged: covered.contains(&Some(true)),
            span,
            list_style: None,
            fill: None,
            look: Arc::default(),
        };
        let mut look = Format::new();
        while let Some(e) = xml.child()? {
            if e.name == "txBody" {
                let body = self.text_body(xml, e)?;
                cell.text = body.paragraphs;
                cell.list_style = body.levels;
                left.put(body.left);
                // `tcPr` decides on the box around a cell's text; what is
                // written here all the same counts like everything else.
                let said = body.text_box.into_iter().filter(|(k, v)| !TEXT_BOX_DEFAULTS.contains(&(k, v)));
                look.extend(said.map(|(k, v)| (format!("textBox.{k}").into(), v)));
                continue;
            }
            let mut node = self.node(xml, e)?;
            if node.name == "tcPr" {
                cell.fill = node.one_of(FILLS).map(|fill| settled(fill.describe()));
                cell_look(&mut node, plain, &mut look);
                node::rest(&mut look, "", node);
            } else {
                left.children.push(node);
            }
        }
        node::rest(&mut look, "", left);
        cell.look = self.budget.share(look)?;
        Ok(cell)
    }

    // -----------------------------------------------------------------------
    // Text

    /// The text body just started, through its end tag.
    fn text_body(&mut self, xml: &mut Source<'_>, e: Element) -> Result<Body, Error> {
        let mut body = Body { left: self.start(xml.rels, e)?, ..Body::default() };
        while let Some(e) = xml.child()? {
            if e.name == "p" {
                body.paragraphs.push(self.paragraph(xml, e)?);
                continue;
            }
            let node = self.node(xml, e)?;
            match node.name.as_str() {
                "bodyPr" => body.text_box = text_box(node),
                "lstStyle" => {
                    let levels = self.levels(node)?;
                    // PowerPoint writes an empty one in every text and cell.
                    body.levels = levels.iter().any(|l| *l != LevelStyle::default()).then_some(levels);
                }
                _ => body.left.children.push(node),
            }
        }
        Ok(body)
    }

    fn paragraph(&mut self, xml: &mut Source<'_>, e: Element) -> Result<Paragraph, Error> {
        self.budget.take()?;
        let mut left = self.start(xml.rels, e)?;
        let mut paragraph = Paragraph { level: 0, format: Arc::default(), effective: Arc::default(), runs: Vec::new() };
        let mut format = Format::new();
        // The paragraph's own `a:defRPr`, which its runs take after what they
        // write and before the shape's list style (observed in PowerPoint on
        // a deck edited to carry one, 2026-12-14; PowerPoint itself writes
        // none in the fixtures).
        let mut default = Format::new();
        while let Some(e) = xml.child()? {
            if matches!(e.name.as_str(), "r" | "br" | "fld") {
                paragraph.runs.extend(self.run(xml, e, &default)?);
                continue;
            }
            let mut node = self.node(xml, e)?;
            match node.name.as_str() {
                "pPr" => {
                    paragraph.level = node.number("lvl").unwrap_or(0);
                    let style = paragraph_format(node);
                    (format, default) = (style.paragraph, style.run);
                }
                // An equation: its letters and figures as one run, and how
                // they are set as that run's formatting (unverified; TODO.md).
                "m" => {
                    self.budget.take()?;
                    let mut text = String::new();
                    collect_text(&node, &mut text);
                    let own = Format::from([("equation".into(), settled(node.describe_inside()))]);
                    let format = self.budget.share(own)?;
                    paragraph.runs.push(Run { kind: RunKind::Text, text, format, effective: Arc::default() });
                }
                _ => left.children.push(node),
            }
        }
        node::rest(&mut format, "", left);
        paragraph.format = self.budget.share(format)?;
        Ok(paragraph)
    }

    /// A run, line break, or field. A run without text says nothing.
    fn run(&mut self, xml: &mut Source<'_>, e: Element, default: &Format) -> Result<Option<Run>, Error> {
        let mut left = self.start(xml.rels, e)?;
        let mut text = None;
        let mut format = Format::new();
        while let Some(e) = xml.child()? {
            if e.name == "t" {
                text = Some(xml.text()?);
                continue;
            }
            let node = self.node(xml, e)?;
            if node.name == "rPr" { format = run_format(node) } else { left.children.push(node) }
        }
        let kind = match left.name.as_str() {
            "br" => RunKind::Break,
            "fld" => {
                let kind = left.attr("type").filter(|kind| !kind.is_empty());
                RunKind::Field(kind.unwrap_or_else(|| "field".to_owned()))
            }
            _ if text.is_none() => return Ok(None),
            _ => RunKind::Text,
        };
        self.budget.take()?;
        node::rest(&mut format, "", left);
        crate::inherit::inherit(&mut format, default);
        let format = self.budget.share(format)?;
        Ok(Some(Run { kind, text: text.unwrap_or_default(), format, effective: Arc::default() }))
    }

    /// A list style (`a:lstStyle`, `p:titleStyle`, `p:defaultTextStyle`, ...):
    /// each level's paragraph properties and default run properties.
    fn levels(&mut self, node: Node) -> Result<Levels, Error> {
        let mut levels: Levels = vec![LevelStyle::default(); 9];
        // `a:defPPr` underlies every level.
        let mut base = LevelStyle::default();
        let mut left = Node { name: node.name, attrs: node.attrs, ..Node::default() };
        for child in node.children {
            let level = child.name.strip_prefix("lvl").and_then(|n| n.strip_suffix("pPr"));
            let level = level.and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n));
            let slot = match level {
                Some(n) => &mut levels[n - 1],
                None if child.name == "defPPr" => &mut base,
                None => {
                    left.children.push(child);
                    continue;
                }
            };
            *slot = paragraph_format(child);
            self.budget.take_n(1 + slot.paragraph.len() + slot.run.len())?;
        }
        node::rest(&mut levels[0].paragraph, "", left);
        for level in &mut levels {
            crate::inherit::inherit(&mut level.paragraph, &base.paragraph);
            crate::inherit::inherit(&mut level.run, &base.run);
        }
        Ok(levels)
    }
}

/// What to call the next section or custom show of this name: `section
/// "Costs"`, and the k-th of one name with its number, as they pair.
fn called(what: &str, name: &str, seen: &mut HashMap<String, usize>) -> String {
    let k = seen.entry(name.to_owned()).or_default();
    *k += 1;
    if *k == 1 { format!("{what} {name:?}") } else { format!("{what} {name:?} ({k})") }
}

/// What a VML drawing has for an object or a control.
#[derive(Debug, Clone, Default)]
struct Drawn {
    image: Option<String>,
    place: Option<Node>,
}

/// The number of a VML shape: an object names it as `_x0000_s1026`, a control
/// as `1026`.
fn vml_number(id: &str) -> &str {
    id.strip_prefix("_x0000_s").unwrap_or(id)
}

/// Around the picture of a control PowerPoint writes `<![if gte mso 9]>` and
/// `<![endif]>`, which isn't XML.
fn without_conditions(mut text: &str) -> String {
    let mut xml = String::with_capacity(text.len());
    while let Some((before, after)) = text.split_once("<![") {
        xml.push_str(before);
        text = if after.starts_with("if") || after.starts_with("endif") {
            after.split_once("]>").map_or("", |(_, rest)| rest)
        } else {
            xml.push_str("<![");
            after
        };
    }
    xml.push_str(text);
    xml
}

/// The shapes of a VML drawing by their number, which is `o:spid` where the
/// shape has a name (its `id` then) and else `id`: the part each one's picture
/// is in, and its place.
fn vml_shapes(text: &str, part: &str, rels: &Relationships) -> Result<Vec<(String, Drawn)>, Error> {
    let mut xml = Parser::new(text, part);
    let mut shapes: Vec<(String, Drawn)> = Vec::new();
    // Which of them each open element is.
    let mut open: Vec<Option<usize>> = Vec::new();
    loop {
        match xml.next()? {
            Event::Start(e) => {
                let image = e.attr("relid").filter(|_| e.name == "imagedata").and_then(|id| rels.get(id));
                if let (Some(rel), Some(&shape)) = (image, open.iter().rev().flatten().next()) {
                    shapes[shape].1.image = Some(rel.target.clone());
                }
                let number = e.prefixed_attr("spid").or_else(|| e.plain_attr("id"));
                open.push(number.map(|number| {
                    let place = e.plain_attr("style").and_then(placed_by_style);
                    shapes.push((vml_number(number).to_owned(), Drawn { place, ..Drawn::default() }));
                    shapes.len() - 1
                }));
            }
            Event::End(_) => {
                open.pop();
            }
            Event::Text(_) => {}
            Event::Eof => return Ok(shapes),
        }
    }
}

/// A control's place on the page, named and rounded like that of a shape.
fn place_node(values: impl IntoIterator<Item = (&'static str, String)>) -> Node {
    let attribute =
        |(name, value): (&str, String)| Attribute { name: name.to_owned(), value, prefixed: false, target: None };
    Node { name: "geometry".to_owned(), attrs: values.into_iter().map(attribute).collect(), ..Node::default() }
}

fn hundredths(points: f64) -> String {
    ((points * 100.0).round() / 100.0).to_string()
}

fn placed(at: Geometry) -> Node {
    let points = |emu: i64| hundredths(emu as f64 / 12_700.0);
    let frame = [("x", at.x), ("y", at.y), ("width", at.cx), ("height", at.cy)].map(|(name, emu)| (name, points(emu)));
    let turned = (at.rotation != 0).then(|| ("rotation", (at.rotation as f64 / 60_000.0).to_string()));
    let flipped = [("flipH", at.flip_h), ("flipV", at.flip_v)].into_iter().filter(|(_, flip)| *flip);
    place_node(frame.into_iter().chain(turned).chain(flipped.map(|(name, _)| (name, "1".to_owned()))))
}

/// The place in a VML shape's style, which PowerPoint gives in points or
/// inches: `position:absolute;left:95pt;top:2in;width:144pt;height:118pt`.
fn placed_by_style(style: &str) -> Option<Node> {
    let values = style.split(';').filter_map(|part| {
        let (name, value) = part.split_once(':')?;
        let name = match name.trim() {
            "left" => "x",
            "top" => "y",
            "width" => "width",
            "height" => "height",
            _ => return None,
        };
        let value = value.trim();
        let length = |unit: &str| value.strip_suffix(unit)?.parse::<f64>().ok();
        let points = length("pt").or_else(|| Some(length("in")? * 72.0));
        Some((name, points.map_or_else(|| value.to_owned(), hundredths)))
    });
    let place = place_node(values);
    (!place.attrs.is_empty()).then_some(place)
}

/// Files whether a slide or layout shows its master's shapes, which it does
/// unless it says otherwise.
fn shows_master(parts: &mut PageParts) {
    let shown = parts.left.flag("showMasterSp").unwrap_or(true);
    parts.page.properties.insert("masterShapes".into(), if shown { "1" } else { "0" }.to_owned());
}

/// A background (`p:bg`): a fill of its own, or one of the theme's.
fn background(mut node: Node, properties: &mut Format) {
    let shown = match node.child("bgPr") {
        Some(mut own) => {
            let fill = own.one_of(FILLS);
            node.put(own);
            fill
        }
        None => node.child("bgRef"),
    };
    if let Some(shown) = shown {
        properties.insert("background".into(), settled(shown.describe()));
    }
    for part in std::mem::take(&mut node.children) {
        node::rest(properties, "background", part);
    }
    node::rest(properties, "background", node);
}

/// A position and a child frame in one line.
fn placed_at(g: Geometry) -> String {
    let (x, y, cx, cy) = g.child.unwrap_or_default();
    format!("{} {} {} {} {} {} {} / {x} {y} {cx} {cy}", g.x, g.y, g.cx, g.cy, g.rotation, g.flip_h, g.flip_v)
}

/// Names the style of every table among `shapes`, at any depth.
fn name_table_styles(shapes: &mut [Shape], styles: &BTreeMap<String, TableStyle>) {
    for shape in shapes {
        name_table_styles(&mut shape.children, styles);
        if let Some(table) = &mut shape.table {
            table.style_name = table.style.as_ref().and_then(|id| styles.get(id)).map(|s| s.name.clone());
        }
    }
}

/// The element names that are one shape in a shape tree.
fn shape_kind(name: &str) -> Option<ShapeKind> {
    Some(match name {
        "sp" => ShapeKind::Shape,
        "grpSp" => ShapeKind::Group,
        "pic" => ShapeKind::Picture,
        "cxnSp" => ShapeKind::Connector,
        // A graphic frame's kind is settled by its `graphicData`.
        "graphicFrame" => ShapeKind::OtherFrame,
        // Unverified; TODO.md.
        "contentPart" => ShapeKind::Ink,
        _ => return None,
    })
}

fn frame_kind(uri: &str) -> ShapeKind {
    // Transitional and Strict namespaces differ only before the last segment.
    match uri.rsplit('/').next().unwrap_or(uri) {
        "table" => ShapeKind::Table,
        "chart" | "chartex" => ShapeKind::Chart,
        "diagram" => ShapeKind::Diagram,
        "ole" => ShapeKind::OleObject,
        _ => ShapeKind::OtherFrame,
    }
}

/// Fill elements of a shape's properties.
pub(crate) const FILLS: &[&str] = &["noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill"];

/// What names a shape (`nvSpPr` and its like): its id, name, placeholder,
/// alternative text, links, and media.
fn identity(node: Node, shape: &mut Shape, about: &mut Format) {
    let left = Node { name: node.name, attrs: node.attrs, ..Node::default() };
    for mut part in node.children {
        if part.name == "cNvPr" {
            shape.id = part.number("id");
            shape.name = part.attr("name").unwrap_or_default();
            shape.hidden = part.flag("hidden").unwrap_or(false);
        }
        for child in std::mem::take(&mut part.children) {
            match child.name.as_str() {
                "hlinkClick" | "hlinkHover" => {
                    let name = if child.name == "hlinkClick" { "link" } else { "hoverLink" };
                    about.extend(link(child).map(|to| (name.into(), to)));
                }
                "ph" if shape.placeholder.is_none() => {
                    let mut ph = child;
                    let index = ph.number("idx");
                    shape.placeholder = Some(Placeholder {
                        kind: ph.attr("type").unwrap_or_else(|| "obj".to_owned()),
                        index: index.unwrap_or(0),
                        explicit_index: index.is_some(),
                    });
                    node::rest(about, "placeholder", ph);
                }
                // Media hangs off a shape's `nvPr`; PowerPoint uses pictures,
                // but the schema allows it on any shape.
                "videoFile" | "audioFile" | "wavAudioFile" | "audioCd" | "quickTimeFile" | "media" => {
                    shape.media = true;
                    media(child, about);
                }
                // Which shape a connector holds on to, and where.
                "stCxn" | "endCxn" => {
                    let mut end = child;
                    let name = if end.name == "stCxn" { "startsAt" } else { "endsAt" };
                    let shape = end.number("id").map(|id| Reference::Shape(id).written());
                    let site = end.attr("idx").map(|site| format!("site {site}"));
                    let at: Vec<String> = shape.into_iter().chain(site).collect();
                    about.insert(name.into(), at.join(", "));
                    node::rest(about, name, end);
                }
                _ => part.children.push(child),
            }
        }
        node::rest(about, "", part);
    }
    node::rest(about, "", left);
}

/// A video or sound: the file, or its address. PowerPoint names an embedded
/// one twice, for older and for newer versions (unverified; TODO.md).
fn media(mut node: Node, about: &mut Format) {
    for id in ["embed", "link"] {
        let Some((rid, target)) = node.target(id) else { continue };
        let file = target.map_or(rid, |t| t.to_string());
        if about.get("media") != Some(&file) {
            let name = if about.contains_key("media") { "media.other" } else { "media" };
            about.insert(name.into(), file);
        }
    }
    node::rest(about, "media", node);
}

/// Where a link leads, and what else it says: an address, a slide of the
/// deck, or an action such as `ppaction://hlinkshowjump?jump=nextslide`
/// (unverified; TODO.md).
fn link(mut node: Node) -> Option<String> {
    let mut parts = Vec::new();
    match node.target("id") {
        Some((_, Some(target))) => {
            // The action of a link to a slide says that it is one.
            if matches!(target, Target::Slide(_)) {
                node.attrs.retain(|a| a.name != "action" || a.value != "ppaction://hlinksldjump");
            }
            parts.push(target.to_string());
        }
        Some((rid, None)) if !rid.is_empty() => parts.push(rid),
        _ => parts.extend(node.attr("action").filter(|a| !a.is_empty())),
    }
    let mut more = Format::new();
    node::rest(&mut more, "", node);
    parts.extend(more.into_iter().map(|(name, value)| format!("{name}={value}")));
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Takes a position (`a:xfrm` in shape properties, `p:xfrm` on a graphic
/// frame).
fn geometry(node: &mut Node) -> Geometry {
    let mut g = Geometry {
        rotation: node.number("rot").unwrap_or(0),
        flip_h: node.flag("flipH").unwrap_or(false),
        flip_v: node.flag("flipV").unwrap_or(false),
        ..Geometry::default()
    };
    let mut pair = |name: &str, first: &str, second: &str| {
        let mut child = node.child(name)?;
        let read =
            (child.number("x").or_else(|| child.number(first)), child.number("y").or_else(|| child.number(second)));
        node.put(child);
        Some((read.0.unwrap_or(0), read.1.unwrap_or(0)))
    };
    (g.x, g.y) = pair("off", "x", "y").unwrap_or_default();
    (g.cx, g.cy) = pair("ext", "cx", "cy").unwrap_or_default();
    let (offset, extent) = (pair("chOff", "x", "y"), pair("chExt", "cx", "cy"));
    if offset.is_some() || extent.is_some() {
        let ((x, y), (cx, cy)) = (offset.unwrap_or_default(), extent.unwrap_or_default());
        g.child = Some((x, y, cx, cy));
    }
    g
}

/// A line (`a:ln`, a cell's `a:lnL`).
fn line(node: &Node) -> Line {
    let counting = node.attrs.iter().filter(|a| node::attribute_counts(&node.name, &a.name));
    let mut line =
        Line { attributes: counting.map(|a| (a.name.clone(), a.value.clone())).collect(), ..Line::default() };
    for child in node.children.iter().filter(|c| node::counts(&node.name, &c.name)) {
        let own = Line::PARTS.iter().position(|names| names.contains(&child.name.as_str()));
        line.parts.entry(own.unwrap_or(Line::PARTS.len() - 1)).or_default().push_str(&child.describe());
    }
    for part in line.parts.values_mut() {
        *part = settled(std::mem::take(part));
    }
    line
}

/// Takes the references of a shape style (`p:style`).
fn shape_style(node: &mut Node) -> ShapeStyle {
    let mut line_index = None;
    let mut slot = |name: &str| {
        let own = node.child(name)?;
        if name == "lnRef" {
            line_index = own.attrs.iter().find(|a| a.name == "idx").and_then(|a| a.value.parse().ok());
        }
        let nothing = own.attrs.iter().any(|a| a.name == "idx" && a.value == "0");
        (!nothing).then(|| own.describe())
    };
    let (line, fill, effect, font) = (slot("lnRef"), slot("fillRef"), slot("effectRef"), slot("fontRef"));
    ShapeStyle { line_index: line_index.filter(|_| line.is_some()), line, fill, effect, font }
}

/// Takes the guides that adjust a preset (`a:avLst`), by their names.
fn adjustments(node: &mut Node, path: &str, into: &mut Format) {
    for mut guide in node.child("avLst").into_iter().flat_map(|l| l.children) {
        let (Some(name), Some(formula)) = (guide.attr("name"), guide.attr("fmla")) else { continue };
        let value = formula.strip_prefix("val ").unwrap_or(&formula).to_owned();
        into.insert(format!("{path}.{name}").into(), value);
    }
}

/// The box around a text (`a:bodyPr`).
fn text_box(mut node: Node) -> Format {
    let mut format = Format::new();
    if let Some(fit) = node.one_of(&["noAutofit", "normAutofit", "spAutoFit"]) {
        let how = match fit.name.as_str() {
            "noAutofit" => "none",
            "normAutofit" => "shrinkText",
            _ => "resizeShape",
        };
        format.insert("autofit".into(), how.to_owned());
        node.put(fit);
    }
    if let Some(mut warp) = node.child("prstTxWarp") {
        // `textNoShape` for text that is not bent, whatever the layout says.
        format.extend(warp.attr("prst").map(|w| ("warp".into(), w)));
        adjustments(&mut warp, "warp", &mut format);
        node.put(warp);
    }
    node::rest(&mut format, "", node);
    format
}

/// What `a:tcPr` says when it leaves something out.
const CELL_DEFAULTS: [(&str, &str); 8] = [
    ("marginLeft", "91440"),
    ("marginRight", "91440"),
    ("marginTop", "45720"),
    ("marginBottom", "45720"),
    ("direction", "horz"),
    ("anchor", "t"),
    ("anchorCtr", "0"),
    ("horzOverflow", "clip"),
];

/// The parts that change the theme for a page or a chart, each once.
fn theme_overrides(rels: &Relationships) -> impl Iterator<Item = &str> {
    let mut seen = HashSet::new();
    let of_theme = rels.iter().filter(|r| r.kind == "themeOverride" && !r.external);
    of_theme.map(|r| r.target.as_str()).filter(move |part| seen.insert(*part))
}

/// Whether the borders of a table's style say nothing of their ends, their
/// dashes, and the like. One taken from the theme may.
fn plain_borders(style: &Node) -> bool {
    if style.name == "lnRef" {
        return false;
    }
    let mut plain = true;
    if style.name == "ln" {
        let mut own = line(style);
        own.parts.remove(&0);
        own.attributes.remove("w");
        own.leave_out_defaults();
        plain = own == Line::default();
    }
    plain && style.children.iter().all(plain_borders)
}

/// Takes a cell's borders, margins, anchoring, and text direction. One that
/// is written as it would be anyway is left out (borders and the default
/// margins are unverified; TODO.md): a border's own defaults only where the
/// table's style has `plain` ones, which it would take otherwise.
fn cell_look(node: &mut Node, plain: bool, look: &mut Format) {
    for (name, key) in [
        ("lnL", "borderLeft"),
        ("lnR", "borderRight"),
        ("lnT", "borderTop"),
        ("lnB", "borderBottom"),
        ("lnTlToBr", "borderDiagonalDown"),
        ("lnBlToTr", "borderDiagonalUp"),
    ] {
        if let Some(border) = node.child(name) {
            let mut border = line(&border);
            if plain {
                let hidden = border.is_none();
                border.leave_out_defaults();
                // No border is something to say: the style may have one.
                if hidden {
                    border.parts.insert(0, NO_FILL.to_owned());
                }
            }
            look.insert(key.into(), border.to_string());
        }
    }
    for (name, key) in [
        ("marL", "marginLeft"),
        ("marR", "marginRight"),
        ("marT", "marginTop"),
        ("marB", "marginBottom"),
        ("vert", "direction"),
        ("anchor", "anchor"),
        ("anchorCtr", "anchorCtr"),
        ("horzOverflow", "horzOverflow"),
    ] {
        if let Some(value) = node.attr(name)
            && !CELL_DEFAULTS.contains(&(key, value.as_str()))
        {
            look.insert(key.into(), value);
        }
    }
}

/// The space before or after a paragraph. None is none in percent as in
/// points.
fn spacing(node: &Node) -> String {
    let nothing = |c: &Node| c.attrs.iter().all(|a| a.name == "val" && a.value == "0");
    let nothing = !node.children.is_empty() && node.children.iter().all(nothing);
    if nothing { NO_SPACE.to_owned() } else { node.describe_inside() }
}

/// Paragraph properties (`a:pPr`, a level of a list style) and the run
/// properties they hold.
fn paragraph_format(mut node: Node) -> LevelStyle {
    let mut style = LevelStyle::default();
    let format = &mut style.paragraph;
    for (name, key) in [("algn", "align"), ("marL", "marginLeft"), ("indent", "indent"), ("rtl", "rtl")] {
        format.extend(node.attr(name).map(|v| (key.into(), v)));
    }
    for mut child in std::mem::take(&mut node.children) {
        let (key, value) = match child.name.as_str() {
            "defRPr" => {
                style.run = run_format(child);
                continue;
            }
            "lnSpc" => ("lineSpacing", child.describe_inside()),
            "spcBef" => ("spaceBefore", spacing(&child)),
            "spcAft" => ("spaceAfter", spacing(&child)),
            "buClr" => ("bulletColor", child.describe_inside()),
            "buClrTx" => ("bulletColor", "text".to_owned()),
            "buSzTx" => ("bulletSize", "text".to_owned()),
            // In thousandths of a percent, and hundredths of a point.
            "buSzPct" | "buSzPts" => {
                let (scale, unit) = if child.name == "buSzPct" { (1000.0, "%") } else { (100.0, "pt") };
                let written = child.attr("val").unwrap_or_default();
                let size = written.parse::<u32>().map(|n| format!("{}{unit}", f64::from(n) / scale));
                ("bulletSize", size.unwrap_or(written))
            }
            "buFontTx" => ("bulletFont", "text".to_owned()),
            "buFont" => {
                format.extend(child.attr("typeface").map(|face| ("bulletFont".into(), face)));
                node.put(child);
                continue;
            }
            // A bullet as compared: `none`, `char:•`, `number:arabicPeriod`,
            // or `picture`.
            "buNone" => ("bullet", "none".to_owned()),
            "buChar" => ("bullet", format!("char:{}", child.attr("char").unwrap_or_default())),
            "buAutoNum" => {
                format.extend(child.attr("startAt").map(|n| ("bulletStart".into(), n)));
                ("bullet", format!("number:{}", child.attr("type").unwrap_or_default()))
            }
            "buBlip" => {
                format.insert("bulletPicture".into(), settled(child.describe_inside()));
                ("bullet", "picture".to_owned())
            }
            _ => {
                node.children.push(child);
                continue;
            }
        };
        format.insert(key.into(), value);
    }
    node::rest(format, "", node);
    style
}

/// Run properties (`a:rPr`, `a:defRPr`): what is written, by name.
fn run_format(mut node: Node) -> Format {
    let mut format = Format::new();
    for (name, key) in [
        ("b", "bold"),
        ("i", "italic"),
        ("u", "underline"),
        ("strike", "strike"),
        ("baseline", "baseline"),
        ("cap", "caps"),
        ("spc", "spacing"),
    ] {
        format.extend(node.attr(name).map(|v| (key.into(), v)));
    }
    // `sz` is in hundredths of a point.
    if let Some(sz) = node.number::<u32>("sz") {
        format.insert("size".into(), format!("{}pt", f64::from(sz) / 100.0));
    }
    for mut child in std::mem::take(&mut node.children) {
        match child.name.as_str() {
            "highlight" => {
                format.insert("highlight".into(), child.describe());
            }
            "latin" | "ea" | "cs" => {
                let key = match child.name.as_str() {
                    "latin" => "font",
                    "ea" => "fontEastAsian",
                    _ => "fontComplex",
                };
                format.extend(child.attr("typeface").map(|face| (key.into(), face)));
                node.put(child);
            }
            "hlinkClick" => format.extend(link(child).map(|to| ("link".into(), to))),
            "hlinkMouseOver" => format.extend(link(child).map(|to| ("hoverLink".into(), to))),
            name if FILLS.contains(&name) => {
                format.insert("color".into(), settled(child.describe()));
            }
            _ => node.children.push(child),
        }
    }
    node::rest(&mut format, "", node);
    format
}

/// The text inside an element, whatever lies between.
fn collect_text(node: &Node, out: &mut String) {
    if node.name == "t" {
        out.push_str(&node.text);
    }
    for child in &node.children {
        collect_text(child, out);
    }
}

/// What a comment or a reply says: its paragraphs, or a legacy comment's
/// one text.
fn comment_text(node: &mut Node) -> String {
    let Some(body) = node.children.iter().find(|c| c.name == "txBody") else {
        return node.child("text").map(|t| t.text).unwrap_or_default();
    };
    let paragraph = |p: &Node| {
        let mut out = String::new();
        for piece in &p.children {
            if piece.name == "br" { out.push('\n') } else { collect_text(piece, &mut out) }
        }
        out
    };
    let paragraphs: Vec<String> = body.children.iter().filter(|c| c.name == "p").map(paragraph).collect();
    paragraphs.join("\n")
}

/// Takes a modern comment's `status`: `active` where it is left out.
/// `closed`, which the format also allows, reads as resolved, and a resolved
/// one says so again as 100% `complete` (both unverified; TODO.md).
fn take_resolved(node: &mut Node) -> bool {
    let known = |a: &Attribute| a.name == "status" && matches!(a.value.as_str(), "active" | "resolved" | "closed");
    let Some(at) = node.attrs.iter().position(known) else { return false };
    let resolved = node.attrs.remove(at).value != "active";
    node.attrs.retain(|a| !(resolved && a.name == "complete" && a.value == "100000"));
    resolved
}
