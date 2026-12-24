//! A deck of `SmartArt` that holds what the one PowerPoint saved for these
//! tests lacks: text at two levels, an assistant, boxes that somebody
//! coloured, resized, or gave a picture, and connectors with a text. The XML
//! follows ECMA-376 and `SmartArt` in public decks; no PowerPoint has saved
//! it.

use crate::{RawDeck, RawSlide, frame, rels, uri};

const NAMES: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
const DGM14: &str = r#"xmlns:dgm14="http://schemas.microsoft.com/office/drawing/2010/diagram""#;
const DSP: &str = r#"xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram""#;
const OFFICE_ART: &str = "urn:microsoft.com/office/officeart/2005/8";

/// A point of the tree: its type and its text.
fn point(id: &str, kind: &str, set: &str, looks: &str, text: &str) -> String {
    let kind = if kind.is_empty() { String::new() } else { format!(r#" type="{kind}""#) };
    format!(
        r#"<dgm:pt modelId="{id}"{kind}><dgm:prSet{set}</dgm:prSet><dgm:spPr>{looks}</dgm:spPr><dgm:t>{text}</dgm:t></dgm:pt>"#
    )
}

fn words(text: &str) -> String {
    format!(r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB"/><a:t>{text}</a:t></a:r></a:p>"#)
}

const NO_WORDS: &str = r#"<a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-GB"/></a:p>"#;

/// A shape that the layout draws for the point `of`.
fn drawn(id: &str, of: &str, called: &str, set: &str, looks: &str) -> String {
    format!(
        r#"<dgm:pt modelId="{id}" type="pres"><dgm:prSet presAssocID="{of}" presName="{called}" presStyleLbl="node1" presStyleIdx="0" presStyleCnt="4"{set}</dgm:prSet><dgm:spPr>{looks}</dgm:spPr></dgm:pt>"#
    )
}

/// `to` hangs below `from`, through the connectors `{to}p` and `{to}s`.
fn below(from: &str, to: &str, order: usize) -> String {
    format!(
        r#"<dgm:cxn modelId="{to}c" srcId="{from}" destId="{to}" srcOrd="{order}" destOrd="0" parTransId="{to}p" sibTransId="{to}s"/>"#
    )
}

fn connectors(to: &str) -> String {
    ["parTrans", "sibTrans"].map(|kind| connector(to, kind, "", NO_WORDS)).concat()
}

fn connector(to: &str, kind: &str, looks: &str, text: &str) -> String {
    let id = format!("{to}{}", &kind[..1]);
    point(&id, kind, ">", looks, text).replacen(" type=", &format!(r#" cxnId="{to}c" type="#), 1)
}

fn part(points: &str, connections: &str, after: &str, drawing: &str) -> String {
    format!(
        r#"<dgm:dataModel {NAMES}><dgm:ptLst>{points}</dgm:ptLst><dgm:cxnLst>{connections}</dgm:cxnLst>{after}<dgm:extLst><a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:dataModelExt {DSP} relId="{drawing}" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></a:ext></dgm:extLst></dgm:dataModel>"#
    )
}

fn whole(layout: &str, style: &str, colors: &str) -> String {
    let set = format!(
        r#" loTypeId="{OFFICE_ART}/layout/{layout}" loCatId="hierarchy" qsTypeId="{OFFICE_ART}/quickstyle/{style}" qsCatId="simple" csTypeId="{OFFICE_ART}/colors/{colors}" csCatId="accent1" phldr="0">"#
    );
    point("w", "doc", &set, "", NO_WORDS)
}

fn fill(rgb: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#)
}

/// The people of a harbour, its boxes not in the order they are drawn in.
fn people() -> String {
    let set = |value: &str| format!(" {value}>");
    let shadow = r#"<a:effectLst><a:outerShdw blurRad="50800" dist="38100"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#;
    let style = r#"><dgm:style><a:lnRef idx="2"><a:schemeClr val="accent3"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="lt1"/></a:fillRef><a:effectRef idx="1"><a:schemeClr val="accent3"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="dk1"/></a:fontRef></dgm:style>"#;
    let master = r#"<a:bodyPr vert="vert270" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle><a:lvl1pPr algn="r"><a:defRPr i="1"/></a:lvl1pPr></a:lstStyle><a:p><a:pPr><a:spcAft><a:spcPts val="600"/></a:spcAft></a:pPr><a:r><a:rPr lang="en-GB" sz="1800" b="1"><a:solidFill><a:srgbClr val="102030"/></a:solidFill></a:rPr><a:t>Harbour master</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:rPr lang="en-GB" sz="1800"><a:hlinkClick r:id="rIdPage"/></a:rPr><a:t>Runs the port</a:t></a:r></a:p>"#;
    let tagged = format!(
        r#"<dgm:extLst><a:ext uri="{{E40237B7-FDA0-4F09-8148-C483321AD2D9}}"><dgm14:cNvPr {DGM14} id="0" name="Photo" descr="A crane" title="Crane"><a:hlinkClick r:id="rIdPage"/></dgm14:cNvPr></a:ext></dgm:extLst></dgm:pt>"#
    );
    let rounded = format!(
        r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 20000"/></a:avLst></a:prstGeom>{}"#,
        fill("DDEEFF")
    );
    let picture = r#"<a:blipFill><a:blip r:embed="rIdCrane"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;
    let points = [
        whole("orgChart1", "simple1", "accent1_2"),
        point("riggers", "", r#" phldr="1" phldrT="[Text]">"#, "", &words("Riggers")),
        connectors("riggers"),
        point("master", "", style, &format!(r#"{}<a:ln w="25400"/>{shadow}"#, fill("FFCC00")), master),
        connectors("master"),
        point("clerk", "asst", r#" custT="1">"#, "", &words("Clerk")),
        connector("clerk", "parTrans", r#"<a:ln w="12700"/>"#, NO_WORDS),
        connector("clerk", "sibTrans", "", NO_WORDS),
        // One a newer PowerPoint wrote, with what older ones read instead.
        format!(
            r#"<mc:AlternateContent><mc:Choice {DGM14} Requires="dgm14">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
            point("crew", "", ">", "", &words("Crew")),
            point("crew", "", ">", "", &words("Crew, drawn the old way"))
        ),
        connector("crew", "parTrans", "", &words("sends")),
        connector("crew", "sibTrans", &fill("CCCCCC"), &words("then")),
        point("divers", "", ">", &fill("00AAFF"), &words("Divers")),
        connectors("divers"),
        point("open", "", r#" phldr="1" phldrT="[Name]">"#, &fill("EEEEEE"), NO_WORDS),
        connectors("open"),
        drawn(
            "s2",
            "master",
            "rootText",
            &set(
                r#"custAng="600000" custFlipVert="1" custFlipHor="1" custSzX="900000" custSzY="400000" custScaleX="120000" custScaleY="90000" custLinFactNeighborX="4000" custLinFactNeighborY="-3000""#,
            ),
            &rounded,
        ),
        drawn("s3", "master", "pictRect", r#" coherent3DOff="1">"#, picture).replace("</dgm:pt>", &tagged),
        drawn(
            "s1",
            "w",
            "hierChild1",
            r#"><dgm:presLayoutVars><dgm:orgChart val="1"/><dgm:chPref val="1"/><dgm:dir val="rev"/><dgm:animOne val="branch"/><dgm:animLvl val="lvl"/><dgm:resizeHandles/></dgm:presLayoutVars>"#,
            "",
        ),
        drawn("s4", "crew", "hierRoot2", r#"><dgm:presLayoutVars><dgm:hierBranch val="r"/></dgm:presLayoutVars>"#, ""),
        drawn(
            "s5",
            "divers",
            "hierRoot2",
            r#"><dgm:presLayoutVars><dgm:hierBranch val="init"/></dgm:presLayoutVars>"#,
            "",
        ),
        drawn("s6", "open", "rootText", &set(r#"custScaleX="150000""#), ""),
        drawn("s7", "clerkp", "Name1", &set(r#"custSzY="300000""#), ""),
    ];
    let connections = [
        below("crew", "riggers", 1),
        below("w", "master", 0),
        below("master", "crew", 1),
        below("master", "clerk", 0),
        below("crew", "divers", 0),
        below("master", "open", 2),
        r#"<dgm:cxn modelId="o1" type="presOf" srcId="master" destId="s2" srcOrd="0" destOrd="0" presId="urn:microsoft.com/office/officeart/2005/8/layout/orgChart1"/>"#.to_owned(),
        r#"<dgm:cxn modelId="o2" type="presParOf" srcId="s1" destId="s2" srcOrd="0" destOrd="0" presId="urn:microsoft.com/office/officeart/2005/8/layout/orgChart1"/>"#.to_owned(),
    ];
    let after = format!(
        r#"<dgm:bg>{}<a:effectLst/></dgm:bg><dgm:whole><a:ln w="9525">{}</a:ln>{shadow}</dgm:whole>"#,
        fill("FAFAFA"),
        fill("334455")
    );
    part(&points.concat(), &connections.concat(), &after, "rIdDraw")
}

/// Three steps in a row, as PowerPoint writes them where nobody touched any.
fn steps() -> String {
    let tasks = ["Survey", "Dredge", "Build"];
    let ids = ["a", "b", "c"];
    let boxes = ids.iter().zip(tasks).map(|(id, task)| point(id, "", ">", "", &words(task)) + &connectors(id));
    let connections: String = ids.iter().enumerate().map(|(n, id)| below("w", id, n)).collect();
    let points = whole("process1", "simple1", "colorful1") + &boxes.collect::<String>();
    part(&points, &connections, "<dgm:bg/><dgm:whole/>", "rIdDraw2")
}

/// A slide with a `SmartArt` of this data, and the parts that go with it.
fn slide(name: &str, n: usize, data: &str) -> RawSlide {
    let suffix = if n == 1 { String::new() } else { n.to_string() };
    let [dm, lo, qs, cs, draw] = ["rIdDm", "rIdLo", "rIdQs", "rIdCs", "rIdDraw"].map(|id| format!("{id}{suffix}"));
    let ids = format!(r#"<dgm:relIds {NAMES} r:dm="{dm}" r:lo="{lo}" r:qs="{qs}" r:cs="{cs}"/>"#);
    let definition = |root: &str| format!(r#"<dgm:{root} {NAMES} uniqueId="urn:example/{root}"/>"#).into_bytes();
    let file = |what: &str| format!("diagrams/{what}{n}.xml");
    RawSlide::new(1, &frame(4, name, uri::DIAGRAM, &ids))
        .part(&dm, "diagramData", &file("data"), data.as_bytes())
        .part(&lo, "diagramLayout", &file("layout"), &definition("layoutDef"))
        .part(&qs, "diagramQuickStyle", &file("quickStyle"), &definition("styleDef"))
        .part(&cs, "diagramColors", &file("colors"), &definition("colorsDef"))
        .part(&draw, "diagramDrawing", &file("drawing"), format!("<dsp:drawing {DSP}/>").as_bytes())
}

/// Two slides with a `SmartArt` each: one in which somebody changed what can
/// be changed, and one as it comes.
pub fn smartart() -> RawDeck {
    let links = [("rIdCrane", "image", "../media/crane.png"), ("rIdPage", "hyperlink", "https://example.com/port")];
    RawDeck::new()
        .slide(slide("People", 1, &people()).part("rIdImg", "image", "media/crane.png", b"a crane"))
        .slide(slide("Steps", 2, &steps()))
        .text_part(
            "ppt/diagrams/_rels/data1.xml.rels",
            &rels(&links).replace(r#"port""#, r#"port" TargetMode="External""#),
        )
}
