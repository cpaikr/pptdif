//! Formatting of text that didn't change.

use std::collections::BTreeSet;

use serde_json::json;

use super::objects::{changed, opt, side};
use super::{Change, Kind, Property, ShapeRef, Side, Work, diff_paragraphs};
use crate::model::{Format, LevelStyle, Levels, Paragraph, RunKind};

/// What the slide itself says about some text: the run's or paragraph's
/// own properties, then its shape's list style at that level. Inherited
/// formatting comes from the layout and master, which compare on their own.
fn local(own: &Format, style: Option<&Levels>, level: u8, pick: fn(&LevelStyle) -> &Format) -> Format {
    let mut out = own.clone();
    if let Some(l) = style.and_then(|s| s.get(usize::from(level).min(8))) {
        for (k, v) in pick(l) {
            out.entry(k).or_insert_with(|| v.clone());
        }
    }
    out
}

/// A paragraph as compared, one entry per character: the index of its run
/// (into the paragraph's written formats) and the format in effect. The
/// spans formats are compared over when the text itself did not change.
fn char_formats<'a>(p: &'a Paragraph, style: Option<&Levels>) -> (Vec<Format>, Vec<(char, usize, &'a Format)>) {
    static NONE: std::sync::LazyLock<Format> = std::sync::LazyLock::new(Format::new);
    let mut written = Vec::with_capacity(p.runs.len());
    let mut out = Vec::new();
    for (r, run) in p.runs.iter().enumerate() {
        written.push(local(&run.format, style, p.level, |l| &l.run));
        match &run.kind {
            RunKind::Text => out.extend(run.text.chars().map(|c| (c, r, &run.effective))),
            RunKind::Field(kind) => {
                // As `Paragraph::compared` writes a field.
                out.extend(format!("\0{kind}\0").chars().map(|c| (c, r, &run.effective)));
            }
            RunKind::Break => {
                written.pop();
                written.push(Format::new());
                out.push(('\n', r, &*NONE));
            }
        }
    }
    (written, out)
}

/// The effective properties to report: where what the slide writes differs
/// (or every one, when what the shape inherits changed), and the effective
/// values differ.
fn local_differences(wa: &Format, wb: &Format, ea: &Format, eb: &Format, inherited: bool) -> Vec<Property> {
    if !inherited && wa == wb {
        return Vec::new();
    }
    format_differences(ea, eb).into_iter().filter(|p| inherited || wa.get(p.name) != wb.get(p.name)).collect()
}

/// The properties two formats differ in.
fn format_differences(a: &Format, b: &Format) -> Vec<Property> {
    let keys: BTreeSet<&&'static str> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|k| a.get(**k) != b.get(**k))
        .map(|k| Property {
            name: k,
            base: opt(a.get(*k).map(String::as_str)),
            other: opt(b.get(*k).map(String::as_str)),
        })
        .collect()
}

/// Formatting changes on paragraphs whose text did not change (moved or
/// not), where what the slide writes differs, with the values in effect:
/// the
/// paragraph's own (level, alignment, bullet), then each stretch of
/// characters whose run formatting differs in the same way. A paragraph
/// whose text changed reports the text change only.
pub(super) fn text_format_changes(
    a: &[Paragraph],
    (ai, ra): (usize, &ShapeRef),
    b: &[Paragraph],
    (bi, rb): (usize, &ShapeRef),
    (sa, sb): (Option<&Levels>, Option<&Levels>),
    inherited: bool,
    work: &mut Work,
) -> Vec<Change> {
    let mut changes = Vec::new();
    for (_, i, j) in diff_paragraphs(a, b, work) {
        let (Some(i), Some(j)) = (i, j) else { continue };
        let (pa, pb) = (&a[i], &b[j]);
        // Unchanged text only, in place or moved: characters compare one by one.
        if pa.compared() != pb.compared() {
            continue;
        }
        let at = |slide, r: &ShapeRef, n: usize, text: String| Side {
            paragraph: Some(n + 1),
            text: Some(text),
            ..side(slide, r)
        };
        let written = |p: &Paragraph, s| local(&p.format, s, p.level, |l| &l.paragraph);
        let mut props = local_differences(&written(pa, sa), &written(pb, sb), &pa.effective, &pb.effective, inherited);
        if pa.level != pb.level {
            props.insert(0, Property { name: "level", base: json!(pa.level), other: json!(pb.level) });
        }
        if !props.is_empty() {
            changes.push(changed(Kind::Format, at(ai, ra, i, pa.text()), at(bi, rb, j, pb.text()), props));
        }
        // Stretches of characters with one difference between the sides.
        let ((wa, ca), (wb, cb)) = (char_formats(pa, sa), char_formats(pb, sb));
        let mut stretch: Option<(String, Vec<Property>)> = None;
        let flush = |stretch: &mut Option<(String, Vec<Property>)>, changes: &mut Vec<Change>| {
            if let Some((text, props)) = stretch.take() {
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    changes.push(changed(Kind::Format, at(ai, ra, i, text.clone()), at(bi, rb, j, text), props));
                }
            }
        };
        for ((c, ra_, ea), (_, rb_, eb)) in ca.iter().zip(&cb) {
            let diff = local_differences(&wa[*ra_], &wb[*rb_], ea, eb, inherited);
            match &mut stretch {
                Some((text, props)) if *props == diff => text.push(*c),
                _ => {
                    flush(&mut stretch, &mut changes);
                    if !diff.is_empty() {
                        stretch = Some((c.to_string(), diff));
                    }
                }
            }
        }
        flush(&mut stretch, &mut changes);
    }
    changes
}
