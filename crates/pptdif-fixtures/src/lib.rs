//! Synthetic presentations for pptdif tests, assembled from hand-written
//! XML parts. A deck has one master and the layouts its slides name; each
//! slide's shape tree is given as XML, so tests control exactly what the
//! reader sees, including shapes writer libraries never produce.
//!
//! The parts are the minimum the reader needs, not what PowerPoint needs to
//! open the file: PowerPoint-saved fixtures live in `fixtures/powerpoint/`.

// Fixture XML is built for clarity, not speed.
#![allow(clippy::format_collect)]

use std::fmt::Write as _;
use std::io::{Cursor, Read as _, Write as _};

use zip::write::SimpleFileOptions;

mod charts;
mod everything;
mod smartart;

pub use charts::{charts, newer_chart_frame};
pub use everything::everything;
pub use smartart::smartart;

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
const CT: &str = "application/vnd.openxmlformats-officedocument.presentationml";
pub const PRESENTATION_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
pub const MACRO_PRESENTATION_TYPE: &str = "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml";

/// The namespace declarations a slide's shape XML may use (`p:`, `a:`, `r:`).
pub const NAMESPACES: &str = concat!(
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" "#,
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#
);

#[derive(Debug, Clone, Default)]
pub struct RawSlide {
    layout: usize,
    shapes: String,
    hidden: bool,
    notes: Option<String>,
    comments: usize,
    replies: usize,
    /// XML before the shapes (`p:bg`) and after them (`p:clrMapOvr`,
    /// `p:transition`, `p:timing`).
    background: String,
    settings: String,
    /// Extra parts this slide refers to: relationship id, kind, part name
    /// under `ppt/`, and bytes.
    parts: Vec<(String, &'static str, String, Vec<u8>)>,
    /// External relationships: id, kind, and address.
    externals: Vec<(String, &'static str, String)>,
}

impl RawSlide {
    /// A slide on layout `layout` (an index into [`RawDeck::layouts`])
    /// whose `spTree` holds `shapes_xml`.
    pub fn new(layout: usize, shapes_xml: &str) -> Self {
        Self { layout, shapes: shapes_xml.to_owned(), ..Self::default() }
    }

    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    #[must_use]
    pub fn notes(mut self, text: &str) -> Self {
        self.notes = Some(text.to_owned());
        self
    }

    /// Legacy comments, each with invented text.
    #[must_use]
    pub fn comments(mut self, n: usize) -> Self {
        self.comments = n;
        self
    }

    /// Legacy replies to the first comment: `cm` entries of their own whose
    /// `p15:threadingInfo` names it as `parentCm`.
    #[must_use]
    pub fn replies(mut self, n: usize) -> Self {
        self.replies = n;
        self
    }

    /// A part this slide refers to by `rid`, such as an image
    /// (`"image"`, `"media/image1.png"`) or a chart (`"chart"`,
    /// `"charts/chart1.xml"`); `name` is under `ppt/`.
    #[must_use]
    pub fn part(mut self, rid: &str, kind: &'static str, name: &str, bytes: &[u8]) -> Self {
        self.parts.push((rid.to_owned(), kind, name.to_owned(), bytes.to_vec()));
        self
    }

    /// A relationship to something outside the package (a linked image).
    #[must_use]
    pub fn external(mut self, rid: &str, kind: &'static str, target: &str) -> Self {
        self.externals.push((rid.to_owned(), kind, target.to_owned()));
        self
    }

    /// A background (`p:bg`).
    #[must_use]
    pub fn background(mut self, xml: &str) -> Self {
        xml.clone_into(&mut self.background);
        self
    }

    /// XML after the slide's shapes: `p:clrMapOvr`, `p:transition`, `p:timing`.
    #[must_use]
    pub fn settings(mut self, xml: &str) -> Self {
        self.settings.push_str(xml);
        self
    }

    /// An entrance on click for the shape with this id.
    #[must_use]
    pub fn animated(self, shape: u32) -> Self {
        self.settings(&fade_in(shape))
    }
}

/// Turns the text of a written part into what the deck is to hold.
pub type Edit = fn(&str) -> String;

/// A presentation built part by part.
#[derive(Debug, Clone)]
pub struct RawDeck {
    layouts: Vec<String>,
    slides: Vec<RawSlide>,
    /// Section names and the 0-based indices of their slides.
    sections: Vec<(String, Vec<usize>)>,
    main_type: &'static str,
    presentation_extra: String,
    /// Extra `sldIdLst` entries and presentation relationships.
    slide_entries: String,
    presentation_rels: Vec<(&'static str, String)>,
    /// Extra text parts, by member name.
    extra_parts: Vec<(String, String)>,
    /// What to make of parts once they are written, by member name.
    edits: Vec<(String, Edit)>,
    /// Shape XML in each layout's `spTree`, by layout index.
    layout_shapes: Vec<String>,
    /// The master's `spTree` shapes and its `p:txStyles` content.
    master_shapes: String,
    master_styles: String,
    /// The theme's `a:themeElements` content and name.
    theme: String,
    theme_name: String,
    /// More masters: the names of their themes and of their layouts.
    more_masters: Vec<(String, Vec<String>)>,
    masters_reversed: bool,
}

impl Default for RawDeck {
    fn default() -> Self {
        Self::new()
    }
}

impl RawDeck {
    /// A deck with the layouts "Title Slide" and "Title and Content".
    pub fn new() -> Self {
        Self {
            layouts: vec!["Title Slide".to_owned(), "Title and Content".to_owned()],
            slides: Vec::new(),
            sections: Vec::new(),
            main_type: PRESENTATION_TYPE,
            presentation_extra: String::new(),
            slide_entries: String::new(),
            presentation_rels: Vec::new(),
            extra_parts: Vec::new(),
            edits: Vec::new(),
            layout_shapes: vec![String::new(), String::new()],
            master_shapes: String::new(),
            master_styles: String::new(),
            theme: String::new(),
            theme_name: "Synthetic".to_owned(),
            more_masters: Vec::new(),
            masters_reversed: false,
        }
    }

    #[must_use]
    pub fn slide(mut self, slide: RawSlide) -> Self {
        self.slides.push(slide);
        self
    }

    /// A section holding the slides at the given 0-based indices.
    #[must_use]
    pub fn section(mut self, name: &str, slides: &[usize]) -> Self {
        self.sections.push((name.to_owned(), slides.to_vec()));
        self
    }

    /// The content type of the main part.
    #[must_use]
    pub fn main_type(mut self, content_type: &'static str) -> Self {
        self.main_type = content_type;
        self
    }

    /// Raw XML placed after the slide size in `presentation.xml`.
    #[must_use]
    pub fn presentation_xml(mut self, xml: &str) -> Self {
        self.presentation_extra.push_str(xml);
        self
    }

    /// Raw XML appended to `sldIdLst`, for entries the builder would not
    /// write (a part listed twice, an entry naming another kind of part).
    #[must_use]
    pub fn slide_entry_xml(mut self, xml: &str) -> Self {
        self.slide_entries.push_str(xml);
        self
    }

    /// A relationship from `presentation.xml`, numbered `rIdP1`, `rIdP2`, ...
    #[must_use]
    pub fn presentation_rel(mut self, kind: &'static str, target: &str) -> Self {
        self.presentation_rels.push((kind, target.to_owned()));
        self
    }

    /// A text part at `name` (a member name), such as
    /// `ppt/commentAuthors.xml`; pair it with [`Self::presentation_rel`].
    #[must_use]
    pub fn text_part(mut self, name: &str, xml: &str) -> Self {
        self.extra_parts.push((name.to_owned(), xml.to_owned()));
        self
    }

    /// Has the text of the member `name` go through `edit` before it is
    /// packed, for parts the builder would not write (damaged ones).
    #[must_use]
    pub fn edit_part(mut self, name: &str, edit: Edit) -> Self {
        self.edits.push((name.to_owned(), edit));
        self
    }

    /// The layouts' names, replacing the two defaults; slides name layouts
    /// by index into this list.
    #[must_use]
    pub fn layout_names(mut self, names: &[&str]) -> Self {
        self.layouts = names.iter().map(|n| (*n).to_owned()).collect();
        self.layout_shapes = vec![String::new(); names.len()];
        self
    }

    /// Shapes (placeholders, usually) in the layout at `index`.
    #[must_use]
    pub fn layout_shapes(mut self, index: usize, shapes_xml: &str) -> Self {
        shapes_xml.clone_into(&mut self.layout_shapes[index]);
        self
    }

    /// The master's shapes and its text styles (the content of
    /// `p:txStyles`: `p:titleStyle`, `p:bodyStyle`, `p:otherStyle`).
    #[must_use]
    pub fn master(mut self, shapes_xml: &str, styles_xml: &str) -> Self {
        shapes_xml.clone_into(&mut self.master_shapes);
        styles_xml.clone_into(&mut self.master_styles);
        self
    }

    /// Another master like the first, with a theme and layouts of its own.
    /// Slides name its layouts by index after those of the masters before it.
    #[must_use]
    pub fn another_master(mut self, theme: &str, layouts: &[&str]) -> Self {
        self.more_masters.push((theme.to_owned(), layouts.iter().map(|n| (*n).to_owned()).collect()));
        self
    }

    /// The deck lists its last master first.
    #[must_use]
    pub fn masters_reversed(mut self) -> Self {
        self.masters_reversed = true;
        self
    }

    /// The theme's name and the content of its `a:themeElements`.
    #[must_use]
    pub fn theme(mut self, name: &str, elements_xml: &str) -> Self {
        name.clone_into(&mut self.theme_name);
        elements_xml.clone_into(&mut self.theme);
        self
    }

    /// The `sldId` id of the slide at a 0-based index.
    pub fn slide_id(index: usize) -> usize {
        256 + index
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut parts: Vec<(String, String)> = self.extra_parts.clone();
        let mut binary: Vec<(String, Vec<u8>)> = Vec::new();
        let mut overrides = format!(r#"<Override PartName="/ppt/presentation.xml" ContentType="{}"/>"#, self.main_type);
        let mut add_override = |part: &str, kind: &str| {
            let _ = write!(overrides, r#"<Override PartName="/{part}" ContentType="{CT}.{kind}+xml"/>"#);
        };

        parts.push(("_rels/.rels".to_owned(), rels(&[("rId1", "officeDocument", "ppt/presentation.xml")])));

        // presentation.xml and its relationships.
        let mut pres_rels = Vec::new();
        let mut master_ids: Vec<String> = Vec::new();
        for n in 1..=self.more_masters.len() + 1 {
            let rid = if n == 1 { "rId1".to_owned() } else { format!("rIdM{n}") };
            master_ids.push(format!(r#"<p:sldMasterId id="{}" r:id="{rid}"/>"#, 2_147_483_548 + 100 * n));
            pres_rels.push((rid, "slideMaster", format!("slideMasters/slideMaster{n}.xml")));
        }
        if self.masters_reversed {
            master_ids.reverse();
        }
        let master_ids = master_ids.concat();
        let mut slide_ids = String::new();
        for (i, _) in self.slides.iter().enumerate() {
            let rid = format!("rId{}", i + 2);
            let _ = write!(slide_ids, r#"<p:sldId id="{}" r:id="{rid}"/>"#, Self::slide_id(i));
            pres_rels.push((rid, "slide", format!("slides/slide{}.xml", i + 1)));
        }
        slide_ids.push_str(&self.slide_entries);
        for (k, (kind, target)) in self.presentation_rels.iter().enumerate() {
            pres_rels.push((format!("rIdP{}", k + 1), kind, target.clone()));
        }
        let sections = if self.sections.is_empty() {
            String::new()
        } else {
            let mut xml = format!(
                r#"<p:extLst><p:ext uri="{{521415D9-36F7-43E2-AB2F-B90AF26B5E84}}"><p14:sectionLst xmlns:p14="{P14}">"#
            );
            for (n, (name, slides)) in self.sections.iter().enumerate() {
                let _ = write!(
                    xml,
                    r#"<p14:section name="{}" id="{{00000000-0000-0000-0000-{n:012}}}"><p14:sldIdLst>"#,
                    escape(name)
                );
                for &i in slides {
                    let _ = write!(xml, r#"<p14:sldId id="{}"/>"#, Self::slide_id(i));
                }
                xml.push_str("</p14:sldIdLst></p14:section>");
            }
            xml.push_str("</p14:sectionLst></p:ext></p:extLst>");
            xml
        };
        parts.push((
            "ppt/presentation.xml".to_owned(),
            format!(
                r#"<p:presentation {NAMESPACES}><p:sldMasterIdLst>{master_ids}</p:sldMasterIdLst><p:sldIdLst>{slide_ids}</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/>{}{sections}</p:presentation>"#,
                self.presentation_extra
            ),
        ));
        parts.push(("ppt/_rels/presentation.xml.rels".to_owned(), owned_rels(&pres_rels)));

        // The masters, their themes, and their layouts.
        let first = (&self.theme_name, &self.layouts);
        let masters = std::iter::once(first).chain(self.more_masters.iter().map(|(theme, layouts)| (theme, layouts)));
        let mut layouts_before = 0;
        for (n, (theme_name, layouts)) in (1..).zip(masters) {
            let mut layout_ids = String::new();
            let mut master_rels = vec![("rId1".to_owned(), "theme", format!("../theme/theme{n}.xml"))];
            for (i, name) in layouts.iter().enumerate() {
                let (rid, k) = (format!("rId{}", i + 2), layouts_before + i);
                let _ = write!(layout_ids, r#"<p:sldLayoutId id="{}" r:id="{rid}"/>"#, 2_147_483_549 + 100 * n + i);
                master_rels.push((rid, "slideLayout", format!("../slideLayouts/slideLayout{}.xml", k + 1)));
                let part = format!("ppt/slideLayouts/slideLayout{}.xml", k + 1);
                parts.push((
                    part.clone(),
                    format!(
                        r#"<p:sldLayout {NAMESPACES}><p:cSld name="{}"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:spTree></p:cSld></p:sldLayout>"#,
                        escape(name),
                        self.layout_shapes.get(k).map_or("", String::as_str)
                    ),
                ));
                parts.push((
                    format!("ppt/slideLayouts/_rels/slideLayout{}.xml.rels", k + 1),
                    rels(&[("rId1", "slideMaster", &format!("../slideMasters/slideMaster{n}.xml"))]),
                ));
                add_override(&part, "slideLayout");
            }
            layouts_before += layouts.len();
            let part = format!("ppt/slideMasters/slideMaster{n}.xml");
            parts.push((
                part.clone(),
                format!(
                    r#"<p:sldMaster {NAMESPACES}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:spTree></p:cSld><p:sldLayoutIdLst>{layout_ids}</p:sldLayoutIdLst><p:txStyles>{}</p:txStyles></p:sldMaster>"#,
                    self.master_shapes, self.master_styles
                ),
            ));
            parts.push((format!("ppt/slideMasters/_rels/slideMaster{n}.xml.rels"), owned_rels(&master_rels)));
            add_override(&part, "slideMaster");
            parts.push((
                format!("ppt/theme/theme{n}.xml"),
                format!(
                    r#"<a:theme xmlns:a="{A}" name="{}"><a:themeElements>{}</a:themeElements></a:theme>"#,
                    escape(theme_name),
                    self.theme
                ),
            ));
        }

        // Slides, with their notes and comments.
        for (i, slide) in self.slides.iter().enumerate() {
            let n = i + 1;
            let part = format!("ppt/slides/slide{n}.xml");
            let show = if slide.hidden { r#" show="0""# } else { "" };
            parts.push((
                part.clone(),
                format!(
                    r#"<p:sld {NAMESPACES}{show}><p:cSld>{}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:spTree></p:cSld>{}</p:sld>"#,
                    slide.background, slide.shapes, slide.settings
                ),
            ));
            add_override(&part, "slide");
            let mut slide_rels = vec![(
                "rId1".to_owned(),
                "slideLayout",
                format!("../slideLayouts/slideLayout{}.xml", slide.layout + 1),
            )];
            if let Some(text) = &slide.notes {
                let notes = format!("ppt/notesSlides/notesSlide{n}.xml");
                parts.push((
                    notes.clone(),
                    format!(
                        r#"<p:notes {NAMESPACES}><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="2" name="Notes Placeholder 1"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#,
                        escape(text)
                    ),
                ));
                add_override(&notes, "notesSlide");
                slide_rels.push(("rId2".to_owned(), "notesSlide", format!("../notesSlides/notesSlide{n}.xml")));
            }
            if slide.comments + slide.replies > 0 {
                let comments = format!("ppt/comments/comment{n}.xml");
                let mut xml = format!("<p:cmLst {NAMESPACES}>");
                for k in 0..slide.comments {
                    let _ = write!(
                        xml,
                        r#"<p:cm authorId="0" idx="{}"><p:pos x="10" y="10"/><p:text>Comment {k}</p:text></p:cm>"#,
                        k + 1
                    );
                }
                for k in 0..slide.replies {
                    let _ = write!(
                        xml,
                        r#"<p:cm authorId="0" idx="{}"><p:pos x="10" y="10"/><p:text>Reply {k}</p:text><p:extLst><p:ext uri="{{C676402C-5697-4E1C-873F-D02D1690AC5C}}"><p15:threadingInfo xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" timeZoneBias="0"><p15:parentCm authorId="0" idx="1"/></p15:threadingInfo></p:ext></p:extLst></p:cm>"#,
                        slide.comments + k + 1
                    );
                }
                xml.push_str("</p:cmLst>");
                parts.push((comments.clone(), xml));
                add_override(&comments, "comments");
                slide_rels.push(("rId3".to_owned(), "comments", format!("../comments/comment{n}.xml")));
            }
            for (rid, kind, name, bytes) in &slide.parts {
                slide_rels.push((rid.clone(), kind, format!("../{name}")));
                // Another slide of the deck, which a link leads to.
                if *kind == "slide" {
                    continue;
                }
                // Slides may share a part (an image); it is written once.
                let member = format!("ppt/{name}");
                if !binary.iter().any(|(n, _)| *n == member) {
                    binary.push((member, bytes.clone()));
                }
            }
            let mut rels_xml = owned_rels(&slide_rels);
            for (rid, kind, target) in &slide.externals {
                let entry = format!(
                    r#"<Relationship Id="{rid}" Type="{REL}/{kind}" Target="{}" TargetMode="External"/>"#,
                    escape(target)
                );
                rels_xml = rels_xml.replace("</Relationships>", &format!("{entry}</Relationships>"));
            }
            parts.push((format!("ppt/slides/_rels/slide{n}.xml.rels"), rels_xml));
        }

        let content_types = format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>"#
        );
        parts.insert(0, ("[Content_Types].xml".to_owned(), content_types));
        let mut members: Vec<(String, Vec<u8>)> = parts.into_iter().map(|(n, t)| (n, t.into_bytes())).collect();
        members.append(&mut binary);
        for (name, edit) in &self.edits {
            let member = members.iter_mut().find(|(n, _)| n == name);
            let (_, bytes) = member.unwrap_or_else(|| panic!("the deck has no part {name}"));
            *bytes = edit(std::str::from_utf8(bytes).expect("an XML part")).into_bytes();
        }
        zip_members(&members)
    }
}

fn rels(entries: &[(&str, &str, &str)]) -> String {
    let owned: Vec<(String, &str, String)> =
        entries.iter().map(|(id, kind, target)| ((*id).to_owned(), *kind, (*target).to_owned())).collect();
    owned_rels(&owned)
}

fn owned_rels(entries: &[(String, &str, String)]) -> String {
    let mut xml = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#.to_owned();
    for (id, kind, target) in entries {
        let _ = write!(xml, r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"/>"#);
    }
    xml.push_str("</Relationships>");
    xml
}

/// The archive with the member `from` renamed to `to`, a name as long. Writers
/// refuse a name twice, so this is how a deck gets two members of one name.
#[must_use]
pub fn renamed_member(mut archive: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let places: Vec<usize> =
        archive.windows(from.len()).enumerate().filter(|(_, w)| *w == from.as_bytes()).map(|(i, _)| i).collect();
    // Its own header and its entry in the archive's directory.
    assert_eq!(places.len(), 2, "{from} is one member");
    for at in places {
        archive[at..at + to.len()].copy_from_slice(to.as_bytes());
    }
    archive
}

/// The members of an archive, by name, in its order.
pub fn members(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).expect("a fixture is an archive");
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).expect("a fixture is whole");
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).expect("a fixture is whole");
        out.push((member.name().unwrap().into_owned(), bytes));
    }
    out
}

/// An archive of these members, stored as they are: packing costs a test
/// that writes thousands more than reading does.
pub fn stored(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    zip_with(members, zip::CompressionMethod::Stored)
}

fn zip_members(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    zip_with(members, zip::CompressionMethod::Deflated)
}

fn zip_with(members: &[(String, Vec<u8>)], method: zip::CompressionMethod) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(method);
    for (name, bytes) in members {
        zip.start_file(name.as_str(), options).expect("writing to memory cannot fail");
        zip.write_all(bytes).expect("writing to memory cannot fail");
    }
    zip.finish().expect("writing to memory cannot fail").into_inner()
}

/// Escapes text for an XML attribute or element.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A shape with text, optionally a placeholder (`type`, `idx`).
pub fn text_shape(id: u32, name: &str, placeholder: Option<(&str, u32)>, text: &str) -> String {
    let ph = placeholder.map_or(String::new(), |(kind, idx)| format!(r#"<p:ph type="{kind}" idx="{idx}"/>"#));
    // A placeholder takes its geometry from the layout; a plain box writes
    // its own, as PowerPoint does.
    let geometry = if placeholder.is_some() { "" } else { r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"# };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{geometry}</p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        escape(name),
        escape(text)
    )
}

/// A picture shape whose image is relationship `rIdImg` (add the image
/// with [`RawSlide::part`] when it matters).
pub fn picture(id: u32, name: &str) -> String {
    picture_of(id, name, "rIdImg")
}

/// A picture shape whose image is relationship `rid`.
pub fn picture_of(id: u32, name: &str, rid: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="{}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        escape(name)
    )
}

/// A text box at `(x, y)` sized `(cx, cy)` in EMU, with `spPr_extra`
/// (fill, line) after its geometry.
#[allow(clippy::similar_names)]
pub fn placed_box(id: u32, name: &str, text: &str, (x, y, cx, cy): (i64, i64, i64, i64), sp_pr_extra: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{sp_pr_extra}</p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        escape(name),
        escape(text)
    )
}

/// A table frame whose rows are given cell by cell.
pub fn table(id: u32, name: &str, rows: &[&[&str]]) -> String {
    let columns = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let grid: String = (0..columns).map(|_| r#"<a:gridCol w="914400"/>"#).collect();
    let body: String = rows
        .iter()
        .map(|r| {
            let cells: String = r
                .iter()
                .map(|c| {
                    format!(
                        "<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>",
                        escape(c)
                    )
                })
                .collect();
            format!(r#"<a:tr h="370840">{cells}</a:tr>"#)
        })
        .collect();
    frame(id, name, uri::TABLE, &format!("<a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl>"))
}

/// A chart frame whose chart part is relationship `rid`.
pub fn chart_frame(id: u32, name: &str, rid: &str) -> String {
    frame(
        id,
        name,
        uri::CHART,
        &format!(r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{rid}"/>"#),
    )
}

/// A chart part: one bar chart with these series of `(name, values)` over
/// `categories`.
pub fn chart_part(categories: &[&str], series: &[(&str, &[f64])]) -> String {
    let points = |values: &mut dyn Iterator<Item = String>| -> String {
        values.enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect()
    };
    let cats = points(&mut categories.iter().map(|c| escape(c)));
    let body: String = series
        .iter()
        .enumerate()
        .map(|(k, (name, values))| {
            let vals = points(&mut values.iter().map(f64::to_string));
            format!(
                r#"<c:ser><c:idx val="{k}"/><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache>{cats}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>{vals}</c:numCache></c:numRef></c:val></c:ser>"#,
                escape(name)
            )
        })
        .collect();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart>{body}</c:barChart></c:plotArea></c:chart></c:chartSpace>"#
    )
}

/// A graphic frame whose `graphicData` has the given URI.
pub fn frame(id: u32, name: &str, uri: &str, inner: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="{uri}">{inner}</a:graphicData></a:graphic></p:graphicFrame>"#,
        escape(name)
    )
}

/// A group shape holding `members_xml`.
pub fn group(id: u32, name: &str, members_xml: &str) -> String {
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{members_xml}</p:grpSp>"#,
        escape(name)
    )
}

/// A text shape with one paragraph per entry. An entry starting with `<`
/// is raw run XML (a field, a line break); any other is one plain run.
pub fn paragraphs_shape(id: u32, name: &str, placeholder: Option<(&str, u32)>, paragraphs: &[&str]) -> String {
    let ph = placeholder.map_or(String::new(), |(kind, idx)| format!(r#"<p:ph type="{kind}" idx="{idx}"/>"#));
    let geometry = if placeholder.is_some() { "" } else { r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"# };
    let body: String = paragraphs
        .iter()
        .map(|p| {
            if p.starts_with('<') {
                format!("<a:p>{p}</a:p>")
            } else {
                format!("<a:p><a:r><a:t>{}</a:t></a:r></a:p>", escape(p))
            }
        })
        .collect();
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{geometry}</p:spPr><p:txBody><a:bodyPr/>{body}</p:txBody></p:sp>"#,
        escape(name)
    )
}

/// A content slide: a title and a body placeholder with these bullets,
/// each plain text (escaped). No bullets is one empty paragraph, as
/// PowerPoint writes an empty placeholder.
pub fn content_slide(title: &str, bullets: &[&str]) -> RawSlide {
    let runs: Vec<String> = if bullets.is_empty() {
        vec!["<a:endParaRPr/>".to_owned()]
    } else {
        bullets.iter().map(|b| format!("<a:r><a:t>{}</a:t></a:r>", escape(b))).collect()
    };
    let runs: Vec<&str> = runs.iter().map(String::as_str).collect();
    RawSlide::new(
        1,
        &[
            text_shape(2, "Title 1", Some(("title", 0)), title),
            paragraphs_shape(3, "Content Placeholder 2", Some(("body", 1)), &runs),
        ]
        .concat(),
    )
}

/// A slide's `p:timing` as PowerPoint nests it, with one effect: the shape
/// fades in on a click.
pub fn fade_in(shape: u32) -> String {
    let target = format!(r#"<p:tgtEl><p:spTgt spid="{shape}"/></p:tgtEl>"#);
    let effect = format!(
        r#"<p:par><p:cTn id="5" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>{target}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="7" dur="500"/>{target}</p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>"#
    );
    let step = |id: u32, delay: &str, inner: &str| {
        format!(
            r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:par>"#
        )
    };
    let main = step(3, "indefinite", &step(4, "0", &effect));
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{main}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    )
}

/// The URIs PowerPoint writes in `graphicData`.
pub mod uri {
    pub const TABLE: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
    pub const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    pub const NEWER_CHART: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
    pub const DIAGRAM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
    pub const OLE: &str = "http://schemas.openxmlformats.org/presentationml/2006/ole";
}

/// A two-slide deck: a title slide and a content slide.
pub fn basic() -> RawDeck {
    RawDeck::new().slide(RawSlide::new(0, &text_shape(2, "Title 1", Some(("ctrTitle", 0)), "Quarterly review"))).slide(
        RawSlide::new(
            1,
            &[
                text_shape(2, "Title 1", Some(("title", 0)), "Results"),
                text_shape(3, "Content Placeholder 2", Some(("body", 1)), "Revenue grew"),
                picture(4, "Picture 3"),
            ]
            .concat(),
        ),
    )
}

/// A placeholder with geometry (EMU) and no text, as layouts and masters
/// hold them; `list_style` is the content of its `a:lstStyle`.
pub fn placeholder_def(
    id: u32,
    name: &str,
    (kind, idx): (&str, u32),
    (x, y, cx, cy): (i64, i64, i64, i64),
    list_style: &str,
) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvSpPr/><p:nvPr><p:ph type="{kind}" idx="{idx}"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle>{list_style}</a:lstStyle><a:p><a:endParaRPr/></a:p></p:txBody></p:sp>"#,
        escape(name)
    )
}

/// A theme's font scheme with these major and minor Latin typefaces.
pub fn font_scheme(major: &str, minor: &str) -> String {
    format!(
        r#"<a:fontScheme name="Fonts"><a:majorFont><a:latin typeface="{}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="{}"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>"#,
        escape(major),
        escape(minor)
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn decks_are_zip_archives() {
        let bytes = super::basic().to_bytes();
        assert!(bytes.starts_with(b"PK\x03\x04"));
    }
}
