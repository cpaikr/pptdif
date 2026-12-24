//! Nothing that differs between two decks goes unsaid.
//!
//! Each distinct place in the XML of five decks is changed on its own: an
//! attribute, a text, an element taken out. A comparison with the deck as it
//! was must say something, both ways round. What may stay unsaid is in
//! [`EXCUSED`], which is written apart from the list the reader goes by, so
//! neither can grow without the other.

mod common;

use std::collections::{BTreeMap, HashSet};

use common::{assert_mirrored, compare, count};
use pptdif::diff::SlidePair;
use pptdif::model::Presentation;
use pptdif_fixtures::{charts, everything, members, smartart, stored};

/// The kinds of parts whose places all count but for [`EXCUSED`], by what
/// their names hold.
const COUNTED: &[(&str, &str)] = &[
    ("ppt/presentation.xml", "presentation"),
    ("ppt/slides/slide", "slide"),
    ("ppt/slideLayouts/slideLayout", "layout"),
    ("ppt/slideMasters/slideMaster", "master"),
    ("ppt/theme/theme1.xml", "theme"),
    ("ppt/notesSlides/notesSlide", "notes"),
    ("ppt/comments/", "comments"),
    ("ppt/authors.xml", "authors"),
    ("ppt/commentAuthors.xml", "authors"),
    ("ppt/tableStyles.xml", "tableStyles"),
    ("ppt/charts/", "chart"),
    ("ppt/drawings/drawing", "chartDrawing"),
    ("ppt/theme/themeOverride", "themeOverride"),
    ("ppt/diagrams/data", "diagram"),
];

/// Parts that are compared as a whole so far: one change in each is enough.
const WHOLE: &[&str] = &["ppt/ink/", "ppt/activeX/activeX"];

/// Parts that don't count at all, each with the reason.
const UNCOUNTED_PARTS: &[(&str, &str)] = &[
    ("ppt/theme/theme2.xml", "how the notes pages look"),
    ("ppt/notesMasters/", "how the notes pages look"),
    ("ppt/handoutMasters/", "how handouts look"),
    ("ppt/tags/", "what an add-in noted for itself"),
    ("ppt/charts/style", "the preset of the gallery that the chart's look was picked from"),
    ("ppt/charts/colors", "the preset of the gallery that the chart's look was picked from"),
    ("ppt/diagrams/layout", "the definition of a layout that the data names"),
    ("ppt/diagrams/quickStyle", "the definition of a style that the data names"),
    ("ppt/diagrams/colors", "the definition of colours that the data names"),
    ("ppt/diagrams/drawing", "how PowerPoint drew the data by those definitions"),
    ("ppt/presProps.xml", "how the show runs and prints"),
    ("ppt/viewProps.xml", "how the window looked"),
    ("docProps/", "properties of the document"),
    ("[Content_Types].xml", "how the package is put together"),
];

/// Files that aren't XML and don't count, each with the reason.
const UNCOUNTED_FILES: &[(&str, &str)] = &[
    ("docProps/", "a picture of the first slide for the file manager"),
    ("ppt/fonts/", "an embedded font is cut down to the letters in use; which fonts are embedded counts"),
    (
        "ppt/drawings/vmlDrawing",
        "what PowerPoint 2007 draws; the picture of an object, or the picture and place of a control, that is there alone counts",
    ),
];

/// What may stay unsaid, and why. An entry is the end of a place:
/// `element@attribute`, `element#text`, `element` for one taken out, or
/// `element/` for one taken out that held nothing, each with as many of the
/// elements around it as it takes. `element/*` is everything in an element,
/// and the element. A kind of part before a colon limits an entry to that.
/// An element that holds nothing but what is excused is excused as well. An
/// entry that excuses nothing fails the test.
const EXCUSED: &[(&str, &[&str])] = &[
    (
        "an id, which only the file itself uses",
        &[
            "cNvPr@id",
            "creationId@id",
            "creationId@val",
            "modId@val",
            "rowId@val",
            "colId@val",
            "fld@id",
            "cTn@id",
            "section@id",
            "sldZmObj@cId",
            "zmPr@id",
            "compatExt/*",
            "sldId@id",
            "sldMasterId@id",
            "sldLayoutId@id",
            "oleObj@spid",
            "ext@uri",
            "themeFamily/*",
        ],
    ),
    ("language and proofing", &["@lang", "@altLang", "@dirty", "@err", "@smtClean", "@smtId", "@noProof", "@kumimoji"]),
    (
        "how the file was saved",
        &[
            "@removePersonalInfoOnSave",
            "@saveSubsetFonts",
            "@embedTrueTypeFonts",
            "@autoCompressPictures",
            "@compatMode",
            "@serverZoom",
            "@bookmarkIdSeed",
            "@Ignorable",
            "blip@cstate",
            "useLocalDpi@val",
        ],
    ),
    ("the paragraph mark's formatting shows on no text", &["endParaRPr/*"]),
    ("PowerPoint computes it", &["normAutofit@fontScale", "normAutofit@lnSpcReduction", "fld/t#text", "fld/t"]),
    ("a field's copy of what its paragraph says", &["fld/pPr/*"]),
    ("the formatting of a line break shows on no text", &["br/rPr/*"]),
    (
        "it matters while editing only",
        &[
            "spLocks/*",
            "picLocks/*",
            "graphicFrameLocks/*",
            "grpSpLocks/*",
            "cxnSpLocks/*",
            "cpLocks/*",
            "cNvSpPr@txBox",
            "cNvPicPr@preferRelativeResize",
            "sldGuideLst/*",
            "custDataLst/*",
            "ph@sz",
            "sldLayout@type",
            "sldLayout@matchingName",
            "@preserve",
            "@userDrawn",
        ],
    ),
    (
        "what a fill, a line, or an effect would be if the shape had one",
        &["hiddenFill/*", "hiddenLine/*", "hiddenEffects/*", "hiddenScene3d/*", "hiddenSp3d/*"],
    ),
    ("how it prints in black and white", &["@bwMode"]),
    ("it describes a font by other means than its name", &["@panose", "@pitchFamily", "@charset"]),
    ("a scheme's name; what it holds counts", &["clrScheme@name", "fontScheme@name", "fmtScheme@name"]),
    ("for shapes nobody has drawn yet", &["objectDefaults/*", "extraClrSchemeLst/"]),
    (
        "it is empty, which says no more than none does",
        &[
            "avLst/",
            "bodyPr/",
            "lstStyle/",
            "nvPr/",
            "spPr/",
            "tcPr/",
            "grpSpPr/",
            "cNvSpPr/",
            "cNvPicPr/",
            "cNvGrpSpPr/",
            "cNvGraphicFramePr/",
            "masterClrMapping/",
            "bgPr/effectLst/",
            "noAutofit/",
            "majorFont/ea",
            "majorFont/cs",
            "minorFont/ea",
            "minorFont/cs",
            "themeElements/",
            "txStyles/",
            "cNvCxnSpPr/",
            "chart: layout/",
            "chart: txPr/p/pPr/defRPr/",
            "chart: valScaling/",
            "diagram: bg/",
            "diagram: bg/effectLst/",
            "diagram: whole/",
            "diagram: prSet/",
        ],
    ),
    (
        "what a shape and its text are without being told so, where nothing says otherwise",
        &["slide: spPr/noFill/", "slide: lvl2pPr/buNone/", "slide: buClrTx/"],
    ),
    ("0, 0 is where something without a position is", &["xfrm/off", "xfrm/chOff"]),
    ("the group around all shapes of a slide", &["spTree/nvGrpSpPr/*", "spTree/grpSpPr/*"]),
    ("the position its placeholder has as well", &["slide: spPr/xfrm"]),
    ("a line that isn't drawn has no width", &["slide: spPr/ln@w"]),
    ("the top level is 0", &["layout: p/pPr", "master: p/pPr"]),
    ("a paragraph without text", &["blank/*"]),
    ("a color for a style that isn't there", &["style/noRef", "noRef/schemeClr@val"]),
    ("what readers that don't know the first choice get instead", &["Choice@Requires", "Fallback/*"]),
    ("what PowerPoint 2007 gets instead", &["forVml/*"]),
    ("the choice for PowerPoint 2007 says the same", &["AlternateContent/taken", "taken/oleObj", "taken/control"]),
    (
        "the picture an embedded object or a control shows, but for the picture itself",
        &[
            "oleObj/pic/nvPicPr/*",
            "oleObj/pic/spPr/xfrm/*",
            "oleObj/pic/spPr/prstGeom/*",
            "oleObj@imgW",
            "oleObj@imgH",
            "control/pic/spPr/prstGeom/*",
            "control@imgW",
            "control@imgH",
        ],
    ),
    (
        "the name a control has itself, and an id",
        &["control/pic/nvPicPr", "nvPicPr/cNvPr", "control/pic/nvPicPr/cNvPr@id"],
    ),
    ("a video is named twice", &["nvPr/videoFile"]),
    ("a slide names its comments, which compare themselves", &["commentRel", "sld/extLst", "sld/extLst/ext"]),
    ("a master's layouts name their master themselves", &["sldLayoutIdLst/sldLayoutId"]),
    ("a table style no table uses", &["unusedStyle: tblStyle/*"]),
    (
        "PowerPoint has definitions of its own for its table styles, and calls them something else in another language",
        &["tblStyleLst/tblStyle", "tblStyle@styleId", "tblStyle@styleName", "tblStyleLst@def"],
    ),
    (
        "an author goes by the name",
        &[
            "author@initials",
            "author@userId",
            "author@providerId",
            "cmAuthor@initials",
            "cmAuthor@clrIdx",
            "cmAuthor@lastIdx",
        ],
    ),
    (
        "when a comment was written, and where on the slide its marker is",
        &[
            "cm@id",
            "cm@idx",
            "cm@created",
            "cm@dt",
            "cm/pos/*",
            "reply@id",
            "reply@created",
            "sldMkLst/*",
            "deMkLst/*",
            "txMkLst/*",
            "tcMkLst/*",
            "trMkLst/*",
            "gridColMkLst/*",
            "threadingInfo@timeZoneBias",
        ],
    ),
    (
        "the look of the notes pages and of handouts",
        &[
            "notesSz@cx",
            "notesSz@cy",
            "notesMasterIdLst/*",
            "notesGuideLst/*",
            "handoutMasterIdLst/*",
            "notes: sp/nvSpPr/*",
        ],
    ),
    (
        "how notes are formatted, and the pictures and shapes on a notes page, but for their text",
        &["notes: p/pPr/*", "notes: r/rPr/*", "notes: pic/*", "notes: sp/spPr/*"],
    ),
    ("the slide's size says it", &["sldSz@type"]),
    (
        "the number, date, and picture of a notes page",
        &["notes: spTree/sp", "notes: sp/txBody", "notes: txBody/p", "notes: p/fld/*"],
    ),
    (
        "a number that only the chart itself uses",
        &[
            "axId/*",
            "crossAx/*",
            "ser/idx/*",
            "uniqueId/*",
            "txfldGUID/*",
            "axisId/*",
            "chart: axis@id",
            "series@uniqueId",
            "series@formatIdx",
        ],
    ),
    (
        "where in the workbook a chart has its figures from",
        &["chart: f/*", "chart: nf/*", "fullRef/*", "formulaRef/*", "levelRef/*"],
    ),
    ("how a chart prints", &["printSettings/*"]),
    ("the language of a chart's program", &["chartSpace/lang/*"]),
    ("only the rank of a series counts, and the last may have any number", &["ser/order", "ser/order@val"]),
    (
        "the points say how many there are, unless the last ones are empty",
        &["ptCount", "tx/strRef/strCache/ptCount@val", "dlblFieldTableCache/ptCount@val"],
    ),
    ("the cells of a name are in the order of the file", &["tx/strRef/strCache/pt@idx"]),
    ("dates count from 1900 where a chart doesn't say", &["chartSpace/date1904"]),
    (
        "labels that show nothing, as those of a plot without any, and the size that only a bubble has",
        &["barChart/dLbls", "barChart/dLbls/showBubbleSize"],
    ),
    ("the style that older versions get is the same by another number", &["chartSpace/AlternateContent/Choice"]),
    ("a title's text has it itself", &["title/tx/rich/p/pPr/defRPr@sz"]),
    (
        "the place on a chart that a shape's anchor gives in other units",
        &["chartDrawing: sp/spPr/xfrm/off/*", "chartDrawing: sp/spPr/xfrm/ext/*"],
    ),
    (
        "a number that only the SmartArt itself uses",
        &["cxn@modelId", "connectorPt@cxnId", "plainConnector@cxnId", "drawnPt@modelId"],
    ),
    (
        "a connector that nobody wrote on or changed the look of is where any two boxes are",
        &["plainConnector", "plainConnector@modelId", "cxn@parTransId", "cxn@sibTransId"],
    ),
    (
        "a shape that nobody changed is where the layout has it",
        &[
            "plainShape",
            "plainShape/prSet",
            "plainShape/prSet/presLayoutVars",
            "plainShape@modelId",
            "plainShape/prSet@presAssocID",
            "plainShape/prSet@presName",
        ],
    ),
    ("a shape says itself which box it is for", &["drawnCxn/*"]),
    ("only the rank of a box among those beside it counts", &["cxn@srcOrd", "cxn@destOrd"]),
    (
        "the layout notes it for itself",
        &[
            "prSet@presStyleLbl",
            "prSet@presStyleIdx",
            "prSet@presStyleCnt",
            "presLayoutVars/orgChart/*",
            "presLayoutVars/chPref/*",
            "presLayoutVars/animOne/*",
            "presLayoutVars/animLvl/*",
            "presLayoutVars/resizeHandles/*",
            "presLayoutVars/bulletEnabled/*",
        ],
    ),
    ("a SmartArt runs, and its boxes hang, as they do unless somebody chooses", &["dir/", "usualBranch"]),
    ("a box still waits for its text", &["prSet@phldr", "prSet@phldrT"]),
    (
        "where the gallery has the layout, the style, and the colours",
        &["prSet@loCatId", "prSet@qsCatId", "prSet@csCatId"],
    ),
    ("it leads to the drawing", &["dataModelExt/*"]),
];

/// A place in a part, and what stands there: the bytes of an attribute's
/// value, of a text, or of a whole element.
struct Spot {
    place: String,
    span: std::ops::Range<usize>,
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// What a point of a `SmartArt` is: a box, the whole, a connector, or a shape
/// that the layout draws, the last two apart where nobody did anything to them.
fn point_name(tag: &str, rest: &str) -> &'static str {
    let inside = rest.split("</dgm:pt>").next().unwrap_or_default();
    let has_looks = !inside.contains("<dgm:spPr/>") && !inside.contains("<dgm:spPr></dgm:spPr>");
    let set = [" cust", "<a:t>", "=\"rev\"", "<dgm:hierBranch val=\"r\""];
    let touched = has_looks || set.iter().any(|set| inside.contains(set));
    match tag {
        _ if tag.contains("type=\"doc\"") => "wholePt",
        _ if tag.contains("type=\"pres\"") => {
            if touched {
                "drawnPt"
            } else {
                "plainShape"
            }
        }
        _ if tag.contains("Trans\"") => {
            if touched {
                "connectorPt"
            } else {
                "plainConnector"
            }
        }
        _ => "pt",
    }
}

/// Every place of a part in the order of the file. The parts here are
/// written by PowerPoint or by hand: well formed, without entities that
/// matter or CDATA.
fn spots(xml: &str) -> Vec<Spot> {
    let mut out = Vec::new();
    let mut open: Vec<(String, usize)> = Vec::new();
    let path = |open: &[(String, usize)]| open.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join("/");
    let mut at = 0;
    while let Some(start) = xml[at..].find('<').map(|i| at + i) {
        let text = &xml[at..start];
        if !text.trim().is_empty() {
            out.push(Spot { place: format!("{}#text", path(&open)), span: at..start });
        }
        let end = start + xml[start..].find('>').expect("a tag ends") + 1;
        let tag = &xml[start + 1..end - 1];
        at = end;
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if tag.starts_with('/') {
            let (_, from) = open.last().expect("a tag was opened").clone();
            // `<a:lstStyle></a:lstStyle>` holds as little as `<a:lstStyle/>`.
            let bare =
                xml[from..start].find('>').is_some_and(|i| from + i + 1 == start && !xml[from..start].contains('='));
            out.push(Spot { place: format!("{}{}", path(&open), if bare { "/" } else { "" }), span: from..end });
            open.pop();
            continue;
        }
        let empty = tag.ends_with('/');
        let name = tag.split([' ', '/', '\n', '\r', '\t']).next().expect("a tag has a name");
        // A paragraph without text, a reference to no style, and what
        // PowerPoint takes of a block with a choice for PowerPoint 2007 have
        // names of their own here. The paragraph that only says how a text of
        // a chart is formatted is no such one, nor is its mark, where the
        // newer charts have the formatting.
        let formats = open.iter().any(|(name, _)| name == "txPr");
        let name_here = match local(name) {
            "endParaRPr" if formats && xml.contains("<cx:chartSpace") => "markRPr",
            "p" if !empty && !formats => {
                let inside = &xml[end..end + xml[end..].find("</a:p>").expect("a paragraph ends")];
                let says = inside.contains("<a:fld ") || inside.split("<a:t>").skip(1).any(|t| !t.starts_with('<'));
                if says { "p" } else { "blank" }
            }
            "lnRef" | "fillRef" | "effectRef" if tag.contains("idx=\"0\"") => "noRef",
            "pt" if name == "dgm:pt" => point_name(tag, if empty { "" } else { &xml[end..] }),
            "cxn" if tag.contains("type=\"pres") => "drawnCxn",
            "hierBranch" if tag.contains("\"init\"") => "usualBranch",
            "Choice" if tag.contains("Requires=\"v\"") => "forVml",
            "Fallback" if xml[..start].rsplit("Requires=").next().is_some_and(|c| c.starts_with("\"v\"")) => "taken",
            name => name,
        };
        open.push((name_here.to_owned(), start));
        // Attributes: `name="value"`.
        let mut rest = start + 1 + name.len();
        while let Some(eq) = xml[rest..end].find('=').map(|i| rest + i) {
            let quote = xml.as_bytes()[eq + 1] as char;
            let close = eq + 2 + xml[eq + 2..].find(quote).expect("a value ends");
            let attr = xml[rest..eq].trim();
            if !attr.starts_with("xmlns") {
                let name = if attr.starts_with("r:") { attr } else { local(attr) };
                out.push(Spot { place: format!("{}@{name}", path(&open)), span: eq + 2..close });
            }
            rest = close + 1;
        }
        if empty {
            // One that says nothing but its name may well be a default.
            let bare = if tag.contains('=') { "" } else { "/" };
            out.push(Spot { place: format!("{}{bare}", path(&open)), span: start..end });
            open.pop();
        }
    }
    out
}

impl Spot {
    /// An element taken out, not an attribute or a text changed.
    fn is_element(&self) -> bool {
        !self.place.contains(['@', '#'])
    }

    /// An attribute, a text, or an element without any.
    fn is_leaf(&self) -> bool {
        !self.is_element() || self.place.ends_with('/')
    }
}

/// Another value of the kind that stands there.
fn other_value(place: &str, value: &str) -> String {
    let is_length = ["@x", "@y", "@cx", "@cy", "@w", "@h"].iter().any(|end| place.ends_with(end));
    match value {
        "0" | "1" if is_length => "50800".to_owned(),
        "0" => "1".to_owned(),
        "1" => "0".to_owned(),
        "true" => "false".to_owned(),
        "false" => "true".to_owned(),
        _ if value.len() == 6 && value.chars().all(|c| c.is_ascii_hexdigit()) => {
            if value == "123456" {
                "654321".to_owned()
            } else {
                "123456".to_owned()
            }
        }
        _ => value.parse::<i64>().map_or_else(|_| format!("{value}x"), |n| (n * 2 + 50_800).to_string()),
    }
}

fn edited(xml: &str, spot: &Spot) -> String {
    let new = if spot.is_element() { String::new() } else { other_value(&spot.place, &xml[spot.span.clone()]) };
    [&xml[..spot.span.start], &new, &xml[spot.span.end..]].concat()
}

/// The entry of [`EXCUSED`] says that this place may stay unsaid.
fn excuses(entry: &str, kind: &str, place: &str) -> bool {
    let (part, entry) = entry.split_once(": ").unwrap_or((kind, entry));
    if part != kind {
        return false;
    }
    let at_name = |i: usize| i == 0 || entry.starts_with('@') || place.as_bytes()[i - 1] == b'/';
    match entry.strip_suffix("/*") {
        Some(element) => place.match_indices(element).any(|(i, _)| {
            let after = place[i + element.len()..].chars().next();
            at_name(i) && matches!(after, None | Some('/' | '@' | '#'))
        }),
        None => place.ends_with(entry) && at_name(place.len() - entry.len()),
    }
}

/// One edit to try: which deck and member, and where in it.
struct Try {
    deck: usize,
    member: usize,
    kind: &'static str,
    spot: Spot,
}

struct Deck {
    name: &'static str,
    members: Vec<(String, Vec<u8>)>,
    read: Presentation,
}

/// The places of the decks in [`decks`].
const SAVED: usize = 0;
const STYLED: usize = 1;
const EVERYTHING: usize = 2;
const CHARTS: usize = 3;
const SMARTART: usize = 4;

fn decks() -> Vec<Deck> {
    let saved = |name: &str| std::fs::read(format!("{}/../../fixtures/powerpoint/{name}", env!("CARGO_MANIFEST_DIR")));
    let one = |name, bytes: Vec<u8>| Deck { name, members: members(&bytes), read: pptdif::read_bytes(bytes).unwrap() };
    vec![
        one("powerpoint-saved.pptx", saved("powerpoint-saved.pptx").unwrap()),
        one("powerpoint-styled.pptx", saved("powerpoint-styled.pptx").unwrap()),
        one("everything", everything().to_bytes()),
        one("charts", charts().to_bytes()),
        one("smartart", smartart().to_bytes()),
    ]
}

fn is_a(name: &str, extension: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| e == extension)
}

/// The ids of the table styles that the tables in a part have.
fn style_ids(part: &[u8]) -> Vec<&str> {
    let xml = std::str::from_utf8(part).unwrap_or_default();
    xml.split("<a:tableStyleId>").skip(1).filter_map(|rest| rest.split('<').next()).collect()
}

/// Every edit to make: the first and the last of each distinct place in each
/// kind of part of a deck.
fn tries(decks: &[Deck]) -> Vec<Try> {
    let mut out = Vec::new();
    for (d, deck) in decks.iter().enumerate() {
        let used_styles: HashSet<&str> = deck.members.iter().flat_map(|(_, bytes)| style_ids(bytes)).collect();
        let mut places: BTreeMap<(&str, String), Vec<(usize, Spot)>> = BTreeMap::new();
        for (m, (name, bytes)) in deck.members.iter().enumerate() {
            let Ok(xml) = std::str::from_utf8(bytes) else { continue };
            if !is_a(name, "xml") || UNCOUNTED_PARTS.iter().any(|(part, _)| name.starts_with(part)) {
                continue;
            }
            if WHOLE.iter().any(|part| name.starts_with(part)) {
                let mut spots = spots(xml);
                spots.retain(Spot::is_leaf);
                let middle = spots.swap_remove(spots.len() / 2);
                out.push(Try { deck: d, member: m, kind: "whole", spot: middle });
                continue;
            }
            let kind = COUNTED.iter().find(|(part, _)| name.starts_with(part)).map(|(_, kind)| *kind);
            let kind = kind.unwrap_or_else(|| panic!("{}: does {name} count?", deck.name));
            // Taking the root out leaves no part. The id of a relationship
            // says nothing by itself: what it leads to has tests of its own.
            for spot in spots(xml).into_iter().filter(|s| s.place.contains(['/', '@', '#']) && !s.place.contains("@r:"))
            {
                let kind = match xml[..spot.span.end].rsplit_once("styleId=\"") {
                    Some((_, style)) if kind == "tableStyles" && !used_styles.contains(&style[..38]) => "unusedStyle",
                    _ => kind,
                };
                places.entry((kind, spot.place.clone())).or_default().push((m, spot));
            }
        }
        for ((kind, _), mut found) in places {
            let last = found.pop();
            let first = (!found.is_empty()).then(|| found.swap_remove(0));
            out.extend(first.into_iter().chain(last).map(|(member, spot)| Try { deck: d, member, kind, spot }));
        }
    }
    out
}

/// The slide that a part belongs to, by its place in the show: the slide's
/// own part, or one that its relationships name (notes, comments, a chart), or
/// those of such a part (a drawing on a chart).
/// The files of these decks are numbered in the order of the show.
fn slide_of(deck: &Deck, part: &str) -> Option<usize> {
    if part.starts_with("ppt/slideLayouts/") {
        return None;
    }
    let number = |name: &str| name.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok();
    let file = part.rsplit('/').next()?;
    number(part).or_else(|| {
        let names = |bytes: &[u8]| {
            let rels = std::str::from_utf8(bytes).unwrap();
            rels.contains(&format!("/{file}\""))
        };
        let holders = ["ppt/slides/_rels/", "ppt/charts/_rels/"];
        let (rels, _) = holders
            .iter()
            .find_map(|folder| deck.members.iter().find(|(name, bytes)| name.starts_with(folder) && names(bytes)))?;
        slide_of(deck, &rels.replace("_rels/", "").replace(".rels", ""))
    })
}

/// Whether the comparison of the deck with this edit made says anything, and
/// for a part of a slide, says it on that slide. An edit that leaves no deck
/// to read does not go unnoticed either.
fn is_said(deck: &Deck, member: usize, content: Vec<u8>) -> bool {
    let mut members = deck.members.clone();
    members[member].1 = content;
    let Ok(edited) = pptdif::read_bytes(stored(&members)) else { return true };
    let (there, back) = (compare(&deck.read, &edited), compare(&edited, &deck.read));
    assert_mirrored(&there, &back);
    match slide_of(deck, &deck.members[member].0) {
        None => count(&there) > 0,
        Some(n) => {
            let here = |p: &&SlidePair| [&p.base, &p.other].into_iter().flatten().any(|slide| slide.index == n);
            there.slides.iter().filter(here).any(|pair| !pair.changes.is_empty())
        }
    }
}

/// Walks the edits to one deck in parts of these kinds. The walks are tests of
/// their own, so that they run at the same time.
fn walk(deck: usize, kinds: impl Fn(&str) -> bool) {
    let decks = decks();
    let tries: Vec<Try> = tries(&decks).into_iter().filter(|t| t.deck == deck && kinds(t.kind)).collect();
    assert!(!tries.is_empty(), "there is nothing to edit");
    let deck = &decks[deck];
    let entries: Vec<&str> = EXCUSED.iter().flat_map(|(_, entries)| *entries).copied().collect();
    let (mut unsaid, mut left, mut broken) = (0, Vec::new(), Vec::new());
    for t in &tries {
        let xml = std::str::from_utf8(&deck.members[t.member].1).unwrap();
        let (kind, place) = (t.kind, &t.spot.place);
        match std::panic::catch_unwind(|| is_said(deck, t.member, edited(xml, &t.spot).into_bytes())) {
            Ok(true) => continue,
            Ok(false) => unsaid += 1,
            Err(_) => broken.push(place.as_str()),
        }
        // Or it holds nothing but what may stay unsaid.
        let within = |s: &Spot| s.is_leaf() && s.span.start >= t.spot.span.start && s.span.end <= t.spot.span.end;
        let mut inside = spots(xml).into_iter().filter(|s| t.spot.is_element() && !t.spot.is_leaf() && within(s));
        let is_excused = |place: &str| entries.iter().any(|entry| excuses(entry, kind, place));
        let holds_nothing = inside.next().is_some_and(|s| is_excused(&s.place) && inside.all(|s| is_excused(&s.place)));
        if !is_excused(place) && !holds_nothing {
            let here: String = xml[t.spot.span.start..].chars().take(120).collect();
            left.push(format!("{kind}: {place} ({}, {}: {here})", deck.name, deck.members[t.member].0));
        }
    }
    println!("{} edits, {unsaid} unsaid", tries.len());
    assert!(broken.is_empty(), "the comparison breaks a rule (see above) at:\n{}", broken.join("\n"));
    left.dedup();
    assert!(left.is_empty(), "{} places go unsaid:\n{}", left.len(), left.join("\n"));
}

fn is_chart(kind: &str) -> bool {
    matches!(kind, "chart" | "chartDrawing" | "themeOverride")
}

fn is_template(kind: &str) -> bool {
    matches!(kind, "master" | "layout")
}

#[test]
fn what_differs_in_the_saved_deck_is_said_or_excused() {
    walk(SAVED, |kind| !is_chart(kind) && !is_template(kind));
}

#[test]
fn what_differs_in_the_saved_masters_and_layouts_is_said_or_excused() {
    walk(SAVED, is_template);
}

#[test]
fn what_differs_in_the_saved_chart_is_said_or_excused() {
    walk(SAVED, is_chart);
}

#[test]
fn what_differs_in_the_styled_deck_is_said_or_excused() {
    walk(STYLED, |kind| !is_template(kind));
}

#[test]
fn what_differs_in_the_styled_masters_and_layouts_is_said_or_excused() {
    walk(STYLED, is_template);
}

#[test]
fn what_differs_in_the_deck_of_everything_is_said_or_excused() {
    walk(EVERYTHING, |_| true);
}

#[test]
fn what_differs_in_the_deck_of_charts_is_said_or_excused() {
    walk(CHARTS, |_| true);
}

#[test]
fn what_differs_in_the_deck_of_smartart_is_said_or_excused() {
    walk(SMARTART, |_| true);
}

/// An entry that excuses nothing would hide what goes missing later.
#[test]
fn every_excuse_is_needed() {
    let decks = decks();
    let parts: Vec<&str> = decks.iter().flat_map(|d| d.members.iter().map(|(name, _)| name.as_str())).collect();
    for (part, _) in UNCOUNTED_PARTS.iter().chain(UNCOUNTED_FILES) {
        assert!(parts.iter().any(|name| name.starts_with(part)), "no deck has {part}");
    }
    let tries = tries(&decks);
    let is_unsaid = |t: &&Try| {
        let deck = &decks[t.deck];
        let xml = std::str::from_utf8(&deck.members[t.member].1).unwrap();
        !is_said(deck, t.member, edited(xml, &t.spot).into_bytes())
    };
    let needed = |entry: &str| tries.iter().filter(|t| excuses(entry, t.kind, &t.spot.place)).any(|t| is_unsaid(&t));
    let entries = EXCUSED.iter().flat_map(|(_, entries)| *entries);
    let idle: Vec<&&str> = entries.filter(|entry| !needed(entry)).collect();
    assert!(idle.is_empty(), "these entries excuse nothing: {idle:?}");
}

/// The files in a deck that aren't XML, and what its links lead to.
#[test]
fn another_file_or_address_is_said() {
    for deck in decks() {
        for (m, (name, bytes)) in deck.members.iter().enumerate() {
            let mut edits: Vec<Vec<u8>> = Vec::new();
            if is_a(name, "rels") {
                let xml = std::str::from_utf8(bytes).unwrap();
                for (at, _) in xml.match_indices("TargetMode=\"External\"") {
                    let tag = xml[..at].rfind('<').unwrap();
                    let target = tag + xml[tag..].find("Target=\"").unwrap() + "Target=\"".len();
                    edits.push([&xml[..target], "x", &xml[target..]].concat().into_bytes());
                }
            } else if !is_a(name, "xml") && !UNCOUNTED_FILES.iter().any(|(file, _)| name.starts_with(file)) {
                edits.push([bytes.as_slice(), b"x"].concat());
            }
            for edit in edits {
                assert!(is_said(&deck, m, edit), "{}: {name} changed, and nothing is said", deck.name);
            }
        }
    }
}
