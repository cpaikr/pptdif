//! What each slide shape inherits: the geometry and text formatting in
//! effect once the layout, master, and presentation defaults fill in what
//! the slide leaves out.
//!
//! For a placeholder, properties come first from what the slide writes,
//! then from the layout placeholder it matches, then from the master
//! placeholder of its type, then from the master's text style for that
//! type (`titleStyle` for titles, `bodyStyle` for bodies, `otherStyle` for
//! the rest), then from the presentation's `defaultTextStyle`. A shape
//! that is not a placeholder (a text box) takes the default style after
//! its own list styles. Theme fonts (`+mj-lt`, `+mn-ea`, ...) are named
//! from the master's theme. Checked against PowerPoint's own resolution by
//! `scripts/format_parity.py`.

use std::collections::HashMap;
use std::sync::Arc;

use crate::Error;
use crate::model::{Format, Levels, MasterDef, Paragraph, Presentation, Shape, ShapeKind, Template, Theme};
use crate::reader::Budget;

/// The master's text style a placeholder of `kind` draws on.
fn master_style<'a>(master: &'a MasterDef, kind: Option<&str>) -> &'a Levels {
    match kind {
        Some("title" | "ctrTitle") => &master.title_style,
        Some("dt" | "ftr" | "sldNum" | "hdr") | None => &master.other_style,
        Some(_) => &master.body_style,
    }
}

/// The master placeholder type a slide or layout placeholder falls back
/// to: titles to the title, dates, footers, numbers, and headers to their
/// own, everything else to the body.
fn master_kind(kind: &str) -> &str {
    match kind {
        "title" | "ctrTitle" => "title",
        "dt" | "ftr" | "sldNum" | "hdr" => kind,
        _ => "body",
    }
}

/// A layout's or master's placeholders, indexed once by index and by type
/// (the first of each), so matching costs the same however many
/// placeholders a hostile part holds.
#[derive(Default)]
struct Placeholders<'a> {
    by_index: HashMap<u32, &'a Shape>,
    by_kind: HashMap<&'a str, &'a Shape>,
}

impl<'a> Placeholders<'a> {
    fn of(shapes: &'a [Shape]) -> Self {
        let mut out = Self::default();
        for s in shapes.iter().flat_map(Shape::walk) {
            if let Some(ph) = &s.placeholder {
                out.by_index.entry(ph.index).or_insert(s);
                out.by_kind.entry(ph.kind.as_str()).or_insert(s);
            }
        }
        out
    }

    /// The placeholder a slide placeholder takes after: the one with its
    /// index when it has one, else the one of its type.
    fn matching(&self, shape: &Shape) -> Option<&'a Shape> {
        let ph = shape.placeholder.as_ref()?;
        let by_index = if ph.index == 0 && !ph.explicit_index { None } else { self.by_index.get(&ph.index).copied() };
        by_index.or_else(|| self.by_kind.get(ph.kind.as_str()).copied())
    }

    fn of_kind(&self, kind: &str) -> Option<&'a Shape> {
        self.by_kind.get(master_kind(kind)).copied()
    }
}

/// A layout with its placeholders indexed, and its master's.
struct Inherited<'a> {
    layout: Placeholders<'a>,
    master: Option<(&'a MasterDef, Placeholders<'a>)>,
}

/// Fills `into` with what `from` has that `into` lacks.
pub(crate) fn inherit(into: &mut Format, from: &Format) {
    for (k, v) in from {
        if !into.contains_key(k) {
            into.insert(k.clone(), v.clone());
        }
    }
}

/// What `a:bodyPr` says when neither the shape nor its placeholders do
/// (ECMA-376, `CT_TextBodyProperties`).
const TEXT_BOX_DEFAULTS: [(&str, &str); 19] = [
    ("anchor", "t"),
    ("anchorCtr", "0"),
    ("autofit", "none"),
    ("bIns", "45720"),
    ("compatLnSpc", "0"),
    ("forceAA", "0"),
    ("fromWordArt", "0"),
    ("horzOverflow", "overflow"),
    ("lIns", "91440"),
    ("numCol", "1"),
    ("rIns", "91440"),
    ("rot", "0"),
    ("rtlCol", "0"),
    ("spcCol", "0"),
    ("spcFirstLastPara", "0"),
    ("tIns", "45720"),
    ("vert", "horz"),
    ("vertOverflow", "overflow"),
    ("wrap", "square"),
];

/// The text box in effect for `shape`, which takes what it doesn't write
/// from `sources` in turn, then from the schema.
fn effective_text_box(shape: &Shape, sources: &[Option<&Shape>], budget: &mut Budget) -> Result<Arc<Format>, Error> {
    let mut text_box = Format::clone(&shape.text_box);
    for source in sources.iter().flatten() {
        inherit(&mut text_box, &source.text_box);
    }
    inherit(&mut text_box, &TEXT_BOX_DEFAULTS.iter().map(|&(k, v)| (k.into(), v.to_owned())).collect());
    budget.share(text_box)
}

/// Theme font tokens named: `+mj-lt` is the major Latin typeface, `+mn-ea`
/// the minor East Asian one.
fn name_fonts(format: &mut Format, theme: Option<&Theme>) {
    let Some(theme) = theme else { return };
    for key in ["font", "fontEastAsian", "fontComplex"] {
        let face = match format.get(key).map(String::as_str) {
            Some("+mj-lt") => theme.major.clone(),
            Some("+mn-lt") => theme.minor.clone(),
            Some("+mj-ea") => theme.major_east_asian.clone(),
            Some("+mn-ea") => theme.minor_east_asian.clone(),
            Some("+mj-cs") => theme.major_complex.clone(),
            Some("+mn-cs") => theme.minor_complex.clone(),
            _ => continue,
        };
        match face {
            Some(face) => format.insert(key.into(), face),
            None => format.remove(key),
        };
    }
}

fn resolve_paragraphs(
    paragraphs: &mut [Paragraph],
    sources: &[&Levels],
    theme: Option<&Theme>,
    budget: &mut Budget,
) -> Result<(), Error> {
    // Runs that write the same inherit the same at one level.
    let mut known: HashMap<(*const Format, usize), Arc<Format>> = HashMap::new();
    for p in paragraphs {
        let level = usize::from(p.level).min(8);
        let mut effective = Format::clone(&p.format);
        for levels in sources {
            if let Some(l) = levels.get(level) {
                inherit(&mut effective, &l.paragraph);
            }
        }
        p.effective = budget.share(effective)?;
        for run in &mut p.runs {
            let key = (Arc::as_ptr(&run.format), level);
            if let Some(effective) = known.get(&key) {
                run.effective = Arc::clone(effective);
                continue;
            }
            let mut effective = Format::clone(&run.format);
            for levels in sources {
                if let Some(l) = levels.get(level) {
                    inherit(&mut effective, &l.run);
                }
            }
            name_fonts(&mut effective, theme);
            run.effective = budget.share(effective)?;
            known.insert(key, Arc::clone(&run.effective));
        }
    }
    Ok(())
}

fn resolve_shape(
    shape: &mut Shape,
    from: Option<&Inherited<'_>>,
    default: &Levels,
    budget: &mut Budget,
) -> Result<(), Error> {
    for child in &mut shape.children {
        resolve_shape(child, from, default, budget)?;
    }
    let from_layout = from.and_then(|f| f.layout.matching(shape));
    // A placeholder that names no type (`<p:ph idx="11"/>` reads as `obj`)
    // is whatever its layout placeholder is: a footer, say.
    let kind = shape.placeholder.as_ref().map(|p| {
        let layout_kind = from_layout.and_then(|l| l.placeholder.as_ref()).map(|l| l.kind.clone());
        if p.kind == "obj" { layout_kind.unwrap_or_else(|| p.kind.clone()) } else { p.kind.clone() }
    });
    let master = from.and_then(|f| f.master.as_ref());
    let from_master = match (master, &kind) {
        (Some((_, m)), Some(k)) => m.of_kind(k),
        _ => None,
    };
    shape.effective_geometry = shape
        .geometry
        .or_else(|| from_layout.and_then(|s| s.geometry))
        .or_else(|| from_master.and_then(|s| s.geometry));

    // A table or chart in a placeholder does not take its fill or line, and
    // a shape with a style of its own takes neither, not even a line's
    // width (observed in PowerPoint, 2026-12-14).
    let drawn = matches!(shape.kind, ShapeKind::Shape | ShapeKind::Picture) && shape.style.is_none();
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    for source in [from_layout, from_master].into_iter().flatten().filter(|_| drawn) {
        if shape.effective_fill.is_none() {
            shape.effective_fill.clone_from(&source.fill);
        }
        if let Some(line) = &source.line {
            shape.effective_line.get_or_insert_default().inherit(line);
        }
    }

    shape.effective_text_box = effective_text_box(shape, &[from_layout, from_master], budget)?;

    let mut sources: Vec<&Levels> = Vec::new();
    if let Some(own) = &shape.list_style {
        sources.push(own);
    }
    if kind.is_some() {
        sources.extend(from_layout.and_then(|s| s.list_style.as_ref()));
        sources.extend(from_master.and_then(|s| s.list_style.as_ref()));
        if let Some((m, _)) = master {
            sources.push(master_style(m, kind.as_deref()));
        }
    }
    sources.push(default);
    let theme = master.and_then(|(m, _)| m.theme.as_ref());
    if let Some(text) = &mut shape.text {
        resolve_paragraphs(text, &sources, theme, budget)?;
    }
    resolve_cells(shape, theme, budget)
}

/// Table cells take their formatting from the table style, which is
/// compared by name but not resolved per cell: their effective formatting
/// is what they write, in their text and their list style.
fn resolve_cells(shape: &mut Shape, theme: Option<&Theme>, budget: &mut Budget) -> Result<(), Error> {
    for cell in shape.table.iter_mut().flat_map(|t| t.rows.iter_mut().flatten()) {
        let own: Vec<&Levels> = cell.list_style.iter().collect();
        resolve_paragraphs(&mut cell.text, &own, theme, budget)?;
    }
    Ok(())
}

/// A layout's or master's shape in effect is what it writes itself: slides
/// inherit from it by what is written, so that is what compares. Only its
/// text box falls back on the master's.
fn resolve_template_shape(
    shape: &mut Shape,
    master: Option<&Placeholders<'_>>,
    theme: Option<&Theme>,
    budget: &mut Budget,
) -> Result<(), Error> {
    for child in &mut shape.children {
        resolve_template_shape(child, master, theme, budget)?;
    }
    shape.effective_geometry = shape.geometry;
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    let from_master = shape.placeholder.as_ref().and_then(|p| master?.of_kind(&p.kind));
    shape.effective_text_box = effective_text_box(shape, &[from_master], budget)?;
    if let Some(text) = &mut shape.text {
        resolve_paragraphs(text, &[], theme, budget)?;
    }
    resolve_cells(shape, theme, budget)
}

/// Fills in every slide shape's effective geometry, text box, and text
/// formatting, and the same for layouts and masters.
pub(crate) fn resolve(presentation: &mut Presentation, budget: &mut Budget) -> Result<(), Error> {
    let Presentation { slides, template, .. } = presentation;
    let indexed: HashMap<&str, Inherited<'_>> = template
        .layouts
        .iter()
        .map(|l| {
            let master = l.master.and_then(|m| template.masters.get(m)).map(|m| (m, Placeholders::of(&m.shapes)));
            (l.part.as_str(), Inherited { layout: Placeholders::of(&l.shapes), master })
        })
        .collect();
    for slide in slides {
        let from = slide.layout_part.as_deref().and_then(|p| indexed.get(p));
        for shape in &mut slide.shapes {
            resolve_shape(shape, from, &template.default_style, budget)?;
        }
        if let Some(notes) = &mut slide.notes {
            resolve_paragraphs(notes, &[], None, budget)?;
        }
    }
    let Template { masters, layouts, .. } = template;
    for layout in layouts {
        let master = layout.master.and_then(|m| masters.get(m));
        let placeholders = master.map(|m| Placeholders::of(&m.shapes));
        for shape in &mut layout.shapes {
            resolve_template_shape(shape, placeholders.as_ref(), master.and_then(|m| m.theme.as_ref()), budget)?;
        }
    }
    for master in masters {
        for shape in &mut master.shapes {
            resolve_template_shape(shape, None, master.theme.as_ref(), budget)?;
        }
    }
    Ok(())
}
