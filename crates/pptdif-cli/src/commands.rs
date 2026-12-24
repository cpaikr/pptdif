//! Runs one parsed command against the library.

use std::fmt::Write as _;
use std::path::Path;

use dif_cli::{Failure, Output, release_check, upgrade};
use pptdif::diff::{self, AlignMode, Change, CompareOptions, Filter, Listing, Property, Side, Status, Summary};
use pptdif::model::Presentation;
use pptdif::views::{self, Inspection, TextListing};
use pptdif::{Error, ErrorCode};
use serde::Serialize;

use crate::cli::{Align, Command, CompareFormat, Format, Kind};
use crate::warnings::{self, Warning, file_label};
use crate::{APP, output, powerpoint};

/// The warnings of a command that reads no deck.
const NONE: Vec<Warning> = Vec::new();

/// Reads one of two decks. An error names it, as the parts it speaks of could
/// be either's.
fn read_deck(path: &Path, name: &str) -> Result<Presentation, Failure> {
    pptdif::read_path(path).map_err(|e| {
        // Those about the file itself begin with where it is.
        let shown = path.display().to_string();
        let place = e.message.strip_prefix("reading ").unwrap_or(&e.message);
        let named = place.strip_prefix(&shown).is_some_and(|rest| rest.starts_with([' ', ':']));
        let message = if named { e.message } else { format!("{name}: {}", e.message) };
        Error { message, ..e }.into()
    })
}

pub fn run(command: Command) -> Result<Output, Failure> {
    match command {
        Command::Inspect { deck, format } => {
            let presentation = pptdif::read_path(&deck)?;
            let inspection = views::inspect(&file_label(&deck), &presentation);
            let warnings = warnings::of_view(&presentation);
            Ok(match format {
                Format::Json => Output::json(inspection, warnings),
                Format::Text => Output::Text(inspect_text(&inspection, &warnings)),
            })
        }
        Command::Text { deck, slide, format } => {
            let presentation = pptdif::read_path(&deck)?;
            check_slide(slide, &[&presentation])?;
            let listing = views::text(&file_label(&deck), &presentation, slide);
            let warnings = warnings::of_view(&presentation);
            Ok(match format {
                Format::Json => Output::json(listing, warnings),
                Format::Text => Output::Text(text_text(&listing, &warnings)),
            })
        }
        Command::Compare {
            base,
            other,
            slide,
            kind,
            limit,
            all,
            tolerance,
            align,
            format,
            output: file,
            force,
            images,
            no_images,
        } => {
            if format == CompareFormat::Html && file.is_none() {
                return Err(Error::new(ErrorCode::InvalidArgument, "--format html needs -o FILE")
                    .with_hint("for example: pptdif compare a.pptx b.pptx --format html -o report.html")
                    .into());
            }
            for (given, flag) in [(images, "--images"), (no_images, "--no-images")] {
                if given && format != CompareFormat::Html {
                    return Err(Error::new(
                        ErrorCode::InvalidArgument,
                        format!("{flag} applies to --format html only"),
                    )
                    .into());
                }
            }
            if !(tolerance >= 0.0 && tolerance.is_finite()) {
                return Err(
                    Error::new(ErrorCode::InvalidArgument, "--tolerance must be a finite number of 0 or more").into()
                );
            }
            let decks = [base.as_path(), other.as_path()];
            if let Some(path) = &file {
                output::check(path, decks, force)?;
            }
            let [fa, fb] = decks.map(file_label);
            let names = warnings::deck_names([&fa, &fb]);
            let (a, b) = (read_deck(&base, &names[0])?, read_deck(&other, &names[1])?);
            check_slide(slide, &[&a, &b])?;
            let options = CompareOptions {
                align: match align {
                    Align::Content => AlignMode::Content,
                    Align::Position => AlignMode::Position,
                },
                // Points to EMU; a tolerance past i64 is no tolerance at all.
                tolerance: (tolerance * 12_700.0).round().min(9.0e18) as i64,
            };
            let comparison = diff::compare(&fa, &a, &fb, &b, options);
            let filter = Filter { slide, kinds: kind.into_iter().map(kind_of).collect(), limit, all };
            let listing = diff::listing(&comparison, &filter);
            let mut warnings = warnings::of_comparison(&comparison, [&a, &b], &names);
            let Some(path) = file else {
                return Ok(match format {
                    CompareFormat::Text => Output::Text(compare_text(&listing, &warnings)),
                    _ => Output::json(listing, warnings),
                });
            };
            let document = match format {
                CompareFormat::Json => {
                    let mut text = serde_json::to_string_pretty(&listing).expect("listings always serialize");
                    text.push('\n');
                    text
                }
                CompareFormat::Text => compare_text(&listing, &warnings),
                CompareFormat::Html => {
                    // The report shows what --slide and --kind select, and
                    // every such change whatever --limit says.
                    let shown = diff::listing(
                        &comparison,
                        &Filter { slide, kinds: filter.kinds.clone(), limit: 0, all: filter.kinds.is_empty() },
                    );
                    let selected = diff::Comparison {
                        base: comparison.base.clone(),
                        other: comparison.other.clone(),
                        slides: shown.slides,
                        objects: shown.objects,
                        fell_back: comparison.fell_back,
                        tables_by_text: comparison.tables_by_text,
                    };
                    // PowerPoint draws the changed slides unless --no-images
                    // asks for the schematic.
                    let drawn = (!no_images).then(|| powerpoint::slide_images(decks, [&a, &b], &selected));
                    if let Some(drawn) = &drawn {
                        warnings.extend(warnings::of_images(&drawn.images, drawn.left.as_deref(), &selected, &names));
                    }
                    pptdif::html::render(&selected, &a, &b, drawn.as_ref().map(|drawn| &drawn.images))
                }
            };
            output::write(&path, decks, force, &document)?;
            let output = path.display().to_string();
            Ok(Output::json(Saved { output, summary: listing.summary, listed: listing.listed }, warnings))
        }
        Command::Version { check } => {
            let mut result = serde_json::json!({
                "version": APP.version,
                "target": dif_cli::TARGET,
                "installation": upgrade::installation(&APP),
            });
            if check {
                result["releaseCheck"] = serde_json::json!(release_check::explicit_check(&APP));
            }
            Ok(Output::json(result, NONE))
        }
        Command::Upgrade { check } => Ok(Output::json(upgrade::run(&APP, check)?, NONE)),
    }
}

/// What stdout carries when a comparison goes to a file: where that is, and
/// what it holds.
#[derive(Serialize)]
struct Saved {
    output: String,
    summary: Summary,
    listed: usize,
}

const fn kind_of(kind: Kind) -> diff::Kind {
    match kind {
        Kind::Deck => diff::Kind::Deck,
        Kind::Slide => diff::Kind::Slide,
        Kind::Shape => diff::Kind::Shape,
        Kind::Text => diff::Kind::Text,
        Kind::Notes => diff::Kind::Notes,
        Kind::Geometry => diff::Kind::Geometry,
        Kind::Format => diff::Kind::Format,
        Kind::Table => diff::Kind::Table,
        Kind::Picture => diff::Kind::Picture,
        Kind::Chart => diff::Kind::Chart,
        Kind::Comment => diff::Kind::Comment,
        Kind::Section => diff::Kind::Section,
        Kind::Layout => diff::Kind::Layout,
        Kind::Master => diff::Kind::Master,
        Kind::Theme => diff::Kind::Theme,
    }
}

/// A `--slide` past the end of every deck is a mistake, not an empty result.
fn check_slide(slide: Option<usize>, decks: &[&Presentation]) -> Result<(), Failure> {
    let most = decks.iter().map(|d| d.slides.len()).max().unwrap_or(0);
    match slide {
        Some(n) if n == 0 || n > most => {
            Err(Error::new(ErrorCode::InvalidArgument, format!("--slide {n} is outside the deck (slides 1 to {most})"))
                .into())
        }
        _ => Ok(()),
    }
}

fn inspect_text(i: &Inspection, warnings: &[Warning]) -> String {
    let mut out = String::new();
    let size = i
        .slide_size
        .as_ref()
        .map_or_else(|| "no slide size".to_owned(), |s| format!("{} x {} pt", s.width_pt, s.height_pt));
    let _ = writeln!(out, "{} ({:?}, {size}, {} slides)", escape(&i.file), i.format, i.slides.len());
    for s in &i.slides {
        let mut counts = format!("shapes {}", s.shapes);
        for (n, what) in [
            (s.groups, "groups"),
            (s.pictures, "pictures"),
            (s.tables, "tables"),
            (s.charts, "charts"),
            (s.comments, "comments"),
        ] {
            if n > 0 {
                let _ = write!(counts, " {what} {n}");
            }
        }
        if s.notes {
            counts.push_str(" notes");
        }
        let _ = writeln!(
            out,
            "{}\tid {}\t{}\t{}\t{counts}",
            s.index,
            s.id,
            if s.hidden { "hidden" } else { "shown" },
            escape(s.layout.as_deref().unwrap_or("-")),
        );
    }
    for s in &i.sections {
        let _ = writeln!(out, "section\t{}\t{} slides", escape(&s.name), s.slides);
    }
    for (n, m) in (1..).zip(&i.masters) {
        let layouts: Vec<String> = m.layouts.iter().map(|l| escape(l.as_deref().unwrap_or("-"))).collect();
        let _ = writeln!(out, "master\t{n}\t{}\t{}", escape(m.name.as_deref().unwrap_or("-")), layouts.join(", "));
    }
    write_warnings(&mut out, warnings);
    out
}

fn text_text(listing: &TextListing, warnings: &[Warning]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", escape(&listing.file));
    for slide in &listing.slides {
        let _ = writeln!(out, "slide {}\tid {}{}", slide.index, slide.id, if slide.hidden { "\thidden" } else { "" });
        for shape in &slide.shapes {
            let label = match &shape.placeholder {
                Some(p) => format!("{} [{p}]", escape(&shape.name)),
                None => escape(&shape.name),
            };
            for p in &shape.paragraphs {
                let _ = writeln!(out, "  {label}\t{}{}", "  ".repeat(usize::from(p.level)), escape(&p.text));
            }
        }
        for p in slide.notes.iter().flatten() {
            let _ = writeln!(out, "  notes\t{}", escape(&p.text));
        }
    }
    write_warnings(&mut out, warnings);
    out
}

fn side_label(side: &Side) -> String {
    let mut out = format!("slide {}", side.slide);
    if let Some(shape) = &side.shape {
        let _ = write!(out, " {}", escape(&shape.name));
    }
    if let Some(p) = side.paragraph {
        let _ = write!(out, " para {p}");
    }
    match (side.row, side.column) {
        (Some(r), Some(c)) => {
            let _ = write!(out, " cell {r},{c}");
        }
        (Some(r), None) => {
            let _ = write!(out, " row {r}");
        }
        (None, Some(c)) => {
            let _ = write!(out, " column {c}");
        }
        (None, None) => {}
    }
    out
}

/// A property's name may hold one that the file gives, such as a custom
/// show's.
fn property_text(p: &Property) -> String {
    format!("\t{}: {} => {}", escape(&p.name), escape(&p.base.to_string()), escape(&p.other.to_string()))
}

/// A side of what a series of a chart differs in, which goes by its name: it
/// has no place of its own to say.
fn is_series(side: &Side) -> bool {
    side.shape.is_some() && side.paragraph.is_none() && side.row.is_none() && side.column.is_none()
}

/// What became of a slide, a layout, or whatever else a line is about.
const fn status_word(status: Status) -> &'static str {
    match status {
        Status::Changed => "changed",
        Status::OnlyBase => "removed",
        Status::OnlyOther => "added",
        Status::Moved => "moved",
        Status::Same => "same",
    }
}

fn change_line(c: &Change) -> String {
    let at = match (&c.base, &c.other) {
        (Some(a), Some(b)) => format!("{} -> {}", side_label(a), side_label(b)),
        (Some(a), None) => side_label(a),
        (None, Some(b)) => side_label(b),
        (None, None) => String::new(),
    };
    let mut line = format!("{}\t{}\t{}\t{at}", c.id, c.kind.as_str(), status_word(c.status));
    match (c.base.as_ref().and_then(|s| s.text.as_ref()), c.other.as_ref().and_then(|s| s.text.as_ref())) {
        (Some(a), Some(b)) if a != b => {
            let _ = write!(line, "\t{} => {}", escape(a), escape(b));
        }
        // Which one it was that moved, or which series of a chart differs.
        (Some(t), Some(_)) if c.status == Status::Moved || c.base.as_ref().is_some_and(is_series) => {
            let _ = write!(line, "\t{}", escape(t));
        }
        (Some(t), None) | (None, Some(t)) => {
            let _ = write!(line, "\t{}", escape(t));
        }
        _ => {}
    }
    for p in &c.properties {
        line.push_str(&property_text(p));
    }
    line
}

fn compare_text(listing: &Listing, warnings: &[Warning]) -> String {
    let mut out = String::new();
    let s = &listing.summary;
    let _ = writeln!(
        out,
        "{} ({} slides) -> {} ({} slides): {} changed, {} removed, {} added, {} moved",
        escape(&listing.base.file),
        listing.base.slides,
        escape(&listing.other.file),
        listing.other.slides,
        s.slides_changed,
        s.slides_only_base,
        s.slides_only_other,
        s.slides_moved
    );
    for pair in &listing.slides {
        for table in &pair.table_pairs {
            let _ = writeln!(
                out,
                "{}\ttable pair\t{} -> {}\t{} cells compared{}{}",
                pair.id,
                escape(&table.base.name),
                escape(&table.other.name),
                table.compared_cells,
                if table.inferred { " (inferred)" } else { "" },
                if table.replaced { " (replaced)" } else { "" }
            );
        }
        for id in &pair.related {
            let _ = writeln!(out, "{}\trelated table candidate\t{}", pair.id, id);
        }
        if pair.inferred {
            let _ = writeln!(out, "{}\tinferred slide pair", pair.id);
        }
        if pair.status == Status::Same {
            let at = |r: &Option<diff::SlideRef>| {
                r.as_ref().map_or_else(|| "-".to_owned(), |r| format!("slide {}", r.index))
            };
            let _ = writeln!(out, "{}\tslide\tsame\t{} -> {}", pair.id, at(&pair.base), at(&pair.other));
        }
        for c in &pair.changes {
            let _ = writeln!(out, "{}", change_line(c));
        }
    }
    for o in &listing.objects {
        let mut line = format!("{}\t{}\t{}", escape(&o.id), o.kind.as_str(), status_word(o.status));
        for p in &o.properties {
            line.push_str(&property_text(p));
        }
        let _ = writeln!(out, "{line}");
    }
    let omitted: usize = listing.omitted.values().flat_map(|m| m.values()).sum();
    if omitted > 0 {
        let _ = writeln!(out, "omitted\t{omitted} changes (raise --limit or narrow with --slide and --kind)");
    }
    write_warnings(&mut out, warnings);
    out
}

fn write_warnings(out: &mut String, warnings: &[Warning]) {
    for w in warnings {
        let _ = writeln!(out, "warning\t{}\t{}", w.code, escape(&w.message));
    }
}

/// Keeps one record per line: tabs, control characters, and whatever some
/// program takes for the end of a line are escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}
