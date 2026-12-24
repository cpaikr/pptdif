//! The XML of a part as the reader takes it, and the one rule for what it
//! has no field for.
//!
//! [`Source`] sees through the wrappers that only say who may read
//! something: markup compatibility blocks and extension lists. [`Node`] is
//! one element read whole. The reader takes from it what the model has a
//! field for, and [`rest`] files everything left by path and value, so
//! that a difference anywhere is a difference in the model. What doesn't
//! count is in [`UNCOUNTED`], apart from whole parts, which the reader
//! has a list of.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Bound;
use std::sync::{Arc, LazyLock};

use dif_core::align::fnv;
use dif_core::package::Relationships;
use dif_core::xml::{Element, Event, Parser};

use crate::Error;
use crate::model::{Format, Key};

/// What two decks may differ in without the comparison saying so, by
/// reason. An entry is an element (`creationId`), an element inside another
/// (`fld/pPr`), an attribute (`@lang`), or an attribute of one element
/// (`cNvPr@id`). `comparing.md` tells users the same in their words, and
/// `tests/unsaid.rs` holds a list of its own against this one.
///
/// Five things need no entry, since they never get this far: what a markup
/// compatibility block has besides the choice [`Source`] takes, which says
/// the same to other readers; an extension's `uri`, which names what the
/// extension holds; what the list of comment authors has besides names
/// (initials, colours, accounts); the table style that new tables get; and
/// everything on a notes page but its text: how that is formatted, and the
/// page's pictures and shapes. Parts that aren't read at all are on the
/// reader's list, `UNREAD`.
pub(crate) const UNCOUNTED: &[(&str, &[&str])] = &[
    (
        "ids, and what PowerPoint notes for itself",
        &[
            "cNvPr@id",
            "creationId",
            "modId",
            "rowId",
            "colId",
            "uniqueId",
            "fld@id",
            "cTn@id",
            "sldId@id",
            "sldMasterId@id",
            "sldLayoutId@id",
            "section@id",
            "custShow@id",
            "@bookmarkIdSeed",
            "@Ignorable",
            "oleObj@spid",
            "control@spid",
            "sldZmObj@cId",
            "zmPr@id",
            "commentRel",
            "compatExt",
            "dataModelExt",
            "themeFamily",
            "sldLayout@matchingName",
        ],
    ),
    (
        "how PowerPoint saves the file",
        &[
            "@removePersonalInfoOnSave",
            "@saveSubsetFonts",
            "@embedTrueTypeFonts",
            "@autoCompressPictures",
            "@compatMode",
            "@serverZoom",
            "blip@cstate",
            "useLocalDpi",
        ],
    ),
    (
        "language and proofing marks",
        &["@lang", "@altLang", "@dirty", "@err", "@smtClean", "@smtId", "@noProof", "@kumimoji", "lang"],
    ),
    ("the formatting of the paragraph mark, which nobody sees", &["endParaRPr"]),
    ("the formatting of a comment, which PowerPoint offers none for", &["cm/txBody", "reply/txBody"]),
    // A pin to a shape, text, or a table's cells is unverified; TODO.md.
    (
        "when a comment was written, and what it is pinned to: ids, and places in a text that move with each edit",
        &[
            "cm@id",
            "cm@created",
            "cm@dt",
            "reply@id",
            "reply@created",
            "cm/pos",
            "sldMkLst",
            "deMkLst",
            "txMkLst",
            "tcMkLst",
            "trMkLst",
            "gridColMkLst",
            "threadingInfo",
        ],
    ),
    ("the group around all shapes of a slide, which nobody can name", &["spTree/nvGrpSpPr"]),
    ("effects of a background, which has none: PowerPoint writes the list empty", &["bgPr/effectLst"]),
    (
        "the picture of an embedded object or a control, but for its image, crop, fill, and outline, and for the place and \
         name of a control, which has no frame",
        &["oleObj/pic", "oleObj@imgW", "oleObj@imgH", "control/pic", "control@imgW", "control@imgH"],
    ),
    ("how a chart prints", &["printSettings"]),
    (
        "the numbers that a chart's axes, series, and labels go by, which only the part itself uses",
        &["axId", "crossAx", "ser/idx", "axis@id", "axisId", "series@uniqueId", "series@formatIdx", "txfldGUID"],
    ),
    (
        "where in its workbook a chart has its figures from, which compare themselves",
        &[
            "strRef/f",
            "numRef/f",
            "multiLvlStrRef/f",
            "datalabelsRange/f",
            "dlblFTEntry/f",
            "txData/f",
            "strDim/f",
            "numDim/f",
            "strDim/nf",
            "numDim/nf",
            "fullRef",
            "formulaRef",
            "levelRef",
        ],
    ),
    (
        "the numbers that the parts of a SmartArt go by, and what its layout notes for itself",
        &[
            "pt@cxnId",
            "cxn@modelId",
            "cxn@destOrd",
            "cxn@presId",
            "prSet@presStyleLbl",
            "prSet@presStyleIdx",
            "prSet@presStyleCnt",
            "presLayoutVars",
        ],
    ),
    (
        "which boxes of a SmartArt still wait for their text, and what they show until then",
        &["prSet@phldr", "prSet@phldrT"],
    ),
    (
        "in which group of the gallery the layout, style, and colours of a SmartArt are",
        &["prSet@loCatId", "prSet@qsCatId", "prSet@csCatId"],
    ),
    ("a field's copy of paragraph properties, which its paragraph has itself", &["fld/pPr"]),
    ("what PowerPoint computes", &["normAutofit@fontScale", "normAutofit@lnSpcReduction"]),
    (
        "what matters only while editing: locks, guides, tags of add-ins",
        &[
            "spLocks",
            "picLocks",
            "grpSpLocks",
            "graphicFrameLocks",
            "cxnSpLocks",
            "cpLocks",
            "cNvSpPr@txBox",
            "cNvPicPr@preferRelativeResize",
            "sldGuideLst",
            "notesGuideLst",
            "custDataLst",
            "ph@sz",
            "sldLayout@type",
            "@preserve",
            "@userDrawn",
        ],
    ),
    (
        "what a shape would have if a fill, line, or effect it lacks were turned on",
        &["hiddenFill", "hiddenLine", "hiddenEffects", "hiddenScene3d", "hiddenSp3d"],
    ),
    ("how something prints in black and white", &["@bwMode"]),
    ("how a font is described, for a computer without it", &["@panose", "@pitchFamily", "@charset"]),
    ("the names of schemes, whose contents compare", &["clrScheme@name", "fontScheme@name", "fmtScheme@name"]),
    ("what is for shapes and slides not made yet", &["objectDefaults", "extraClrSchemeLst"]),
    ("the notes pages' and handouts' looks", &["notesSz", "notesMasterIdLst", "handoutMasterIdLst"]),
    ("the name of a slide size, which compares itself", &["sldSz@type"]),
    (
        "the data of an embedded font, cut down to the letters in use",
        &["regular@id", "bold@id", "italic@id", "boldItalic@id"],
    ),
];

/// What attributes say where they are left out, by element, as ECMA-376 has
/// it (part 1, and the schemas of part 4). One written out like this says
/// nothing, so [`settled_attribute`] leaves it out. Only what nothing else in
/// the file could give is here: an attribute that a layout, a list style, or
/// the theme may give as well has its default in `inherit.rs`, where it comes
/// last. An outline's own adjustments have defaults too, which are in no part
/// of a deck: writing one out counts.
const DEFAULTS: &[(&str, &str)] = &[
    // The deck, its pages, and their shapes.
    ("presentation", "conformance=transitional showSpecialPlsOnTitleSld=1 strictFirstAndLastChars=1"),
    ("photoAlbum", "bw=0 showCaptions=0 layout=fitToSlide frame=frameStyle1"),
    ("hf", "sldNum=1 hdr=1 ftr=1 dt=1"),
    ("bgPr", "shadeToTitle=0"),
    ("sld sldLayout", "showMasterPhAnim=1"),
    ("cNvPr", "descr= title= hidden=0"),
    ("nvPr", "isPhoto=0"),
    ("ph", "orient=horz hasCustomPrompt=0"),
    ("sp", "useBgFill=0 macro= textlink="),
    ("graphicFrame pic cxnSp", "macro="),
    ("oleObj control", "showAsIcon=0"),
    ("embed", "followColorScheme=none"),
    ("link", "updateAutomatic=0"),
    (
        "hlinkClick hlinkHover hlinkMouseOver",
        "invalidUrl= action= tgtFrame= tooltip= history=1 highlightClick=0 endSnd=0",
    ),
    ("snd wavAudioFile", "name="),
    ("buAutoNum", "startAt=1"),
    ("tblPr", "rtl=0"),
    ("tcTxStyle", "b=def i=def"),
    // Outlines, fills, pictures, and effects.
    ("xfrm", "rot=0 flipH=0 flipV=0"),
    ("path", "w=0 h=0 fill=norm stroke=1 extrusionOk=1"),
    ("headEnd tailEnd", "type=none w=med len=med"),
    ("srcRect fillRect tileRect fillToRect", "l=0 t=0 r=0 b=0"),
    ("alphaModFix", "amt=100000"),
    ("alphaOutset glow", "rad=0"),
    ("blur", "rad=0 grow=1"),
    ("clrChange", "useA=1"),
    ("hsl", "hue=0 sat=0 lum=0"),
    ("lum", "bright=0 contrast=0"),
    ("tint", "hue=0 amt=0"),
    ("relOff", "tx=0 ty=0"),
    ("innerShdw", "blurRad=0 dist=0 dir=0"),
    ("outerShdw", "blurRad=0 dist=0 dir=0 sx=100000 sy=100000 kx=0 ky=0 algn=b rotWithShape=1"),
    ("prstShdw", "dist=0 dir=0"),
    (
        "reflection",
        "blurRad=0 stA=100000 stPos=0 endA=0 endPos=100000 dist=0 dir=0 fadeDir=5400000 sx=100000 sy=100000 kx=0 \
         ky=0 algn=b rotWithShape=1",
    ),
    ("camera", "zoom=100000"),
    ("sp3d", "z=0 extrusionH=0 contourW=0 prstMaterial=warmMatte"),
    ("cell3D", "prstMaterial=plastic"),
    ("bevel bevelT bevelB", "w=76200 h=76200 prst=circle"),
    ("flatTx", "z=0"),
    // Transitions and animations.
    ("transition", "spd=fast advClick=1"),
    ("stSnd", "loop=0"),
    ("blinds checker comb randomBar", "dir=horz"),
    ("cover pull push wipe", "dir=l"),
    ("strips", "dir=lu"),
    ("cut fade", "thruBlk=0"),
    ("split", "orient=horz dir=out"),
    ("wheel", "spokes=4"),
    ("zoom", "dir=out"),
    ("cTn", "repeatCount=1000 spd=100000 accel=0 decel=0 autoRev=0"),
    ("iterate", "type=el backwards=0"),
    ("tav", "tm=indefinite fmla="),
    ("tmpl", "lvl=0"),
    ("cMediaNode", "vol=50000 mute=0 numSld=1 showWhenStopped=1"),
    ("audio", "isNarration=0"),
    ("video", "fullScrn=0"),
    ("bldP", "build=whole bldLvl=1 animBg=0 autoUpdateAnimBg=1 rev=0 advAuto=indefinite uiExpand=0"),
    ("bldDgm bldGraphic bldOleChart", "uiExpand=0"),
    ("bldOleChart bldChart", "bld=allAtOnce animBg=1"),
    ("chart", "seriesIdx=-1 categoryIdx=-1"),
    ("dgm", "bldStep=sp"),
    // Charts, in the attributes that the newer ones have, and shapes on them.
    ("chartSpace", "version=0.0 featureList= fallbackImg="),
    ("title", "pos=t align=ctr overlay=0"),
    ("legend", "pos=r align=ctr overlay=0"),
    ("series axis", "hidden=0"),
    ("valueColorPositions", "count=2"),
    ("sp", "fLocksText=1"),
    ("sp cxnSp pic graphicFrame", "fPublished=0"),
];

/// What the `val` of a chart's element is where it is left out, by the
/// elements it is on (part 1, 21.2.2). It is most of what such an element
/// says, so [`default_value`] has it filled in. An element that is not there
/// at all is another matter, which the standard leaves open.
const VALUES: &[(&str, &str)] = &[
    (
        "1",
        "applyToEnd applyToFront applyToSides auto autoCat autoTitleDeleted autoUpdate bubble3D chartObject data date1904 \
         delete dispEq dispNaAsBlank dispRSqr formatting invertIfNegative marker noEndCap noMultiLvlLbl overlay \
         plotVisOnly rAngAx roundedCorners selection showBubbleSize showCatName showDLblsOverMax showDataLabelsRange \
         showHorzBorder showKeys showLeaderLines showLegendKey showNegBubbles showOutline showPercent showSerName \
         showVal showVertBorder smooth userInterface varyColors wireframe",
    ),
    ("outer", "layoutTarget"),
    ("factor", "hMode wMode xMode yMode"),
    ("0", "firstSliceAng overlap rotX rotY"),
    ("100", "bubbleScale depthPercent hPercent lblOffset"),
    ("30", "perspective"),
    ("150", "gapDepth gapWidth"),
    ("area", "sizeRepresents"),
    ("10", "holeSize"),
    ("auto", "splitType"),
    ("75", "secondPieSize"),
    ("5", "size"),
    ("linear", "trendlineType"),
    ("2", "trendline/order period"),
    ("both", "errBarType"),
    ("fixedVal", "errValType"),
    ("clustered", "barChart/grouping bar3DChart/grouping"),
    ("standard", "grouping radarStyle"),
    ("marker", "scatterStyle"),
    ("col", "barDir"),
    ("box", "shape"),
    ("pie", "ofPieType"),
    ("cross", "majorTickMark minorTickMark"),
    ("nextTo", "tickLblPos"),
    ("days", "baseTimeUnit majorTimeUnit minorTimeUnit"),
    ("thousands", "builtInUnit"),
    ("minMax", "orientation"),
    ("r", "legendPos"),
    ("zero", "dispBlanksAs"),
];

/// What a chart's element inside `parent` says without a `val`.
pub(crate) fn default_value(parent: &str, element: &str) -> Option<&'static str> {
    static BY_ELEMENT: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
        VALUES.iter().flat_map(|(value, elements)| elements.split_whitespace().map(|e| (e, *value))).collect()
    });
    BY_ELEMENT.get(format!("{parent}/{element}").as_str()).or_else(|| BY_ELEMENT.get(element)).copied()
}

/// Sizes in a chart, which are whole percent with the sign and without it.
const WHOLE_PERCENT: &[&str] = &[
    "bubbleScale",
    "depthPercent",
    "gapDepth",
    "gapWidth",
    "hPercent",
    "holeSize",
    "lblOffset",
    "overlap",
    "secondPieSize",
];

/// [`DEFAULTS`] by attribute: the elements it is on, and the value there.
static DEFAULT_VALUES: LazyLock<HashMap<&'static str, Vec<(&'static str, &'static str)>>> = LazyLock::new(|| {
    let mut out: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    for (elements, attributes) in DEFAULTS {
        for (name, value) in attributes.split_whitespace().filter_map(|a| a.split_once('=')) {
            out.entry(name).or_default().extend(elements.split_whitespace().map(|element| (element, value)));
        }
    }
    out
});

/// Attributes that hold what somebody typed, or a program's text: they are
/// what they are, `true` or `50%` too.
const TYPED: &[&str] = &[
    "action",
    "by",
    "char",
    "descr",
    "fmla",
    "formatCode",
    "from",
    "invalEndChars",
    "invalidUrl",
    "invalStChars",
    "macro",
    "matchingName",
    "name",
    "phldrT",
    "progId",
    "styleName",
    "tgtFrame",
    "title",
    "to",
    "tooltip",
    "typeface",
];
/// Elements whose `val` does.
const TYPED_VALUES: &[&str] = &["desc", "strVal", "tag", "title"];

/// The value of an attribute without a namespace in the one way it compares:
/// `1` and `0` for yes and no, percentages in thousandths of a percent,
/// colours in capitals. `None` where it says what the attribute says when it
/// is left out.
pub(crate) fn settled_attribute(element: &str, name: &str, mut value: String) -> Option<String> {
    let typed = || TYPED.contains(&name) || (name == "val" && TYPED_VALUES.contains(&element));
    match value.as_str() {
        "true" if !typed() => "1".clone_into(&mut value),
        "false" if !typed() => "0".clone_into(&mut value),
        _ if value.ends_with('%') && WHOLE_PERCENT.contains(&element) => value.truncate(value.len() - 1),
        _ if value.ends_with('%') && !typed() => {
            let thousandths = value.trim_end_matches('%').parse::<f64>().map(|n| (n * 1000.0).round());
            if let Ok(n) = thousandths
                && n.abs() < 1e12
            {
                value = format!("{n}");
            }
        }
        _ if matches!((element, name), ("srgbClr", "val") | ("sysClr", "lastClr")) => value.make_ascii_uppercase(),
        _ => {}
    }
    let defaults = DEFAULT_VALUES.get(name);
    let is_default = defaults.is_some_and(|all| all.iter().any(|&(on, default)| on == element && default == value));
    (!is_default).then_some(value)
}

/// The entries by what they name, elements and attributes apart, each with
/// the elements it is limited to (`""` for none).
struct Lookup {
    elements: HashMap<&'static str, Vec<&'static str>>,
    attributes: HashMap<&'static str, Vec<&'static str>>,
}

static LOOKUP: LazyLock<Lookup> = LazyLock::new(|| {
    let mut lookup = Lookup { elements: HashMap::new(), attributes: HashMap::new() };
    for entry in UNCOUNTED.iter().flat_map(|(_, entries)| *entries) {
        if let Some((element, attribute)) = entry.split_once('@') {
            lookup.attributes.entry(attribute).or_default().push(element);
        } else {
            let (parent, element) = entry.split_once('/').unwrap_or(("", entry));
            lookup.elements.entry(element).or_default().push(parent);
        }
    }
    lookup
});

fn listed(table: &HashMap<&'static str, Vec<&'static str>>, name: &str, owner: &str) -> bool {
    table.get(name).is_some_and(|owners| owners.iter().any(|o| o.is_empty() || *o == owner))
}

/// The element `name` inside `parent` counts.
pub(crate) fn counts(parent: &str, name: &str) -> bool {
    !listed(&LOOKUP.elements, name, parent)
}

/// The attribute `name` of `element` counts.
pub(crate) fn attribute_counts(element: &str, name: &str) -> bool {
    !listed(&LOOKUP.attributes, name, element)
}

/// A running FNV-1a hash of text as it is written.
pub(crate) struct Hash(u64);

impl Hash {
    pub(crate) const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(crate) const fn finish(&self) -> u64 {
        self.0
    }
}

impl std::fmt::Write for Hash {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for byte in text.bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        Ok(())
    }
}

/// An open wrapper that [`Source`] doesn't show.
enum Wrapper {
    /// `mc:AlternateContent`, and which of its choices are still to take.
    Alternatives(Choices),
    /// An `extLst`, whose `ext` elements are wrappers too.
    Extensions,
    /// A choice taken, or one extension.
    Content,
    /// A choice taken that is for other programs.
    Foreign,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choices {
    /// The next one.
    Any,
    /// The next one that is not for other programs, since there is one.
    Own,
    /// None: one was taken.
    Done,
}

/// The parser of one part, with markup compatibility blocks and extension
/// lists seen through: what one choice and what an extension hold read as
/// children of the element around them. PowerPoint understands the first
/// choice, and later ones and the fallback repeat it for other readers
/// (observed only in `.thmx` files; TODO.md). A choice [`FOREIGN`] to it is
/// taken only where the block offers nothing else.
pub(crate) struct Source<'a> {
    parser: Parser<'a>,
    pub(crate) part: &'a str,
    pub(crate) rels: &'a Relationships,
    depth: usize,
    /// Open wrappers, each with the depth it opened at.
    wrappers: Vec<(usize, Wrapper)>,
}

/// The namespaces, by the prefixes everybody declares them with, that a
/// choice for other programs requires: VML, for PowerPoint 2007, and the
/// Mac's drawing. PowerPoint 2010 and later write an embedded object and a
/// control with its picture in the fallback alone.
const FOREIGN: [&str; 2] = ["v", "ma"];

fn is_foreign(choice: &Element) -> bool {
    choice.attr("Requires").is_some_and(|names| names.split_whitespace().any(|name| FOREIGN.contains(&name)))
}

impl<'a> Source<'a> {
    /// The part's text, its root (one of `names`) opened.
    pub(crate) fn open(
        text: &'a str,
        part: &'a str,
        rels: &'a Relationships,
        names: &[&str],
    ) -> Result<(Self, Element), Error> {
        let mut source = Self::unopened(text, part, rels);
        let root = source.parser.root(names)?;
        source.depth = 1;
        Ok((source, root))
    }

    /// The part's text from its start, whatever its root is.
    pub(crate) fn unopened(text: &'a str, part: &'a str, rels: &'a Relationships) -> Self {
        Self { parser: Parser::new(text, part), part, rels, depth: 0, wrappers: Vec::new() }
    }

    pub(crate) fn next(&mut self) -> Result<Event, Error> {
        loop {
            match self.parser.next()? {
                Event::Start(e) => {
                    let at = self.wrappers.len().checked_sub(1).filter(|&n| self.wrappers[n].0 == self.depth);
                    let around = at.map(|n| &self.wrappers[n].1);
                    let wrapper = match (e.name.as_str(), around) {
                        ("AlternateContent", _) => Some(Wrapper::Alternatives(Choices::Any)),
                        ("Choice" | "Fallback", Some(&Wrapper::Alternatives(choices))) => {
                            let foreign = is_foreign(&e);
                            let left = match choices {
                                Choices::Any if foreign && self.offers_more()? => Choices::Own,
                                Choices::Own if foreign => Choices::Own,
                                _ => Choices::Done,
                            };
                            self.wrappers[at.unwrap_or_default()].1 = Wrapper::Alternatives(left);
                            if choices == Choices::Done || left == Choices::Own {
                                self.parser.skip_element()?;
                                continue;
                            }
                            Some(if foreign { Wrapper::Foreign } else { Wrapper::Content })
                        }
                        ("extLst", _) => Some(Wrapper::Extensions),
                        ("ext", Some(Wrapper::Extensions)) => Some(Wrapper::Content),
                        _ => None,
                    };
                    self.depth += 1;
                    match wrapper {
                        Some(wrapper) => self.wrappers.push((self.depth, wrapper)),
                        None => return Ok(Event::Start(e)),
                    }
                }
                Event::End(name) => {
                    let wrapped = self.wrappers.last().is_some_and(|(depth, _)| *depth == self.depth);
                    self.depth = self.depth.saturating_sub(1);
                    if self.depth == 0 {
                        // The root's end: whatever else is there is damage,
                        // which the parser says.
                        while !matches!(self.parser.next()?, Event::Eof) {}
                    }
                    if !wrapped {
                        return Ok(Event::End(name));
                    }
                    self.wrappers.pop();
                }
                event => return Ok(event),
            }
        }
    }

    /// The block has, after the choice for other programs just started,
    /// something that is not for them. Not asked again inside such a choice,
    /// so a file of blocks inside blocks is read twice at most.
    fn offers_more(&self) -> Result<bool, Error> {
        if self.wrappers.iter().any(|(_, w)| matches!(w, Wrapper::Foreign)) {
            return Ok(false);
        }
        let mut ahead = self.parser.clone();
        ahead.skip_element()?;
        loop {
            match ahead.next()? {
                Event::Start(e) if is_foreign(&e) => ahead.skip_element()?,
                Event::Start(_) => loop {
                    match ahead.next()? {
                        Event::Start(_) => return Ok(true),
                        Event::End(_) | Event::Eof => break,
                        Event::Text(_) => {}
                    }
                },
                Event::End(_) | Event::Eof => return Ok(false),
                Event::Text(_) => {}
            }
        }
    }

    /// The next child of the element that is open, or `None` at its end.
    /// The caller reads a child to its end before it asks again.
    pub(crate) fn child(&mut self) -> Result<Option<Element>, Error> {
        loop {
            match self.next()? {
                Event::Start(e) => return Ok(Some(e)),
                Event::End(_) | Event::Eof => return Ok(None),
                Event::Text(_) => {}
            }
        }
    }

    /// The text of the element just started, through its end.
    pub(crate) fn text(&mut self) -> Result<String, Error> {
        self.depth -= 1;
        self.parser.text_until_end(&[])
    }
}

/// A file in the deck that is compared by its content: a picture, an
/// embedded object, a video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) part: String,
    pub(crate) content: FileContent,
    /// Named as an image, whose description is its hash alone.
    pub(crate) image: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileContent {
    Read {
        size: u64,
        hash: u64,
    },
    /// XML, by what in it counts. Its size says nothing: another program
    /// writes the same with other spaces.
    Xml {
        hash: u64,
    },
    /// The deck names it and doesn't hold it.
    Missing,
    /// It could not be read, which a warning says.
    Unread,
}

/// `5f3a90c1`: enough of a hash to tell two contents apart.
pub(crate) fn short(hash: u64) -> String {
    format!("{:08x}", hash >> 32)
}

/// `12,288 bytes, 5f3a90c1`: what tells two files of one name apart.
pub(crate) fn size_and_hash(size: u64, hash: u64) -> String {
    let digits = size.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{grouped} bytes, {}", short(hash))
}

impl std::fmt::Display for File {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self.part.rsplit('/').next().unwrap_or(&self.part);
        // The name is the file's own, which saving renumbers: only what kind
        // of file it is tells a person something.
        let kind = name.rsplit('.').next().unwrap_or(name);
        match self.content {
            FileContent::Read { hash, .. } | FileContent::Xml { hash } if self.image => write!(f, "image:{hash:016x}"),
            FileContent::Read { size, hash } => write!(f, "{kind}, {}", size_and_hash(size, hash)),
            FileContent::Xml { hash } => write!(f, "{kind}, {}", short(hash)),
            FileContent::Missing if self.image => write!(f, "{} (missing)", self.part),
            FileContent::Unread if self.image => write!(f, "{} (not read)", self.part),
            FileContent::Missing => write!(f, "{name}, missing"),
            FileContent::Unread => write!(f, "{name}, not read"),
        }
    }
}

/// What a relationship id stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// Something outside the deck.
    Address(String),
    /// A slide of this deck, by its place in the show from 1.
    Slide(usize),
    File(Arc<File>),
    /// A section or a custom show, by its name.
    Named(String),
    /// A part the reader opens for itself (a chart).
    Part(String),
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Address(address) => f.write_str(address),
            Self::Slide(n) => f.write_str(&Reference::Slide(*n).written()),
            Self::File(file) => file.fmt(f),
            Self::Named(name) | Self::Part(name) => f.write_str(name),
        }
    }
}

/// What stands in a value for something the file writes otherwise: a slide
/// or a shape that the file names by a number of its own, or that an
/// element is there which says nothing else. It stands between NUL
/// characters, which XML text cannot hold, so nothing in a file reads like
/// it. A slide or a shape compares by what it is: slide 7 of one deck and
/// slide 9 of the other are the same where the two are a pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reference {
    /// By its place in the show from 1.
    Slide(usize),
    /// By its `cNvPr` id.
    Shape(u32),
    /// An element with nothing in it.
    There,
    /// A list with nothing in it, which turns off what would be inherited.
    Empty,
}

impl Reference {
    pub(crate) fn written(self) -> String {
        match self {
            Self::Slide(n) => format!("\0slide:{n}\0"),
            Self::Shape(id) => format!("\0shape:{id}\0"),
            Self::There => THERE.to_owned(),
            Self::Empty => EMPTY.to_owned(),
        }
    }

    /// `value` with every reference in it replaced by what `name` says.
    pub(crate) fn resolve(value: &str, name: impl Fn(Self) -> String) -> String {
        let read = |piece: &str| match piece.split_once(':')? {
            ("slide", n) => n.parse().ok().map(Self::Slide),
            ("shape", id) => id.parse().ok().map(Self::Shape),
            ("is", "there") => Some(Self::There),
            ("is", "empty") => Some(Self::Empty),
            _ => None,
        };
        let pieces = value.split('\0').map(|piece| read(piece).map_or_else(|| piece.to_owned(), &name));
        if value.contains('\0') { pieces.collect() } else { value.to_owned() }
    }
}

const THERE: &str = "\0is:there\0";
const EMPTY: &str = "\0is:empty\0";

/// A value that only says that its element is there.
pub(crate) fn is_mark(value: &str) -> bool {
    matches!(value, THERE | EMPTY)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attribute {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) prefixed: bool,
    /// What the value stands for, where it is the id of a relationship.
    pub(crate) target: Option<Target>,
}

impl Attribute {
    fn shown(self) -> String {
        self.target.map_or(self.value, |t| t.to_string())
    }
}

/// An element read whole. Whoever reads it takes from it what the model has
/// a field for and hands what is left to [`rest`], so nothing is dropped on
/// the way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) name: String,
    pub(crate) attrs: Vec<Attribute>,
    pub(crate) children: Vec<Node>,
    pub(crate) text: String,
}

impl Node {
    pub(crate) fn named(name: &str) -> Self {
        Self { name: name.to_owned(), ..Self::default() }
    }

    /// An attribute that the reader makes of something else.
    pub(crate) fn attribute(name: &str, value: String) -> Attribute {
        Attribute { name: name.to_owned(), value, prefixed: false, target: None }
    }

    /// An element that [`rest`] files as this one value under its name.
    pub(crate) fn said(name: &str, value: &str) -> Self {
        Self { attrs: vec![Self::attribute("val", value.to_owned())], ..Self::named(name) }
    }

    /// Gives the element a value of its own, which [`rest`] files right under
    /// its path. That goes first: once something is below a path, it is taken.
    pub(crate) fn says(&mut self, value: &str) {
        self.attrs.insert(0, Self::attribute("val", value.to_owned()));
    }

    /// Takes an attribute without a namespace.
    pub(crate) fn attr(&mut self, name: &str) -> Option<String> {
        let at = self.attrs.iter().position(|a| a.name == name && !a.prefixed)?;
        Some(self.attrs.remove(at).shown())
    }

    /// Takes an attribute that reads as a number; any other is left for
    /// [`rest`].
    pub(crate) fn number<T: std::str::FromStr>(&mut self, name: &str) -> Option<T> {
        let at = self.attrs.iter().position(|a| a.name == name && !a.prefixed)?;
        let number = self.attrs[at].value.parse().ok()?;
        self.attrs.remove(at);
        Some(number)
    }

    /// Takes an attribute that says yes or no; any other is left for
    /// [`rest`].
    pub(crate) fn flag(&mut self, name: &str) -> Option<bool> {
        let at = self.attrs.iter().position(|a| a.name == name && !a.prefixed)?;
        let flag = match self.attrs[at].value.as_str() {
            "1" | "true" => true,
            "0" | "false" => false,
            _ => return None,
        };
        self.attrs.remove(at);
        Some(flag)
    }

    /// Takes a relationship id, as what it stands for (`None` in it where
    /// the part has no such relationship).
    pub(crate) fn target(&mut self, name: &str) -> Option<(String, Option<Target>)> {
        let at = self.attrs.iter().position(|a| a.name == name && a.prefixed)?;
        let attr = self.attrs.remove(at);
        Some((attr.value, attr.target))
    }

    /// Takes the first child of this name.
    pub(crate) fn child(&mut self, name: &str) -> Option<Self> {
        let at = self.children.iter().position(|c| c.name == name)?;
        Some(self.children.remove(at))
    }

    /// Takes the first child whose name is one of these.
    pub(crate) fn one_of(&mut self, names: &[&str]) -> Option<Self> {
        let at = self.children.iter().position(|c| names.contains(&c.name.as_str()))?;
        Some(self.children.remove(at))
    }

    /// Puts back a child that something was taken from, unless nothing that
    /// counts is left in it.
    pub(crate) fn put(&mut self, child: Self) {
        if !child.is_bare() {
            self.children.push(child);
        }
    }

    /// Holds nothing that counts.
    pub(crate) fn is_bare(&self) -> bool {
        self.text.trim().is_empty()
            && !self.attrs.iter().any(|a| attribute_counts(&self.name, &a.name))
            && !self.children.iter().any(|c| counts(&self.name, &c.name))
    }

    /// This element or one inside it has one of these names.
    pub(crate) fn has(&self, names: &[&str]) -> bool {
        names.contains(&self.name.as_str()) || self.children.iter().any(|c| c.has(names))
    }

    /// The element in one line, whatever the order of its attributes:
    /// `solidFill{schemeClr(val=accent2){lumMod(val=75000){}}}`.
    pub(crate) fn describe(&self) -> String {
        let mut out = String::new();
        self.describe_into(&mut out);
        out
    }

    /// What is inside, described like [`Self::describe`].
    pub(crate) fn describe_inside(&self) -> String {
        let mut out = String::new();
        self.describe_children(&mut out);
        out
    }

    fn describe_into(&self, out: &mut String) {
        out.push_str(&self.name);
        let mut attrs = self.describe_attrs();
        attrs.sort_unstable();
        if !attrs.is_empty() {
            let _ = write!(out, "({})", attrs.join(","));
        }
        out.push('{');
        self.describe_children(out);
        out.push('}');
    }

    fn describe_children(&self, out: &mut String) {
        let text = self.text.trim();
        if !text.is_empty() {
            let _ = write!(out, "{text:?}");
        }
        for child in self.children.iter().filter(|c| counts(&self.name, &c.name)) {
            child.describe_into(out);
        }
    }

    pub(crate) fn describe_attrs(&self) -> Vec<String> {
        let counting = self.attrs.iter().filter(|a| attribute_counts(&self.name, &a.name));
        counting.map(|a| describe_attribute(&a.name, &a.value, a.target.as_ref())).collect()
    }
}

/// `name=value`, the value quoted where it could be taken for more.
pub(crate) fn describe_attribute(name: &str, value: &str, target: Option<&Target>) -> String {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '#' | '%');
    match target {
        Some(target) => {
            let shown = target.to_string();
            if shown.contains([',', '(', ')', '{', '}', '"']) {
                format!("{name}={shown:?}")
            } else {
                format!("{name}={shown}")
            }
        }
        None if !value.is_empty() && value.chars().all(plain) => format!("{name}={value}"),
        None => format!("{name}={value:?}"),
    }
}

/// The longest path a value is filed under. An element deeper down is
/// described instead, so a path cannot grow with a hostile file's nesting.
const MAX_PATH: usize = 200;

/// A name nothing is filed under yet: `path`, then `path[2]`, `path[3]`, from
/// the position `from` on. Names are given in order, so the first free one is
/// found by halving: a file that repeats one a million times takes no longer
/// for each.
fn free(into: &Format, path: String, from: usize) -> Key {
    let taken = |key: &str| {
        let inside = format!("{key}.");
        let after = (Bound::Included(inside.as_str()), Bound::Unbounded);
        into.contains_key(key) || into.range::<str, _>(after).next().is_some_and(|(k, _)| k.starts_with(&inside))
    };
    if from <= 1 && !taken(&path) {
        return path.into();
    }
    let numbered = |n: usize| format!("{path}[{n}]");
    let start = from.max(2);
    if !taken(&numbered(start)) {
        return numbered(start).into();
    }
    let mut step = 1;
    while taken(&numbered(start + step)) {
        step *= 2;
    }
    let (mut last_taken, mut first_free) = (start + step / 2, start + step);
    while first_free - last_taken > 1 {
        let middle = usize::midpoint(last_taken, first_free);
        if taken(&numbered(middle)) { last_taken = middle } else { first_free = middle }
    }
    numbered(first_free).into()
}

/// Files one value under `path`, or under `path[2]` where that is taken.
pub(crate) fn file(into: &mut Format, path: String, value: String) {
    into.insert(free(into, path, 1), value);
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() { name.to_owned() } else { format!("{path}.{name}") }
}

/// The names in the file that readers of a comparison meet often, by what
/// they mean.
fn plain<'n>(parent: &str, name: &'n str) -> &'n str {
    match (parent, name) {
        ("cNvPr" | "control", "descr") => "altText",
        ("cNvPr" | "control", "title") => "altTitle",
        (_, "kern") => "kerning",
        (_, "effectLst") => "effects",
        (_, name) => name,
    }
}

/// Files what is left of `node` once its fields were taken: each attribute,
/// text, and child that counts, by its path below `path`. The one place
/// where something may be left out is [`UNCOUNTED`].
pub(crate) fn rest(into: &mut Format, path: &str, node: Node) {
    let Node { name: parent, attrs, children, text } = node;
    for attr in attrs {
        if attribute_counts(&parent, &attr.name) {
            // Many an element is only its `val`.
            let key = if attr.name == "val" && !path.is_empty() {
                path.to_owned()
            } else {
                join(path, plain(&parent, &attr.name))
            };
            file(into, key, attr.shown());
        }
    }
    let text = text.trim();
    if !text.is_empty() {
        let key = if path.is_empty() { "text" } else { path };
        file(into, key.to_owned(), text.to_owned());
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    for child in children {
        if !counts(&parent, &child.name) {
            continue;
        }
        if HOLDERS.contains(&child.name.as_str()) {
            rest(into, path, child);
            continue;
        }
        // A colour is one value, whichever way it is given.
        let color = COLORS.contains(&child.name.as_str());
        let key = join(path, if color { "color" } else { plain(&parent, &child.name) });
        let n = seen.entry(key.clone()).or_default();
        *n += 1;
        let key = free(into, key, *n);
        if color {
            into.insert(key, settled(child.describe()));
        } else {
            whole(into, &key, child);
        }
    }
}

const COLORS: &[&str] = &["srgbClr", "schemeClr", "sysClr", "prstClr", "hslClr", "scrgbClr"];

/// Elements of a timeline that only hold others: a path goes without them.
const HOLDERS: &[&str] = &["tnLst", "cTn", "childTnLst", "cBhvr", "tgtEl", "attrNameLst"];

/// Files an element under a path of its own: what it holds, or that it is
/// there.
fn whole(into: &mut Format, path: &str, node: Node) {
    if node.is_bare() {
        let there = if node.name.ends_with("Lst") { Reference::Empty } else { Reference::There };
        into.insert(path.to_owned().into(), there.written());
    } else if path.len() > MAX_PATH {
        into.insert(path.to_owned().into(), settled(node.describe()));
    } else {
        rest(into, path, node);
    }
}

/// The longest name kept whole of those that a file gives: a part of a
/// `SmartArt`, the figures of a chart. They are short, and a hostile one would
/// be repeated on every property below it.
const MAX_NAME: usize = 64;

/// A name the file gives something, or its hash where it is long.
pub(crate) fn given_name(name: String) -> String {
    if name.len() <= MAX_NAME { name } else { format!("{:016x}", fnv(&[name.as_bytes()])) }
}

/// The longest description kept whole. Placeholders copy what they
/// inherit, so a longer one is kept as its hash.
const MAX_DESCRIPTION: usize = 1024;

/// A description, or its hash where it is long.
pub(crate) fn settled(description: String) -> String {
    if description.len() <= MAX_DESCRIPTION {
        return description;
    }
    let name: String = description.chars().take_while(char::is_ascii_alphanumeric).take(32).collect();
    format!("{name}:{:016x}", fnv(&[description.as_bytes()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values of one name are filed under it and its positions, however many
    /// there are: a hostile file may repeat a name a million times.
    #[test]
    fn a_repeated_name_gets_its_positions() {
        let mut filed = Format::new();
        for n in 1..=10_000 {
            file(&mut filed, "odd".to_owned(), n.to_string());
        }
        assert_eq!(filed.len(), 10_000);
        for n in [2, 3, 4, 5, 9_999, 10_000] {
            assert_eq!(filed[format!("odd[{n}]").as_str()], n.to_string());
        }
        assert_eq!(filed["odd"], "1");
    }

    /// An entry that no deck of these tests has anything for would stand
    /// untested, and could leave out more than its reason says.
    #[test]
    fn every_uncounted_entry_has_an_example() {
        let saved = |name: &str| {
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/powerpoint");
            std::fs::read(format!("{folder}/{name}")).unwrap()
        };
        let decks = [
            saved("powerpoint-saved.pptx"),
            saved("powerpoint-styled.pptx"),
            pptdif_fixtures::everything().to_bytes(),
            pptdif_fixtures::charts().to_bytes(),
            pptdif_fixtures::smartart().to_bytes(),
        ];
        let unread = ["ppt/notesMasters/", "ppt/presProps", "ppt/viewProps", "ppt/theme/theme2", "docProps/"];
        let mut left: Vec<&str> = UNCOUNTED.iter().flat_map(|(_, entries)| *entries).copied().collect();
        for (name, bytes) in decks.iter().flat_map(|deck| pptdif_fixtures::members(deck)) {
            let is_xml = name.rsplit_once('.').is_some_and(|(_, extension)| extension == "xml");
            if !is_xml || name.starts_with('[') || unread.iter().any(|part| name.starts_with(part)) {
                continue;
            }
            let mut xml = Parser::new(std::str::from_utf8(&bytes).unwrap(), &name);
            let mut open: Vec<String> = Vec::new();
            loop {
                match xml.next().unwrap() {
                    Event::Start(e) => {
                        // Extension lists don't stand between two elements.
                        let around = open.iter().rev().find(|name| !matches!(name.as_str(), "ext" | "extLst"));
                        let around = around.map_or("", String::as_str);
                        left.retain(|entry| match entry.split_once('@') {
                            Some((element, attribute)) => {
                                !((element.is_empty() || element == e.name)
                                    && e.attrs.iter().any(|a| a.name == attribute))
                            }
                            None => match entry.split_once('/') {
                                Some((parent, element)) => !(parent == around && element == e.name),
                                None => *entry != e.name,
                            },
                        });
                        open.push(e.name);
                    }
                    Event::End(_) => {
                        open.pop();
                    }
                    Event::Text(_) => {}
                    Event::Eof => break,
                }
            }
        }
        assert!(left.is_empty(), "no deck has anything for {left:?}");
    }
}
