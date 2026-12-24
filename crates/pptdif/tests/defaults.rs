//! What a file says already without saying it is no difference when another
//! one writes it out: a default of an attribute, `true` for `1`, a run that
//! isn't bold, a line without a dash.

mod common;

use common::{assert_mirrors, compare, count, edited, read, said};
use pptdif::model::Presentation;
use pptdif_fixtures::{RawDeck, RawSlide, everything, members, placeholder_def, stored, table};

/// The defaults and the attributes that are true or false, taken from the
/// schemas and written apart from what the reader goes by.
const SCHEMA: &str = include_str!("defaults.txt");

/// The attributes of `element` in [`SCHEMA`], each with its default.
fn attributes(element: &str) -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
    let name = if element.starts_with("lvl") { "lvlNpPr" } else { element }.to_owned();
    let lines = SCHEMA.lines().filter_map(|line| line.split_once(": "));
    lines
        .filter(move |(elements, _)| elements.split(' ').any(|e| e == name))
        .flat_map(|(_, attributes)| attributes.split_whitespace())
        .map(|a| a.split_once('=').map_or((a, None), |(name, value)| (name, Some(value))))
}

/// The part with every attribute that `written` takes written out where an
/// element leaves it out, and with `true` and `false` where it says `1` and
/// `0`. Each place is named to `written` as `element@attribute`.
fn spelled_out(xml: &str, written: &mut dyn FnMut(&str) -> bool) -> String {
    let mut out = String::new();
    for (i, piece) in xml.split('<').enumerate() {
        let (tag, rest) = piece.split_once('>').unwrap_or((piece, ""));
        let name = tag.split([' ', '/', '\n', '\r', '\t']).next().unwrap();
        let mut tag = tag.to_owned();
        if let Some(element) = name.strip_prefix("a:").or_else(|| name.strip_prefix("p:")) {
            for (attribute, default) in attributes(element) {
                let place = format!("{element}@{attribute}");
                let has = |value: &str| format!(r#" {attribute}="{value}""#);
                if !tag.contains(&format!(" {attribute}=")) {
                    if let Some(default) = default.filter(|_| written(&place)) {
                        tag.insert_str(name.len(), &has(default));
                    }
                } else if default.is_none_or(|d| d == "true" || d == "false") && written(&place) {
                    tag = tag.replace(&has("1"), &has("true")).replace(&has("0"), &has("false"));
                }
            }
        }
        out.push_str(if i == 0 { "" } else { "<" });
        out.push_str(&tag);
        out.push_str(if piece.contains('>') { ">" } else { "" });
        out.push_str(rest);
    }
    out
}

/// The deck with what `written` takes written out in all its parts.
fn all_spelled_out(deck: &[(String, Vec<u8>)], written: &mut dyn FnMut(&str) -> bool) -> Presentation {
    let parts = ["ppt/slides/", "ppt/slideLayouts/", "ppt/slideMasters/", "ppt/theme/theme"];
    let mut deck = deck.to_vec();
    for (name, content) in &mut deck {
        let whole = name.contains("/_rels/") || name.contains("themeOverride");
        if (parts.iter().any(|p| name.starts_with(p))
            || name == "ppt/presentation.xml"
            || name == "ppt/tableStyles.xml")
            && !whole
        {
            *content = spelled_out(std::str::from_utf8(content).unwrap(), written).into_bytes();
        }
    }
    pptdif::read_bytes(stored(&deck)).unwrap()
}

#[test]
fn a_default_written_out_is_no_difference() {
    let saved = |name: &str| std::fs::read(format!("{}/../../fixtures/powerpoint/{name}", env!("CARGO_MANIFEST_DIR")));
    let decks = [
        ("powerpoint-saved.pptx", saved("powerpoint-saved.pptx").unwrap()),
        ("powerpoint-styled.pptx", saved("powerpoint-styled.pptx").unwrap()),
        ("everything", everything().to_bytes()),
    ];
    for (name, bytes) in decks {
        let deck = members(&bytes);
        let read = pptdif::read_bytes(bytes).unwrap();
        let mut places = Vec::new();
        let all = all_spelled_out(&deck, &mut |place| {
            places.push(place.to_owned());
            true
        });
        places.sort_unstable();
        places.dedup();
        assert!(places.len() > 100, "{name} leaves out {places:?}");
        if count(&compare(&read, &all)) == 0 {
            continue;
        }
        // Which of them it is takes a comparison for each.
        let listed: Vec<_> = places
            .iter()
            .map(|place| (place, said(&compare(&read, &all_spelled_out(&deck, &mut |p| p == place)))))
            .filter(|(_, said)| !said.is_empty())
            .collect();
        panic!("{name} lists what it said already: {listed:#?}");
    }
}

const SLIDE: &str = "ppt/slides/slide1.xml";
const LAYOUT: &str = "ppt/slideLayouts/slideLayout2.xml";
const THEME: &str = "ppt/theme/theme1.xml";
const TABLE_STYLES: &str = "ppt/tableStyles.xml";

/// Three theme lines, the second one dashed.
const LINES: &str = r#"<a:fmtScheme name=""><a:lnStyleLst><a:ln w="6350" cap="flat"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="dash"/></a:ln></a:lnStyleLst></a:fmtScheme>"#;

/// A slide with a text box, a box that takes its look from the theme, a
/// placeholder, and a table, each with room for what a test writes there.
fn sheet() -> RawDeck {
    let boxed = |id: u32, properties: &str, style: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Box {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{properties}</p:spPr>{style}<p:txBody><a:bodyPr/><a:p><a:pPr/><a:r><a:rPr/><a:t>Phase one</a:t></a:r></a:p></p:txBody></p:sp>"#
        )
    };
    let style = r#"<p:style><a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="2"><a:schemeClr val="accent1"/></a:effectRef></p:style>"#;
    let body = r#"<p:sp><p:nvSpPr><p:cNvPr id="7" name="Body 6"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-GB"/><a:t>Phase two</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let cells = table(8, "Table 7", &[&["Item", "Cost"], &["Timber", "120"]]).replacen(
        "<a:tblPr/>",
        "<a:tblPr><a:tableStyleId>{AA}</a:tableStyleId></a:tblPr>",
        1,
    );
    let shapes = [&*boxed(5, "<!--plain-->", ""), &boxed(6, "<!--styled-->", style), body, &cells].concat();
    let placeholder = placeholder_def(3, "Body 2", ("body", 1), (0, 0, 914_400, 914_400), "");
    RawDeck::new()
        .layout_shapes(1, &placeholder.replace("</p:spPr>", "<!--lent--></p:spPr>"))
        .theme("Plain", LINES)
        .text_part(
            "ppt/tableStyles.xml",
            r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{AA}"><a:tblStyle styleId="{AA}" styleName="Plain"><a:wholeTbl><a:tcStyle><a:tcBdr><a:left><a:ln w="12700" cmpd="sng"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></a:left></a:tcBdr></a:tcStyle></a:wholeTbl></a:tblStyle></a:tblStyleLst>"#,
        )
        .presentation_rel("tableStyles", "tableStyles.xml")
        .slide(RawSlide::new(1, &shapes))
}

/// What a comparison says of `written` in the place of `from` on the slide,
/// in a deck with these other `edits` on both sides.
fn listed(edits: &[(&str, &str, &str)], from: &str, written: &str) -> Vec<String> {
    let with = |edits: &[(&str, &str, &str)]| pptdif::read_bytes(edited(&sheet(), edits)).unwrap();
    let (a, b) = (with(edits), with(&[edits, &[(SLIDE, from, written)]].concat()));
    assert_mirrors(&a, &b);
    said(&compare(&a, &b))
}

const RED: &str = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;

#[test]
fn text_pasted_with_its_source_formatting_says_no_more_than_it_shows() {
    let run = r#"<a:rPr kumimoji="0" b="0" i="0" u="none" strike="noStrike" kern="0" cap="none" spc="0" normalizeH="0" baseline="0"><a:ln><a:noFill/></a:ln><a:effectLst/><a:uLnTx/><a:uFillTx/></a:rPr>"#;
    assert_eq!(listed(&[], "<a:rPr/>", run), [""; 0]);
    let paragraph = r#"<a:pPr marL="0" marR="0" indent="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" fontAlgn="auto" latinLnBrk="0" hangingPunct="1"><a:lnSpc><a:spcPct val="100000"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef><a:spcAft><a:spcPct val="0"/></a:spcAft><a:buClrTx/><a:buSzTx/><a:buFontTx/><a:buNone/><a:tabLst/></a:pPr>"#;
    assert_eq!(listed(&[], "<a:pPr/>", paragraph), [""; 0]);
    // What does show is said, beside what it was.
    assert_eq!(listed(&[], "<a:rPr/>", r#"<a:rPr b="1" u="none"/>"#), [r#"format bold: "0" => "1""#]);
    let outlined = format!(r#"<a:rPr><a:ln cap="flat">{RED}</a:ln></a:rPr>"#);
    assert_eq!(listed(&[], "<a:rPr/>", &outlined).len(), 1);
}

#[test]
fn a_default_that_turns_something_off_is_a_difference() {
    // The layout makes its text bold, underlined, spaced, and lit.
    let list = r#"<a:lstStyle><a:lvl1pPr marL="228600"><a:spcBef><a:spcPts val="600"/></a:spcBef><a:buChar char="-"/><a:defRPr b="1" u="sng"><a:effectLst><a:glow rad="63500"/></a:effectLst></a:defRPr></a:lvl1pPr></a:lstStyle>"#;
    let layout = [(LAYOUT, "<a:lstStyle></a:lstStyle>", list)];
    let run = r#"<a:rPr lang="en-GB" b="0" i="0" u="none"><a:effectLst/></a:rPr>"#;
    let said = listed(&layout, r#"<a:rPr lang="en-GB"/>"#, run);
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!((&*said[0], &*said[2]), (r#"format bold: "1" => "0""#, r#"format underline: "sng" => "none""#));
    assert!(said[1].starts_with("format effects"), "{said:?}");
    let paragraph =
        r#"<a:p><a:pPr marL="0"><a:spcBef><a:spcPct val="0"/></a:spcBef><a:buNone/></a:pPr><a:r><a:rPr lang="en-GB"/>"#;
    let said = listed(&layout, r#"<a:p><a:r><a:rPr lang="en-GB"/>"#, paragraph);
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(said[2], r#"format spaceBefore: "spcPts(val=600){}" => "0""#);
}

#[test]
fn a_line_is_compared_as_it_is_drawn() {
    let plain = |line: &str| listed(&[(SLIDE, "<!--plain-->", "<a:ln/>")], "<a:ln/>", line);
    assert_eq!(plain(r#"<a:ln w="9525"><a:noFill/></a:ln>"#), [""; 0]);
    let red = format!(r#"<a:ln w="12700">{RED}</a:ln>"#);
    let full = format!(
        r#"<a:ln w="12700" cap="flat" cmpd="sng" algn="ctr">{RED}<a:prstDash val="solid"/><a:round/><a:headEnd type="none" w="lg"/><a:tailEnd/></a:ln>"#
    );
    let edits = [(SLIDE, "<!--plain-->", &*red)];
    assert_eq!(listed(&edits, &red, &full), [""; 0]);
    for other in ["<a:prstDash val=\"dash\"/>", "<a:miter lim=\"800000\"/>", "<a:headEnd type=\"triangle\"/>"] {
        assert_eq!(listed(&edits, &red, &red.replace("</a:ln>", &format!("{other}</a:ln>"))).len(), 1, "{other}");
    }
    assert_eq!(listed(&edits, &red, &red.replace("w=", "cap=\"rnd\" w=")).len(), 1);
}

#[test]
fn a_line_takes_from_the_theme_what_its_shape_leaves_out() {
    let line = |attributes: &str, inside: &str| format!("<a:ln{attributes}>{RED}{inside}</a:ln>");
    let base = line("", "");
    let edits = [(SLIDE, "<!--styled-->", &*base)];
    // The theme's first line is solid, flat, and half a point wide.
    let same = line(r#" w="6350" cap="flat" algn="ctr""#, r#"<a:prstDash val="solid"/>"#);
    assert_eq!(listed(&edits, &base, &same), [""; 0]);
    assert_eq!(listed(&edits, &base, &line("", r#"<a:prstDash val="dash"/>"#)).len(), 1);
    // The second one is dashed, so that a solid one draws otherwise.
    let dashed = [edits[0], (SLIDE, r#"<a:lnRef idx="1">"#, r#"<a:lnRef idx="2">"#)];
    assert_eq!(listed(&dashed, &base, &line("", r#"<a:prstDash val="dash"/>"#)), [""; 0]);
    let solid = line("", r#"<a:prstDash val="solid"/>"#);
    assert_eq!(listed(&dashed, &base, &solid).len(), 1);
    // The same where the theme has no such line, whatever PowerPoint does then.
    let unknown = [edits[0], (SLIDE, r#"<a:lnRef idx="1">"#, r#"<a:lnRef idx="7">"#)];
    assert_eq!(listed(&unknown, &base, &solid).len(), 1);
    // No line, no fill, and no effects turn off what the style gives.
    let nothing = "<a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst/>";
    assert_eq!(listed(&[], "<!--styled-->", nothing).len(), 3);
    assert_eq!(listed(&[], "<!--plain-->", nothing), [""; 0]);
    assert_eq!(listed(&[(THEME, "phClr", "tx1")], "<!--plain-->", nothing), [""; 0]);
}

#[test]
fn nothing_said_on_a_slide_or_a_layout_is_said_where_there_is_something() {
    let nothing = "<a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst/>";
    let something = format!(r#"{RED}<a:ln>{RED}</a:ln><a:effectLst><a:glow rad="63500"/></a:effectLst>"#);
    let body = "<p:spPr/><p:txBody>";
    let written = format!("<p:spPr>{nothing}</p:spPr><p:txBody>");
    assert_eq!(listed(&[], body, &written), [""; 0]);
    assert_eq!(listed(&[(LAYOUT, "<!--lent-->", &something)], body, &written).len(), 3);
    // On the layout itself.
    let with = |lent: &str| pptdif::read_bytes(edited(&sheet(), &[(LAYOUT, "<!--lent-->", lent)])).unwrap();
    assert_eq!(said(&compare(&read(&sheet()), &with(nothing))), [""; 0]);
    assert_eq!(count(&compare(&with(nothing), &with(&something))), 1);
    // A width is lent to a slide even where the layout draws no line.
    let wide = |w: u32| with(&format!(r#"<a:ln w="{w}"><a:noFill/></a:ln>"#));
    assert_eq!(count(&compare(&wide(6350), &wide(38100))), 1);
}

#[test]
fn a_cells_border_is_compared_as_it_is_drawn() {
    let last = "<a:t>120</a:t></a:r></a:p></a:txBody><a:tcPr/>";
    let border = |more: &str, inside: &str| {
        last.replace("<a:tcPr/>", &format!(r#"<a:tcPr><a:lnL w="12700"{more}>{RED}{inside}</a:lnL></a:tcPr>"#))
    };
    let plain = border("", "");
    let full = border(
        r#" cap="flat" cmpd="sng" algn="ctr""#,
        r#"<a:prstDash val="solid"/><a:round/><a:headEnd type="none" w="med" len="med"/><a:tailEnd type="none" w="med" len="med"/>"#,
    );
    let edits = [(SLIDE, last, &*plain)];
    assert_eq!(listed(&edits, &plain, &full), [""; 0]);
    assert_eq!(listed(&edits, &plain, &border("", r#"<a:prstDash val="dash"/>"#)).len(), 1);
    // The table's style has a left border, which a cell without one lacks.
    let none = last.replace("<a:tcPr/>", r#"<a:tcPr><a:lnL w="12700"><a:noFill/></a:lnL></a:tcPr>"#);
    assert_eq!(listed(&[], last, &none).len(), 1);
    // Where the style's borders are doubled, a single one says so.
    let doubled = [edits[0], (TABLE_STYLES, r#"cmpd="sng""#, r#"cmpd="dbl""#)];
    assert_eq!(listed(&doubled, &plain, &full).len(), 1);
    let themed = [
        edits[0],
        (TABLE_STYLES, "<a:left>", r#"<a:right><a:lnRef idx="2"><a:schemeClr val="tx1"/></a:lnRef></a:right><a:left>"#),
    ];
    assert_eq!(listed(&themed, &plain, &full).len(), 1);
}

#[test]
fn spellings_of_one_value_are_one_value() {
    let coloured = |colour: &str| {
        format!(r#"<a:solidFill><a:srgbClr val="{colour}"><a:alpha val="50%"/></a:srgbClr></a:solidFill>"#)
    };
    let (upper, lower) = (coloured("AB12CD"), coloured("ab12cd").replace("50%", "50000"));
    assert_eq!(listed(&[(SLIDE, "<!--plain-->", &upper)], &upper, &lower), [""; 0]);
    // What somebody typed stays what it is.
    let described = |text: &str| listed(&[], r#"name="Box 5""#, &format!(r#"name="Box 5" descr="{text}""#));
    assert_eq!(described("true"), [r#"shape altText: null => "true""#]);
    assert_eq!(described("50%"), [r#"shape altText: null => "50%""#]);
}
