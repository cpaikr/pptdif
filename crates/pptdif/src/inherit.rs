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

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::Error;
use crate::model::{
    Format, LevelStyle, Levels, Line, MasterDef, NO_FILL, Paragraph, Presentation, Shape, ShapeKind, ShapeStyle,
    Template, Theme,
};
use crate::node::Reference;
use crate::reader::{Budget, FILLS};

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

/// What a property belongs to that is given as one: whoever writes any of it
/// decides on all of it. Tab stops, effects, and a bent text are; of the
/// outline of letters each part is by itself, as on a shape's line, with the
/// fills one part.
fn decided_with(key: &str) -> &str {
    let mut path = key.splitn(3, '.');
    match (path.next().unwrap_or(key), path.next()) {
        ("bulletStart" | "bulletPicture", _) => "bullet",
        ("effectDag", _) => "effects",
        ("uLnTx", _) => "uLn",
        ("uFillTx", _) => "uFill",
        ("ln", Some(part)) if FILLS.contains(&part) => "ln.fill",
        ("ln", Some(part)) => &key[.."ln.".len() + part.len()],
        (whole, _) => whole,
    }
}

/// Fills `into` with what `from` has that `into` lacks.
pub(crate) fn inherit(into: &mut Format, from: &Format) {
    let decided: HashSet<&str> = into.keys().map(|k| decided_with(k)).collect();
    let more: Vec<_> = from.iter().filter(|(k, _)| !decided.contains(decided_with(k))).collect();
    let more: Vec<_> = more.into_iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    into.extend(more);
}

/// What `a:bodyPr` says when neither the shape nor its placeholders do
/// (ECMA-376, `CT_TextBodyProperties`).
pub(crate) const TEXT_BOX_DEFAULTS: [(&str, &str); 21] = [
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
    ("upright", "0"),
    ("vert", "horz"),
    ("vertOverflow", "overflow"),
    ("warp", "textNoShape"),
    ("wrap", "square"),
];

/// What a run looks like where nothing says otherwise (ECMA-376,
/// `CT_TextCharacterProperties`). A size, a font, and a colour have no place
/// here: the presentation's default style gives them.
const RUN_DEFAULTS: [(&str, &str); 9] = [
    ("baseline", "0"),
    ("bold", "0"),
    ("caps", "none"),
    ("italic", "0"),
    ("kerning", "0"),
    ("normalizeH", "0"),
    ("spacing", "0"),
    ("strike", "noStrike"),
    ("underline", "none"),
];

/// The same for a paragraph (`CT_TextParagraphProperties`).
const PARAGRAPH_DEFAULTS: [(&str, &str); 17] = [
    ("align", "l"),
    ("bullet", "none"),
    ("bulletColor", "text"),
    ("bulletFont", "text"),
    ("bulletSize", "text"),
    ("defTabSz", "914400"),
    ("eaLnBrk", "1"),
    ("fontAlgn", "auto"),
    ("hangingPunct", "1"),
    ("indent", "0"),
    ("latinLnBrk", "0"),
    ("lineSpacing", "spcPct(val=100000){}"),
    ("marR", "0"),
    ("marginLeft", "0"),
    ("rtl", "0"),
    ("spaceAfter", NO_SPACE),
    ("spaceBefore", NO_SPACE),
];

/// No space before or after a paragraph, in points as in percent.
pub(crate) const NO_SPACE: &str = "0";

/// What a table's style may give to text (`a:tcTxStyle`), beside the font and
/// the colour.
const GIVEN_BY_TABLE_STYLES: [&str; 2] = ["bold", "italic"];

/// What text says where nothing it inherits does.
struct Defaults {
    paragraph: Format,
    run: Format,
}

impl Defaults {
    /// For text whose sources are all known.
    fn new() -> Self {
        let format = |table: &[(&'static str, &str)]| table.iter().map(|&(k, v)| (k.into(), v.to_owned())).collect();
        Self { paragraph: format(&PARAGRAPH_DEFAULTS), run: format(&RUN_DEFAULTS) }
    }

    /// For the cells of a table, whose formatting is not resolved: without
    /// what their style or `style`, the presentation's, may say otherwise.
    fn in_cells(style: &Levels) -> Self {
        let mut defaults = Self::new();
        let agreed = |mine: &mut Format, theirs: fn(&LevelStyle) -> &Format| {
            mine.retain(|k, v| style.iter().all(|level| theirs(level).get(k).is_none_or(|given| given == v)));
        };
        agreed(&mut defaults.paragraph, |level| &level.paragraph);
        agreed(&mut defaults.run, |level| &level.run);
        defaults.run.retain(|k, _| !GIVEN_BY_TABLE_STYLES.contains(&k.as_ref()));
        defaults
    }
}

/// What the text of a slide takes when nothing nearer says it: the
/// presentation's default style, then the format's own defaults.
struct Last<'a> {
    style: &'a Levels,
    text: Defaults,
    cells: Defaults,
    /// The slide has a theme of its own, in part, so its master's doesn't
    /// tell what its shapes take from the theme.
    themed_anew: bool,
}

/// Takes out what a run or paragraph is without, though it is written: an
/// empty list of effects or tab stops, an outline of the letters that isn't
/// drawn, and a line below that looks like its text. Whatever they turn off
/// is gone by now.
fn leave_out_nothing(format: &mut Format) {
    for (key, nothing) in [
        ("effects", Reference::Empty),
        ("tabLst", Reference::Empty),
        ("uFillTx", Reference::There),
        ("uLnTx", Reference::There),
    ] {
        if format.get(key).is_some_and(|value| *value == nothing.written()) {
            format.remove(key);
        }
    }
    let outline = |k: &str| k == "ln" || k.starts_with("ln.");
    let drawn = |k: &str| decided_with(k) == "ln.fill" && k != "ln.noFill";
    if !format.keys().any(|k| drawn(k)) {
        format.retain(|k, _| !outline(k));
    }
}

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
    defaults: Option<&Defaults>,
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
        if let Some(defaults) = defaults {
            leave_out_nothing(&mut effective);
            inherit(&mut effective, &defaults.paragraph);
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
            if let Some(defaults) = defaults {
                leave_out_nothing(&mut effective);
                inherit(&mut effective, &defaults.run);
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
    last: &Last<'_>,
    budget: &mut Budget,
) -> Result<(), Error> {
    for child in &mut shape.children {
        resolve_shape(child, from, last, budget)?;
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
    let sources = [from_layout, from_master];
    for source in sources.into_iter().flatten().filter(|_| drawn) {
        take_paint(shape, source);
    }
    let theme = master.and_then(|(m, _)| m.theme.as_ref());
    settle_paint(shape, theme.filter(|_| !last.themed_anew), false);
    leave_out_no_effects(shape, &sources, budget)?;

    shape.effective_text_box = effective_text_box(shape, &sources, budget)?;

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
    sources.push(last.style);
    if let Some(text) = &mut shape.text {
        resolve_paragraphs(text, &sources, Some(&last.text), theme, budget)?;
    }
    resolve_cells(shape, Some(&last.cells), theme, budget)
}

/// Table cells take their formatting from the table style, which is
/// compared by name but not resolved per cell: their effective formatting
/// is what they write, in their text and their list style, and what no
/// table's style gives (`defaults`).
fn resolve_cells(
    shape: &mut Shape,
    defaults: Option<&Defaults>,
    theme: Option<&Theme>,
    budget: &mut Budget,
) -> Result<(), Error> {
    for cell in shape.table.iter_mut().flat_map(|t| t.rows.iter_mut().flatten()) {
        let own: Vec<&Levels> = cell.list_style.iter().collect();
        resolve_paragraphs(&mut cell.text, &own, defaults, theme, budget)?;
    }
    Ok(())
}

/// Fills in what `shape` leaves out of its fill and its line.
fn take_paint(shape: &mut Shape, from: &Shape) {
    if shape.effective_fill.is_none() {
        shape.effective_fill.clone_from(&from.fill);
    }
    if let Some(line) = &from.line {
        shape.effective_line.get_or_insert_default().inherit(line);
    }
}

/// Works out the fill and the line that `shape` is painted with from the ones
/// in effect: what its style takes from the theme is filled in, and what is
/// written though it would be so anyway is left out. A line of a theme that
/// isn't at hand stays as it is written.
///
/// What a placeholder of a layout or master says is worth saying even where
/// it isn't drawn (`lends`): one on a slide takes what it leaves out from
/// there, part by part.
fn settle_paint(shape: &mut Shape, theme: Option<&Theme>, lends: bool) {
    let mut line = shape.effective_line.clone().unwrap_or_default();
    let mut fill = shape.effective_fill.clone();
    let style = shape.style.as_ref();
    let from_theme = |s: &ShapeStyle| theme?.lines.get(s.line_index?.checked_sub(1)?);
    let named = style.filter(|s| s.line.is_some()).map(from_theme);
    if let Some(Some(named)) = named {
        line.inherit(named);
    }
    let hidden = line.is_none();
    if !matches!(named, Some(None)) {
        line.leave_out_defaults();
    }
    if !lends && (hidden || (!matches!(named, Some(None)) && !line.has_fill())) {
        line = Line::default();
    }
    // A style's own fill shows unless the shape turns it off.
    if style.is_none_or(|s| s.fill.is_none()) {
        fill = fill.filter(|fill| fill != NO_FILL);
    }
    shape.painted = (fill, line);
}

/// Takes an empty list of effects from `shape` where there are none to turn
/// off, neither its style's nor its placeholders'.
fn leave_out_no_effects(shape: &mut Shape, sources: &[Option<&Shape>], budget: &mut Budget) -> Result<(), Error> {
    let nothing = Reference::Empty.written();
    let has_effects = |s: &&Shape| s.look.keys().any(|k| decided_with(k) == "effects");
    if shape.look.get("effects") == Some(&nothing)
        && shape.style.as_ref().is_none_or(|s| s.effect.is_none())
        && !sources.iter().flatten().any(has_effects)
    {
        let mut look = Format::clone(&shape.look);
        look.remove("effects");
        shape.look = budget.share(look)?;
    }
    Ok(())
}

/// A layout's or master's shape in effect is what it writes itself: slides
/// inherit from it by what is written, so that is what compares. Its text box
/// falls back on the master's, and so does what its fill and its line are
/// painted with, which only tells whether they differ.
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
    let from_master = shape.placeholder.as_ref().and_then(|p| master?.of_kind(&p.kind));
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    if let Some(source) = from_master.filter(|_| shape.style.is_none()) {
        take_paint(shape, source);
    }
    settle_paint(shape, theme, shape.placeholder.is_some());
    leave_out_no_effects(shape, &[from_master], budget)?;
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    shape.effective_text_box = effective_text_box(shape, &[from_master], budget)?;
    if let Some(text) = &mut shape.text {
        resolve_paragraphs(text, &[], None, theme, budget)?;
    }
    resolve_cells(shape, None, theme, budget)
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
    let mut last = Last {
        style: &template.default_style,
        text: Defaults::new(),
        cells: Defaults::in_cells(&template.default_style),
        themed_anew: false,
    };
    for slide in slides {
        let from = slide.layout_part.as_deref().and_then(|p| indexed.get(p));
        last.themed_anew = slide.page.properties.keys().any(|k| k.starts_with("themeOverride"));
        for shape in &mut slide.shapes {
            resolve_shape(shape, from, &last, budget)?;
        }
        if let Some(notes) = &mut slide.notes {
            resolve_paragraphs(notes, &[], None, None, budget)?;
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
