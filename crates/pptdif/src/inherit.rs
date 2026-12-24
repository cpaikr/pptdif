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
use crate::model::{
    Format, LevelStyle, Levels, Line, MasterDef, NO_FILL, Paragraph, Presentation, Shape, ShapeKind, Template, Theme,
};
use crate::node::{Reference, settled};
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
    master: Option<&'a (&'a MasterDef, Placeholders<'a>)>,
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
    if from.is_empty() {
        return;
    }
    let mut decided: Vec<&str> = into.keys().map(|k| decided_with(k)).collect();
    decided.sort_unstable();
    let open = |k: &str| decided.binary_search(&decided_with(k)).is_err();
    let more: Vec<_> = from.iter().filter(|(k, _)| open(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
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

/// What decides how a run, a paragraph, or a text box looks: what it writes,
/// at which level, and what it takes the rest from, all by address. Nothing
/// that is asked about goes away or moves while a deck is worked out.
#[derive(PartialEq, Eq, Hash)]
struct Question {
    what: Resolved,
    written: usize,
    level: usize,
    /// A shape's own list style, its placeholders', the master's, and the
    /// presentation's.
    sources: [usize; 5],
    theme: usize,
    defaults: usize,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
enum Resolved {
    Paragraph,
    Run,
    TextBox,
}

fn address<T>(of: Option<&T>) -> usize {
    of.map_or(0, |it| std::ptr::from_ref(it).addr())
}

/// What has been worked out so far: most of a deck's text writes the same in
/// placeholders of the same layout.
struct Known<'b> {
    budget: &'b mut Budget,
    answers: HashMap<Question, Arc<Format>>,
}

impl Known<'_> {
    fn answer(&mut self, question: Question, work_out: impl FnOnce() -> Format) -> Result<Arc<Format>, Error> {
        if let Some(answer) = self.answers.get(&question) {
            return Ok(Arc::clone(answer));
        }
        let answer = self.budget.share(work_out())?;
        self.answers.insert(question, Arc::clone(&answer));
        Ok(answer)
    }
}

/// The text box in effect for `shape`, which takes what it doesn't write
/// from `sources` in turn, then from the schema.
fn effective_text_box(
    shape: &Shape,
    sources: [Option<&Shape>; 2],
    known: &mut Known<'_>,
) -> Result<Arc<Format>, Error> {
    let [layout, master] = sources.map(|s| address(s.map(|s| &*s.text_box)));
    let question = Question {
        what: Resolved::TextBox,
        written: address(Some(&*shape.text_box)),
        level: 0,
        sources: [layout, master, 0, 0, 0],
        theme: 0,
        defaults: 0,
    };
    known.answer(question, || {
        let mut text_box = Format::clone(&shape.text_box);
        for source in sources.iter().flatten() {
            inherit(&mut text_box, &source.text_box);
        }
        inherit(&mut text_box, &TEXT_BOX_DEFAULTS.iter().map(|&(k, v)| (k.into(), v.to_owned())).collect());
        text_box
    })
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
    known: &mut Known<'_>,
) -> Result<(), Error> {
    let mut addresses = [0; 5];
    for (at, source) in addresses.iter_mut().zip(sources) {
        *at = address(Some(*source));
    }
    let question = |what: Resolved, written: &Format, level: usize| Question {
        what,
        written: address(Some(written)),
        level,
        sources: addresses,
        theme: address(theme),
        defaults: address(defaults),
    };
    for p in paragraphs {
        let level = usize::from(p.level).min(8);
        let fill_in = |written: &Format, of: fn(&LevelStyle) -> &Format, last: Option<&Format>| {
            let mut effective = written.clone();
            for style in sources.iter().filter_map(|levels| levels.get(level)) {
                inherit(&mut effective, of(style));
            }
            if let Some(last) = last {
                leave_out_nothing(&mut effective);
                inherit(&mut effective, last);
            }
            effective
        };
        p.effective = known.answer(question(Resolved::Paragraph, &p.format, level), || {
            fill_in(&p.format, |style| &style.paragraph, defaults.map(|d| &d.paragraph))
        })?;
        for run in &mut p.runs {
            run.effective = known.answer(question(Resolved::Run, &run.format, level), || {
                let mut effective = fill_in(&run.format, |style| &style.run, defaults.map(|d| &d.run));
                name_fonts(&mut effective, theme);
                effective
            })?;
        }
    }
    Ok(())
}

fn resolve_shape(
    shape: &mut Shape,
    from: Option<&Inherited<'_>>,
    last: &Last<'_>,
    known: &mut Known<'_>,
) -> Result<(), Error> {
    for child in &mut shape.children {
        resolve_shape(child, from, last, known)?;
    }
    let from_layout = from.and_then(|f| f.layout.matching(shape));
    // A placeholder that names no type (`<p:ph idx="11"/>` reads as `obj`)
    // is whatever its layout placeholder is: a footer, say.
    let kind = shape.placeholder.as_ref().map(|p| {
        let layout_kind = from_layout.and_then(|l| l.placeholder.as_ref()).map(|l| l.kind.clone());
        if p.kind == "obj" { layout_kind.unwrap_or_else(|| p.kind.clone()) } else { p.kind.clone() }
    });
    let master = from.and_then(|f| f.master);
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
    leave_out_no_effects(shape, &sources, known)?;

    shape.effective_text_box = effective_text_box(shape, sources, known)?;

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
        // The style, the colours, and the layout of a SmartArt decide what its
        // text doesn't say, and they aren't read.
        let (sources, defaults): (&[_], _) =
            if shape.kind == ShapeKind::Diagram { (&[], None) } else { (&sources, Some(&last.text)) };
        resolve_paragraphs(text, sources, defaults, theme, known)?;
    }
    resolve_cells(shape, Some(&last.cells), theme, known)
}

/// Table cells take their formatting from the table style, which is
/// compared by name but not resolved per cell: their effective formatting
/// is what they write, in their text and their list style, and what no
/// table's style gives (`defaults`).
fn resolve_cells(
    shape: &mut Shape,
    defaults: Option<&Defaults>,
    theme: Option<&Theme>,
    known: &mut Known<'_>,
) -> Result<(), Error> {
    for cell in shape.table.iter_mut().flat_map(|t| t.rows.iter_mut().flatten()) {
        let own: Vec<&Levels> = cell.list_style.iter().collect();
        resolve_paragraphs(&mut cell.text, &own, defaults, theme, known)?;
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
/// in effect: what its style takes from the theme is filled in, in the style's
/// colour, and what is written though it would be so anyway is left out. Where
/// the theme's line isn't at hand, what the style says of it stands in its
/// place, and all that is written stays.
///
/// What a placeholder of a layout or master says is worth saying even where
/// it isn't drawn (`lends`): one on a slide takes what it leaves out from
/// there, part by part.
fn settle_paint(shape: &mut Shape, theme: Option<&Theme>, lends: bool) {
    let mut line = shape.effective_line.clone().unwrap_or_default();
    let mut fill = shape.effective_fill.clone();
    let style = shape.style.as_ref();
    let mut at_hand = true;
    if let Some((style, reference)) = style.and_then(|s| Some((s, s.line.as_deref()?))) {
        // `lnRef(idx=1){schemeClr(val=accent1){}}`, or its hash.
        let (about, colour) = reference.split_once('{').unwrap_or((reference, reference));
        let colour = colour.strip_suffix('}').unwrap_or(colour);
        let index = style.line_index.and_then(|i| i.checked_sub(1));
        if let Some(named) = index.and_then(|i| theme?.lines.get(i)) {
            let own_fill = line.has_fill();
            line.inherit(named);
            if let Some(fill) = line.parts.get_mut(&0).filter(|_| !own_fill) {
                *fill = in_colour(fill, colour);
            }
        } else {
            at_hand = false;
            line.attributes.insert("(style)".to_owned(), about.to_owned());
            line.parts.entry(0).or_insert_with(|| colour.to_owned());
        }
    }
    let hidden = line.is_none();
    if at_hand {
        line.leave_out_defaults();
    }
    if !lends && (hidden || !line.has_fill()) {
        line = Line::default();
    }
    // A style's own fill shows unless the shape turns it off.
    if style.is_none_or(|s| s.fill.is_none()) {
        fill = fill.filter(|fill| fill != NO_FILL);
    }
    shape.painted = (fill, line);
}

/// A fill of the theme in the colour of a style, which goes where the fill says
/// `phClr`. Whether a fill kept as its hash says so can't be told, so there the
/// colour stands beside it.
fn in_colour(fill: &str, colour: &str) -> String {
    const PLACE: &str = "schemeClr(val=phClr){";
    if fill.contains('{') && !fill.contains(PLACE) {
        return fill.to_owned();
    }
    match colour.strip_suffix('}') {
        // What the theme does to the colour comes after what the style does.
        Some(open) if fill.contains(PLACE) => settled(fill.replace(PLACE, open)),
        _ => format!("{fill}{colour}"),
    }
}

/// Takes an empty list of effects from `shape` where there are none to turn
/// off, neither its style's nor its placeholders'.
fn leave_out_no_effects(shape: &mut Shape, sources: &[Option<&Shape>], known: &mut Known<'_>) -> Result<(), Error> {
    let nothing = Reference::Empty.written();
    // The nearest placeholder that says anything of effects decides.
    let mut said = sources.iter().flatten().filter(|s| s.look.keys().any(|k| decided_with(k) == "effects"));
    if shape.look.get("effects") == Some(&nothing)
        && shape.style.as_ref().is_none_or(|s| s.effect.is_none())
        && said.next().is_none_or(|s| s.look.get("effects") == Some(&nothing))
    {
        let mut look = Format::clone(&shape.look);
        look.remove("effects");
        shape.look = known.budget.share(look)?;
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
    known: &mut Known<'_>,
) -> Result<(), Error> {
    for child in &mut shape.children {
        resolve_template_shape(child, master, theme, known)?;
    }
    shape.effective_geometry = shape.geometry;
    let from_master = shape.placeholder.as_ref().and_then(|p| master?.of_kind(&p.kind));
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    if let Some(source) = from_master.filter(|_| shape.style.is_none()) {
        take_paint(shape, source);
    }
    settle_paint(shape, theme, shape.placeholder.is_some());
    leave_out_no_effects(shape, &[from_master], known)?;
    shape.effective_fill.clone_from(&shape.fill);
    shape.effective_line.clone_from(&shape.line);
    shape.effective_text_box = effective_text_box(shape, [from_master, None], known)?;
    if let Some(text) = &mut shape.text {
        resolve_paragraphs(text, &[], None, theme, known)?;
    }
    resolve_cells(shape, None, theme, known)
}

/// Fills in every slide shape's effective geometry, text box, and text
/// formatting, and the same for layouts and masters.
pub(crate) fn resolve(presentation: &mut Presentation, budget: &mut Budget) -> Result<(), Error> {
    let known = &mut Known { budget, answers: HashMap::new() };
    let Presentation { slides, template, .. } = presentation;
    let masters: Vec<_> = template.masters.iter().map(|m| (m, Placeholders::of(&m.shapes))).collect();
    let indexed: HashMap<&str, Inherited<'_>> = template
        .layouts
        .iter()
        .map(|l| {
            let master = l.master.and_then(|m| masters.get(m));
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
            resolve_shape(shape, from, &last, known)?;
        }
        if let Some(notes) = &mut slide.notes {
            resolve_paragraphs(notes, &[], None, None, known)?;
        }
    }
    let Template { masters, layouts, .. } = template;
    let indexed: Vec<_> = masters.iter().map(|m| (m, Placeholders::of(&m.shapes))).collect();
    for layout in layouts {
        let master = layout.master.and_then(|m| indexed.get(m));
        let theme = master.and_then(|(m, _)| m.theme.as_ref());
        for shape in &mut layout.shapes {
            resolve_template_shape(shape, master.map(|(_, placeholders)| placeholders), theme, known)?;
        }
    }
    for master in masters {
        for shape in &mut master.shapes {
            resolve_template_shape(shape, None, master.theme.as_ref(), known)?;
        }
    }
    Ok(())
}
