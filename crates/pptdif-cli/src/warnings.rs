//! What a result comes with a warning of, in the command line's words. The
//! library says what happened as data, which the report words for its own
//! readers.

use std::path::Path;

use pptdif::diff::Comparison;
use pptdif::html::{Images, NoImage, numbers};
use pptdif::model::Presentation;
use pptdif::views;
use serde::Serialize;

/// `code` is stable, the message is for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub code: &'static str,
    pub message: String,
    /// Which deck of a comparison it is about, `base` or `other`: none where it
    /// is about both, or where there is only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck: Option<&'static str>,
}

/// The two decks of a comparison, as the command line calls them.
const SIDES: [&str; 2] = ["base", "other"];

impl Warning {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), deck: None }
    }
}

pub fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// What messages call the two decks: their file names, and which side each is
/// where that doesn't tell them apart.
pub fn deck_names(files: [&str; 2]) -> [String; 2] {
    if files[0] == files[1] { SIDES.map(|side| format!("{} ({side})", files[0])) } else { files.map(str::to_owned) }
}

fn unread(deck: &Presentation) -> Option<String> {
    let parts = deck.unread.join(", ");
    (!parts.is_empty()).then(|| format!("pptdif does not compare what it cannot read: {parts}"))
}

/// Of a deck by itself: what could not be read, and what a view leaves out.
pub fn of_view(deck: &Presentation) -> Vec<Warning> {
    let left_out = views::not_shown(deck).join(", ");
    let left_out = (!left_out.is_empty())
        .then(|| format!("not shown here: {left_out}; `pptdif compare` lists them where they differ"));
    [unread(deck), left_out].into_iter().flatten().map(|message| Warning::new("not_compared", message)).collect()
}

/// Of a comparison: what was not compared, or not as closely as the rest.
pub fn of_comparison(comparison: &Comparison, decks: [&Presentation; 2], names: &[String; 2]) -> Vec<Warning> {
    let mut out = Vec::new();
    for ((side, name), deck) in SIDES.into_iter().zip(names).zip(decks) {
        let message = unread(deck).map(|message| format!("{name}: {message}"));
        out.extend(message.map(|m| Warning { deck: Some(side), ..Warning::new("not_compared", m) }));
    }
    for (happened, message) in [
        (
            comparison.fell_back,
            "slides, shapes, paragraphs, or table rows were too many to pair fully and were paired near their \
             positions; the best pairing may have been missed",
        ),
        (
            comparison.tables_by_text,
            "a table of more than a million cells was compared as a whole, not by cell: which of its cells differ is \
             not listed",
        ),
    ] {
        out.extend(happened.then(|| Warning::new("alignment_fallback", message)));
    }
    out
}

/// Of the slide images of a report, and of the folder that `left` names, where
/// the copies of the decks that were made for them could not be removed.
pub fn of_images(images: &Images, left: Option<&Path>, comparison: &Comparison, names: &[String; 2]) -> Vec<Warning> {
    let mut out = Vec::new();
    if !(images.base.is_empty() && images.other.is_empty()) {
        out.push(Warning::new("rendered_by_powerpoint", "changed slides are drawn as PowerPoint renders them"));
    }
    let why = match &images.why {
        Some(NoImage::NotWindows) => "slide images need PowerPoint, which runs on Windows only".to_owned(),
        Some(NoImage::NoPowerPoint) => "PowerPoint is not installed".to_owned(),
        Some(NoImage::TooLong(limit)) => {
            format!("PowerPoint did not finish within {} seconds (a dialog may be open in it)", limit.as_secs())
        }
        Some(NoImage::Busy) => {
            "PowerPoint did not answer, as it was busy or a dialog was open in it: close the dialog \
                                and run the command again"
                .to_owned()
        }
        Some(NoImage::Refused(said)) => format!("PowerPoint did not export them ({said})"),
        Some(NoImage::NoCopy(said)) => format!("no copy could be made for PowerPoint to open ({said})"),
        Some(NoImage::NoPowerShell(said)) => format!("PowerShell did not run ({said})"),
        None => "PowerPoint gave no image of them".to_owned(),
    };
    let missing = images.missing(comparison);
    if missing.iter().any(|slides| !slides.is_empty()) && missing == Images::wanted(comparison) {
        out.push(Warning::new("images_unavailable", format!("slides are drawn schematically: {why}")));
    } else {
        for ((side, name), slides) in
            SIDES.into_iter().zip(names).zip(&missing).filter(|(_, slides)| !slides.is_empty())
        {
            let (noun, verb) = if slides.len() == 1 { ("slide", "is") } else { ("slides", "are") };
            let message = format!("{noun} {} of {name} {verb} drawn schematically: {why}", numbers(slides));
            out.push(Warning { deck: Some(side), ..Warning::new("images_unavailable", message) });
        }
    }
    if let Some(folder) = left {
        let message = format!(
            "copies of the compared decks are left in {}, as PowerPoint holds them: close PowerPoint (in the Task \
             Manager where it has no window) and delete the folder, or leave that to the next report with slide images",
            folder.display()
        );
        out.push(Warning::new("copy_left_behind", message));
    }
    out
}

#[cfg(test)]
mod tests {
    use pptdif::diff::{self, CompareOptions};
    use pptdif::html::SlideImage;
    use pptdif_fixtures::{RawDeck, content_slide};

    use super::*;

    /// Each slide without an image is named, with its deck and the reason.
    #[test]
    fn what_was_not_drawn_is_said_by_deck() {
        let deck = |word: &str| {
            let slides =
                (1..=4).map(|n| content_slide(&format!("Title {n}"), &[&format!("{word} words of slide {n}")]));
            pptdif::read_bytes(slides.fold(RawDeck::new(), RawDeck::slide).to_bytes()).unwrap()
        };
        let comparison = diff::compare("a", &deck("Old"), "b", &deck("New"), CompareOptions::default());
        let names = deck_names(["v1.pptx", "v2.pptx"]);
        let said = |base: &[usize], other: &[usize], left: Option<&Path>| {
            let images = |slides: &[usize]| slides.iter().map(|&n| (n, SlideImage::default())).collect();
            let why = Some(NoImage::Refused("It is damaged".to_owned()));
            let images = Images { base: images(base), other: images(other), why };
            let warnings = of_images(&images, left, &comparison, &names);
            warnings.into_iter().map(|w| (w.code, w.message, w.deck)).collect::<Vec<_>>()
        };
        let drawn =
            || ("rendered_by_powerpoint", "changed slides are drawn as PowerPoint renders them".to_owned(), None);
        let without = |message: &str, deck| {
            ("images_unavailable", format!("{message}: PowerPoint did not export them (It is damaged)"), deck)
        };
        assert_eq!(said(&[1, 2, 3, 4], &[1, 2, 3, 4], None), [drawn()]);
        assert_eq!(said(&[], &[], None), [without("slides are drawn schematically", None)]);
        assert_eq!(
            said(&[1], &[1, 2, 4], None),
            [
                drawn(),
                without("slides 2-4 of v1.pptx are drawn schematically", Some("base")),
                without("slide 3 of v2.pptx is drawn schematically", Some("other")),
            ]
        );
        let left = said(&[1, 2, 3, 4], &[1, 2, 3, 4], Some(Path::new("/tmp/pptdif-images-1")));
        assert_eq!((left.len(), left[1].0), (2, "copy_left_behind"));
        assert!(left[1].1.contains("are left in /tmp/pptdif-images-1, as"), "{}", left[1].1);
    }
}
