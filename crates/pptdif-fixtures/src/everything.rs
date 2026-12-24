//! One deck that holds what the decks PowerPoint saved for these tests
//! lack: backgrounds, transitions, links, effects, comments of both kinds,
//! embedded files and controls, zooms, and a full theme. It also has an
//! example of everything that doesn't count. The XML follows ECMA-376, the
//! documentation of PowerPoint's extensions, and what PowerPoint writes in
//! its own themes; no PowerPoint has saved this deck.

use crate::{NAMESPACES, RawDeck, RawSlide, chart_part, fade_in, frame, text_shape, uri};

const P188: &str = r#"xmlns:p188="http://schemas.microsoft.com/office/powerpoint/2018/8/main""#;
const P14: &str = r#"xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;
const A14: &str = r#"xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main""#;
const MC: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
const P15: &str = r#"xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main""#;
const MV: &str = r#"xmlns:mv="urn:schemas-microsoft-com:mac:vml""#;
const DGM: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;

const TEXT_STYLE: &str = r#"<a:lvl1pPr marL="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPct val="20000"/></a:spcBef><a:buFont typeface="Arial" panose="020B0604020202020204" pitchFamily="34" charset="0"/><a:buChar char="•"/><a:defRPr sz="1800" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl1pPr>"#;

fn theme() -> String {
    let color = |slot: &str, rgb: &str| format!(r#"<a:{slot}><a:srgbClr val="{rgb}"/></a:{slot}>"#);
    let slots = ["dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];
    let colors: String =
        slots.iter().enumerate().map(|(i, s)| color(s, &format!("{:06X}", 0x10_2030 * (i + 1)))).collect();
    let font = |name: &str, latin: &str| {
        format!(
            r#"<a:{name}><a:latin typeface="{latin}" panose="020F0302020204030204"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Hang" typeface="Nanum Gothic"/><a:font script="Jpan" typeface="Yu Gothic"/></a:{name}>"#
        )
    };
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let gradient = r#"<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="67000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"/></a:gs></a:gsLst><a:lin ang="5400000" scaled="0"/></a:gradFill>"#;
    let line = |w: u32| {
        format!(
            r#"<a:ln w="{w}" cap="flat" cmpd="sng" algn="ctr">{fill}<a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>"#
        )
    };
    let shadow = r#"<a:effectStyle><a:effectLst><a:outerShdw blurRad="57150" dist="19050" dir="5400000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="63000"/></a:srgbClr></a:outerShdw></a:effectLst></a:effectStyle>"#;
    let plain = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        r#"<a:clrScheme name="Harbour"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>{colors}</a:clrScheme><a:fontScheme name="Harbour">{}{}</a:fontScheme><a:fmtScheme name="Harbour"><a:fillStyleLst>{fill}{gradient}{fill}</a:fillStyleLst><a:lnStyleLst>{}{}{}</a:lnStyleLst><a:effectStyleLst>{plain}{plain}{shadow}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{gradient}</a:bgFillStyleLst></a:fmtScheme>"#,
        font("majorFont", "Georgia"),
        font("minorFont", "Calibri"),
        line(6350),
        line(12700),
        line(19050),
    )
}

fn theme_override() -> String {
    let theme = theme();
    let end = theme.find("<a:fontScheme").expect("the theme has fonts");
    format!(
        r#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{}</a:themeOverride>"#,
        &theme[..end]
    )
}

/// A shape of any kind of outline, given what comes inside each of its
/// parts.
fn shape(id: u32, name: &str, described: &str, properties: &str, body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"{described}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot="600000" flipH="1" flipV="1"><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm>{properties}</p:spPr>{body}</p:sp>"#
    )
}

/// Three shapes: one with everything a shape and its text box may have, one
/// with every way to format text, and one that takes its look from the theme.
fn shapes_slide() -> RawSlide {
    let effects = r#"<a:effectLst><a:glow rad="63500"><a:schemeClr val="accent2"><a:alpha val="40000"/></a:schemeClr></a:glow><a:innerShdw blurRad="63500" dist="50800" dir="13500000"><a:prstClr val="black"><a:alpha val="50000"/></a:prstClr></a:innerShdw><a:reflection blurRad="6350" stA="50000" endA="300" endPos="55000" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/><a:softEdge rad="12700"/></a:effectLst>"#;
    let depth = r#"<a:scene3d><a:camera prst="perspectiveFront" fov="2700000"><a:rot lat="300000" lon="600000" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="1200000"/></a:lightRig></a:scene3d><a:sp3d extrusionH="76200" contourW="12700" prstMaterial="metal"><a:bevelT w="114300" h="38100" prst="artDeco"/><a:extrusionClr><a:schemeClr val="accent1"/></a:extrusionClr><a:contourClr><a:srgbClr val="00FF00"/></a:contourClr></a:sp3d>"#;
    let line = r#"<a:ln w="28575" cap="rnd" cmpd="dbl"><a:solidFill><a:srgbClr val="1F3864"/></a:solidFill><a:prstDash val="dash"/><a:bevel/><a:headEnd type="oval" w="lg" len="lg"/><a:tailEnd type="triangle"/></a:ln>"#;
    let gradient = r#"<a:gradFill flip="none" rotWithShape="1"><a:gsLst><a:gs pos="0"><a:srgbClr val="FFFFFF"/></a:gs><a:gs pos="100000"><a:srgbClr val="336699"/></a:gs></a:gsLst><a:lin ang="2700000" scaled="1"/><a:tileRect/></a:gradFill>"#;
    let style = r#"<p:style><a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="2"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="3"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>"#;
    let hidden = format!(
        r#"<a:extLst><a:ext uri="{{AF507438-7753-43E0-B8FC-AC1667EBCBE1}}"><a14:hiddenEffects {A14}><a:effectLst><a:softEdge rad="12700"/></a:effectLst></a14:hiddenEffects></a:ext><a:ext uri="{{00000000-0000-0000-0000-000000000001}}"><a14:hiddenScene3d {A14}><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a14:hiddenScene3d></a:ext><a:ext uri="{{00000000-0000-0000-0000-000000000002}}"><a14:hiddenSp3d {A14} contourW="12700"/></a:ext></a:extLst>"#
    );
    let text_box = r#"<a:bodyPr rot="300000" spcFirstLastPara="1" vertOverflow="ellipsis" horzOverflow="clip" vert="vert270" wrap="none" lIns="36000" tIns="36000" rIns="36000" bIns="36000" numCol="2" spcCol="180000" rtlCol="1" fromWordArt="1" anchor="ctr" anchorCtr="1" forceAA="1" upright="1" compatLnSpc="1"><a:prstTxWarp prst="textWave1"><a:avLst><a:gd name="adj1" fmla="val 12500"/></a:avLst></a:prstTxWarp><a:normAutofit fontScale="92500" lnSpcReduction="10000"/></a:bodyPr>"#;
    let described = r#" descr="A round sign" title="Sign"><a:hlinkClick r:id="rIdSlide" action="ppaction://hlinksldjump" tooltip="Costs"/><a:hlinkHover r:id="rIdWeb"/>"#;
    let sign = shape(
        4,
        "Sign",
        described,
        &format!(
            r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst></a:prstGeom>{gradient}{line}{effects}{depth}"#
        ),
        &format!("<p:txBody>{text_box}<a:lstStyle/><a:p><a:r><a:t>Keep left</a:t></a:r></a:p></p:txBody>"),
    );
    let numbered = r#"<a:p><a:pPr marL="342900" indent="-342900" lvl="1" algn="just" rtl="0" fontAlgn="base"><a:lnSpc><a:spcPct val="110000"/></a:lnSpc><a:spcBef><a:spcPts val="600"/></a:spcBef><a:spcAft><a:spcPts val="300"/></a:spcAft><a:buClr><a:srgbClr val="C00000"/></a:buClr><a:buSzPct val="120000"/><a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod" startAt="3"/><a:tabLst><a:tab pos="914400" algn="r"/></a:tabLst></a:pPr>"#;
    let formatted = r#"<a:r><a:rPr kumimoji="1" lang="en-US" altLang="ko-KR" sz="2000" b="1" i="1" u="sng" strike="sngStrike" kern="1200" cap="small" spc="150" baseline="30000" noProof="1" dirty="0" err="1" smtId="4"><a:ln w="9525"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln><a:solidFill><a:srgbClr val="0070C0"/></a:solidFill><a:effectLst><a:outerShdw blurRad="38100" dist="38100" dir="2700000"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst><a:highlight><a:srgbClr val="FFFF00"/></a:highlight><a:uFill><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:uFill><a:latin typeface="Verdana"/><a:ea typeface="Batang"/><a:cs typeface="Tahoma"/><a:sym typeface="Symbol"/></a:rPr><a:t>Order the timber</a:t></a:r>"#;
    let linked = r#"<a:r><a:rPr><a:hlinkClick r:id="rIdWeb" tooltip="Supplier"/></a:rPr><a:t> from the supplier</a:t></a:r><a:r><a:rPr><a:hlinkClick r:id="rIdSlide" action="ppaction://hlinksldjump"/></a:rPr><a:t> as costed</a:t></a:r><a:r><a:rPr><a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/><a:hlinkMouseOver r:id="rIdWeb"/></a:rPr><a:t> here</a:t></a:r><a:r><a:rPr><a:hlinkClick r:id="" action="ppaction://customshow?id=0&amp;return=true"/></a:rPr><a:t> in short</a:t></a:r>"#;
    let pieces = r#"<a:br><a:rPr sz="1200"/></a:br><a:fld id="{5B4F1C2A-0000-4000-8000-000000000001}" type="datetime1"><a:rPr u="sng"/><a:pPr lvl="3"/><a:t>1/2/2026</a:t></a:fld>"#;
    let picture_bullet = r#"<a:p><a:pPr><a:buClrTx/><a:buSzPts val="1400"/><a:buFontTx/><a:buBlip><a:blip r:embed="rIdImg"/></a:buBlip></a:pPr><a:r><a:t>Check the delivery</a:t></a:r><a:endParaRPr sz="900"/></a:p>"#;
    let list = r#"<a:lstStyle><a:lvl2pPr marL="700000"><a:buNone/><a:defRPr i="1"><a:solidFill><a:srgbClr val="7030A0"/></a:solidFill></a:defRPr></a:lvl2pPr></a:lstStyle>"#;
    let words = shape(
        5,
        "Orders",
        ">",
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:pattFill prst="pct20"><a:fgClr><a:srgbClr val="FFFFFF"/></a:fgClr><a:bgClr><a:srgbClr val="DDDDDD"/></a:bgClr></a:pattFill>"#,
        &format!(
            r#"<p:txBody><a:bodyPr><a:spAutoFit/></a:bodyPr>{list}{numbered}{formatted}{linked}{pieces}</a:p>{picture_bullet}<a:p><a:pPr lvl="1"/><a:r><a:t>From stock</a:t></a:r></a:p></p:txBody>"#
        ),
    );
    let stamp = shape(
        6,
        "Stamp",
        ">",
        &format!(r#"<a:prstGeom prst="ellipse"/>{hidden}"#),
        &format!("{style}<p:txBody><a:bodyPr/><a:p><a:r><a:t>Paid</a:t></a:r></a:p></p:txBody>"),
    );
    RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Orders"), sign, words, stamp].concat())
        .external("rIdWeb", "hyperlink", "https://example.com/timber")
        .part("rIdImg", "image", "media/image1.png", b"a picture")
        .part("rIdSlide", "slide", "slides/slide3.xml", b"")
        .background(r#"<p:bg><p:bgPr shadeToTitle="1"><a:solidFill><a:srgbClr val="FFF2CC"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#)
        .settings(r#"<p:transition spd="slow" advClick="0" advTm="5000"><p:push dir="u"/><p:sndAc><p:stSnd loop="1"><p:snd r:embed="rIdSound" name="bell.wav"/></p:stSnd></p:sndAc></p:transition>"#)
        .part("rIdSound", "audio", "media/bell.wav", b"a bell")
        .settings(&fade_in(5))
}

fn table() -> String {
    let border = |side: &str, w: u32| {
        format!(
            r#"<a:{side} w="{w}" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:prstDash val="sysDash"/></a:{side}>"#
        )
    };
    let sides: String = ["lnL", "lnR", "lnT", "lnB", "lnTlToBr", "lnBlToTr"].iter().map(|s| border(s, 12700)).collect();
    let cell = |attrs: &str, text: &str, look: &str| {
        format!(
            "<a:tc{attrs}><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></a:txBody>{look}</a:tc>"
        )
    };
    let look = format!(
        r#"<a:tcPr marL="45720" marR="45720" marT="22860" marB="22860" vert="vert" anchor="ctr" anchorCtr="1" horzOverflow="overflow">{sides}<a:solidFill><a:srgbClr val="E2EFDA"/></a:solidFill></a:tcPr>"#
    );
    let linked = r#"<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:rPr b="1"><a:hlinkClick r:id="rIdWeb"/></a:rPr><a:t>Timber</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#;
    let rows = [
        format!(
            r#"<a:tr h="370840">{}{}</a:tr>"#,
            cell(r#" gridSpan="2""#, "Costs", &look),
            cell(r#" hMerge="1""#, "", "<a:tcPr/>")
        ),
        format!(r#"<a:tr h="370840">{linked}{}</a:tr>"#, cell("", "1,200", "<a:tcPr/>")),
    ]
    .concat();
    frame(
        4,
        "Costs table",
        uri::TABLE,
        &format!(
            r#"<a:tbl><a:tblPr firstRow="1" bandRow="1"><a:solidFill><a:srgbClr val="F8F8F8"/></a:solidFill><a:tableStyleId>{{11111111-2222-3333-4444-555555555555}}</a:tableStyleId></a:tblPr><a:tblGrid><a:gridCol w="1828800"/><a:gridCol w="914400"/></a:tblGrid>{rows}</a:tbl>"#
        ),
    )
}

const TABLE_STYLES: &str = r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{11111111-2222-3333-4444-555555555555}"><a:tblStyle styleId="{11111111-2222-3333-4444-555555555555}" styleName="Ledger"><a:wholeTbl><a:tcTxStyle b="off"><a:fontRef idx="minor"/><a:schemeClr val="dk1"/></a:tcTxStyle><a:tcStyle><a:tcBdr><a:left><a:ln w="6350"><a:solidFill><a:schemeClr val="dk1"/></a:solidFill></a:ln></a:left></a:tcBdr><a:fill><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:fill></a:tcStyle></a:wholeTbl><a:band1H><a:tcStyle><a:tcBdr/></a:tcStyle></a:band1H></a:tblStyle></a:tblStyleLst>"#;

const CHART_SHAPES: &str = r#"</c:chart><c:printSettings><c:headerFooter/><c:pageMargins b="0.75" l="0.7" r="0.7" t="0.75" header="0.3" footer="0.3"/><c:pageSetup/></c:printSettings><c:userShapes xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId1"/></c:chartSpace>"#;
/// The chart names the first, and nothing names the second.
const CHART_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes" Target="../drawings/drawing1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride" Target="../theme/themeOverride1.xml"/></Relationships>"#;
const CHART_DRAWING: &str = r#"<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing"><cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.1</cdr:y></cdr:from><cdr:to><cdr:x>0.3</cdr:x><cdr:y>0.2</cdr:y></cdr:to><cdr:sp><cdr:nvSpPr><cdr:cNvPr id="2" name="Note"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr/><cdr:txBody><a:bodyPr/><a:p><a:r><a:t>Estimate</a:t></a:r></a:p></cdr:txBody></cdr:sp></cdr:relSizeAnchor></c:userShapes>"#;

/// The picture of an object or a control, as PowerPoint 2010 and later write
/// it. That of a control says what the control is called and where it is.
fn preview(named: &str, image: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr {named}/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{image}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

/// An object or a control as PowerPoint 2010 and later write it: for
/// PowerPoint 2007, which reads VML, without its picture, and in the fallback
/// with it.
fn with_fallback(element: &str, spid: &str, attrs: &str, inner: &str, picture: &str) -> String {
    format!(
        r#"<mc:AlternateContent {MC}><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v"><p:{element} spid="{spid}" {attrs}>{inner}</p:{element}></mc:Choice><mc:Fallback><p:{element} {attrs}>{inner}{picture}</p:{element}></mc:Fallback></mc:AlternateContent>"#
    )
}

/// The VML drawing of the frames' slide, for PowerPoint 2007: a shape for
/// each object and control, with its picture. One that has a name keeps its
/// number apart from it, as every control does.
const VML: &str = r##"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:p="urn:schemas-microsoft-com:office:powerpoint"><o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="1"/></o:shapelayout><v:shape id="_x0000_s1026" type="#_x0000_t75" style="position:absolute"><v:imagedata o:relid="rId1" o:title=""/></v:shape><v:shape id="_x0000_s1027" type="#_x0000_t75" style="position:absolute"><v:imagedata o:relid="rId2" o:title=""/></v:shape><v:shape id="TextBox1" o:spid="_x0000_s1028" type="#_x0000_t201" style="position:absolute;left:1in;top:72pt;width:100pt;height:100pt"><![if gte mso 9]><v:imagedata o:relid="rId3" o:title=""/><![endif]></v:shape></xml>"##;
const VML_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image2.emf"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image3.emf"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image4.wmf"/></Relationships>"#;
const CONTROL: &str = r#"<ax:ocx xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ax:classid="{8BD21D10-EC42-11CE-9E0D-00AA006002F3}" ax:persistence="persistStreamInit" r:id="rId1"/>"#;
const CONTROL_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary" Target="activeX1.bin"/></Relationships>"#;

/// The control on the frames' slide, which stands after the shapes.
fn controls() -> String {
    let attrs = r#"name="TextBox1" r:id="rIdControl" imgW="914400" imgH="457200""#;
    let picture = preview(r#"id="9" name="TextBox1""#, "rIdTyped");
    format!("<p:controls>{}</p:controls>", with_fallback("control", "1028", attrs, "", &picture))
}

/// A table, a chart with a note of its own, `SmartArt`, a workbook as
/// PowerPoint 2010 embeds it, one as PowerPoint 2007 does, and a control.
fn frames_slide() -> RawSlide {
    let chart = frame(
        5,
        "Costs chart",
        uri::CHART,
        r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rIdChart"/>"#,
    );
    let diagram = frame(
        6,
        "Steps",
        uri::DIAGRAM,
        &format!(r#"<dgm:relIds {DGM} r:dm="rIdDm" r:lo="rIdLo" r:qs="rIdQs" r:cs="rIdCs"/>"#),
    );
    let object = frame(
        7,
        "Workbook",
        uri::OLE,
        &with_fallback(
            "oleObj",
            "_x0000_s1026",
            r#"name="Worksheet" showAsIcon="1" r:id="rIdOle" imgW="1270000" imgH="1270000" progId="Excel.Sheet.12""#,
            r#"<p:embed followColorScheme="full"/>"#,
            &preview(r#"id="0" name="""#, "rIdSheet"),
        ),
    )
    .replacen(
        r#"name="Workbook"/>"#,
        &format!(
            r#"name="Workbook"><a:extLst><a:ext uri="{{63B3BB69-23CF-44E3-9099-C40C66FF867C}}"><a14:compatExt {A14} spid="_x0000_s1026"/></a:ext></a:extLst></p:cNvPr>"#
        ),
        1,
    );
    let older = frame(
        8,
        "Older workbook",
        uri::OLE,
        r#"<p:oleObj spid="_x0000_s1027" name="Worksheet" r:id="rIdOlder" imgW="1270000" imgH="1270000" progId="Excel.Sheet.8"><p:embed/></p:oleObj>"#,
    );
    let part = |root: &str, inner: &str| format!("<dgm:{root} {DGM}{inner}</dgm:{root}>").into_bytes();
    RawSlide::new(
        1,
        &[text_shape(2, "Title 1", Some(("title", 0)), "Costs"), table(), chart, diagram, object, older].concat(),
    )
    .external("rIdWeb", "hyperlink", "https://example.com/timber")
    .part(
        "rIdChart",
        "chart",
        "charts/chart1.xml",
        chart_part(&["Q1", "Q2"], &[("Timber", &[10.0, 12.0])])
            .replace("</c:chart></c:chartSpace>", CHART_SHAPES)
            .as_bytes(),
    )
    .part(
        "rIdDm",
        "diagramData",
        "diagrams/data1.xml",
        &part(
            "dataModel",
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst><dgm:pt modelId="0" type="doc"><dgm:prSet loTypeId="urn:example/layout/steps" qsTypeId="urn:example/style/simple" csTypeId="urn:example/colors/plain"/></dgm:pt><dgm:pt modelId="1"><dgm:t><a:p><a:r><a:t>Survey</a:t></a:r></a:p></dgm:t></dgm:pt></dgm:ptLst><dgm:cxnLst><dgm:cxn modelId="2" srcId="0" destId="1" srcOrd="0" destOrd="0"/></dgm:cxnLst>"#,
        ),
    )
    .part(
        "rIdLo",
        "diagramLayout",
        "diagrams/layout1.xml",
        &part("layoutDef", r#" uniqueId="urn:example/layout/steps">"#),
    )
    .part(
        "rIdQs",
        "diagramQuickStyle",
        "diagrams/quickStyle1.xml",
        &part("styleDef", r#" uniqueId="urn:example/style/simple">"#),
    )
    .part(
        "rIdCs",
        "diagramColors",
        "diagrams/colors1.xml",
        &part("colorsDef", r#" uniqueId="urn:example/colors/plain">"#),
    )
    .part("rIdOle", "package", "embeddings/Workbook1.xlsx", b"a workbook")
    .part("rIdOlder", "oleObject", "embeddings/Workbook2.xls", b"an older workbook")
    .part("rIdSheet", "image", "media/image2.emf", b"a picture of the workbook")
    .part("rIdControl", "control", "activeX/activeX1.xml", CONTROL.as_bytes())
    .part("rIdTyped", "image", "media/image4.wmf", b"a picture of the control")
    .part("rIdVml", "vmlDrawing", "drawings/vmlDrawing1.vml", VML.as_bytes())
}

/// Pictures, a video, ink, a group, and a connector.
fn pictures_slide() -> RawSlide {
    let photo = r#"<p:pic><p:nvPicPr><p:cNvPr id="4" name="Photo" descr="The pier at noon"/><p:cNvPicPr preferRelativeResize="0"><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr userDrawn="1"/></p:nvPicPr><p:blipFill dpi="0" rotWithShape="1"><a:blip r:embed="rIdImg" r:link="rIdLinked" cstate="print"><a:alphaModFix amt="80000"/><a:duotone><a:prstClr val="black"/><a:schemeClr val="accent1"><a:tint val="45000"/></a:schemeClr></a:duotone><a:lum bright="20000" contrast="-20000"/></a:blip><a:srcRect l="10000" t="5000"/><a:stretch><a:fillRect r="1000"/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;
    let clip = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="5" name="Clip"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr/><p:nvPr><a:videoFile r:link="rIdVideo"/><p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media {P14} r:embed="rIdMedia"><p14:trim st="1000" end="2000"/></p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:prstGeom prst="rect"/></p:spPr></p:pic>"#
    );
    let ink = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice {P14} Requires="p14"><p:contentPart p14:bwMode="auto" r:id="rIdInk"><p14:nvContentPartPr><p14:cNvPr id="6" name="Ink 5"/><p14:cNvContentPartPr><a14:cpLocks {A14} noRot="1"/></p14:cNvContentPartPr><p14:nvPr/></p14:nvContentPartPr><p14:xfrm><a:off x="100000" y="100000"/><a:ext cx="200000" cy="200000"/></p14:xfrm></p:contentPart></mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        text_shape(6, "Ink 5", None, "")
    );
    let member =
        |id: u32, name: &str, x: i64| crate::placed_box(id, name, name, (x, 0, 400_000, 200_000), "<a:grpFill/>");
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="7" name="Labels" descr="Two labels"/><p:cNvGrpSpPr><a:grpSpLocks noChangeAspect="1"/></p:cNvGrpSpPr><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="3000000" y="3000000"/><a:ext cx="1000000" cy="200000"/><a:chOff x="0" y="0"/><a:chExt cx="1000000" cy="200000"/></a:xfrm><a:solidFill><a:srgbClr val="BDD7EE"/></a:solidFill></p:grpSpPr>{}{}</p:grpSp>"#,
        member(8, "North", 0),
        member(9, "South", 600_000)
    );
    let connector = r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="10" name="Connector 9"/><p:cNvCxnSpPr><a:cxnSpLocks noMove="1"/><a:stCxn id="8" idx="3"/><a:endCxn id="9" idx="1"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="100000" y="5000000"/><a:ext cx="500000" cy="0"/></a:xfrm><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>"#;
    let freeform = shape(
        11,
        "Outline",
        r#" hidden="1">"#,
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:pathLst><a:path w="100" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom><a:noFill/>"#,
        "",
    );
    RawSlide::new(
        0,
        &[
            text_shape(2, "Title 1", Some(("ctrTitle", 0)), "Site photos"),
            photo.to_owned(),
            clip,
            ink,
            group,
            connector.to_owned(),
            freeform,
        ]
        .concat(),
    )
    .part("rIdImg", "image", "media/image1.png", b"a picture")
    .external("rIdLinked", "image", "file:///C:/photos/pier.png")
    .part("rIdVideo", "video", "media/media1.mp4", b"a video")
    .part("rIdMedia", "media", "media/media1.mp4", b"a video")
    .part("rIdInk", "customXml", "ink/ink1.xml", br#"<ink xmlns="http://www.w3.org/2003/InkML"><trace>1 1, 2 2</trace></ink>"#)
    .settings(r#"<p:clrMapOvr><a:overrideClrMapping bg1="dk1" tx1="lt1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#)
    .comments(2)
    .replies(1)
}

const AUTHORS: &str = r#"<p188:authorLst xmlns:p188="http://schemas.microsoft.com/office/powerpoint/2018/8/main"><p188:author id="{A0000000-0000-4000-8000-000000000001}" name="Reviewer One" initials="RO" userId="S::one" providerId="AD"/></p188:authorLst>"#;
const LEGACY_AUTHORS: &str = r#"<p:cmAuthorLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cmAuthor id="0" name="Reviewer Two" initials="RT" lastIdx="3" clrIdx="0"/></p:cmAuthorLst>"#;

/// What modern comments are pinned to, beside a slide: a shape, a text in it,
/// and a cell, a row, and a column of a table.
fn pinned() -> [(&'static str, String); 5] {
    let place = |list: &str, inner: &str| {
        format!(
            r#"<ac:{list} xmlns:ac="http://schemas.microsoft.com/office/drawing/2013/main/command" xmlns:pc="http://schemas.microsoft.com/office/powerpoint/2013/main/command"><pc:docMk/><pc:sldMk cId="0" sldId="259"/><ac:spMk id="2" creationId="{{00000000-0000-0000-0000-000000000000}}"/>{inner}</ac:{list}>"#
        )
    };
    [
        ("A shape", place("deMkLst", "")),
        ("A text", place("txMkLst", r#"<ac:txMk cp="0" len="8"><ac:context len="9" hash="1234"/></ac:txMk>"#)),
        ("A cell", place("tcMkLst", r#"<ac:tcMk rowId="1" colId="2"/>"#)),
        ("A row", place("trMkLst", r#"<ac:trMk rowId="1"/>"#)),
        ("A column", place("gridColMkLst", r#"<ac:gridColMk colId="2"/>"#)),
    ]
}

/// A zoom to the second slide, one to the second section, and one to both,
/// each in the frame and the block it is written in.
fn zooms() -> String {
    let look = |prefix: &str, id: u32| {
        format!(
            r#"<{prefix}:zmPr id="{{D0000000-0000-4000-8000-00000000000{id}}}" returnToParent="0" transitionDur="1000"><p166:blipFill xmlns:p166="http://schemas.microsoft.com/office/powerpoint/2016/6/main"><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></p166:blipFill></{prefix}:zmPr>"#
        )
    };
    let zoom = |id: u32, name: &str, prefix: &str, kind: &str, inner: &str| {
        let uri = format!("http://schemas.microsoft.com/office/powerpoint/2016/{kind}");
        format!(
            r#"<mc:AlternateContent {MC}><mc:Choice xmlns:{prefix}="{uri}" Requires="{prefix}">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
            frame(id, name, &uri, inner),
            crate::picture(id, name)
        )
    };
    let section = |n: u32| format!("{{00000000-0000-0000-0000-{n:012}}}");
    let both: String = [0, 1]
        .iter()
        .map(|&n| {
            format!(
                r#"<psuz:summaryZmObj sectionId="{}" offsetFactorX="{n}00000">{}</psuz:summaryZmObj>"#,
                section(n),
                look("psuz", 3 + n)
            )
        })
        .collect();
    [
        zoom(
            5,
            "Slide Zoom 4",
            "pslz",
            "slidezoom",
            &format!(
                r#"<pslz:sldZm><pslz:sldZmObj sldId="257" cId="1234567">{}</pslz:sldZmObj></pslz:sldZm>"#,
                look("pslz", 1)
            ),
        ),
        zoom(
            6,
            "Section Zoom 5",
            "psez",
            "sectionzoom",
            &format!(
                r#"<psez:sectionZm><psez:sectionZmObj sectionId="{}">{}</psez:sectionZmObj></psez:sectionZm>"#,
                section(1),
                look("psez", 2)
            ),
        ),
        zoom(7, "Summary Zoom 6", "psuz", "summaryzoom", &format!("<psuz:summaryZm>{both}</psuz:summaryZm>")),
    ]
    .concat()
}

/// A resolved modern comment with a reply, others pinned to shapes, zooms,
/// and speaker notes.
fn comments_slide() -> RawSlide {
    let author = r#"authorId="{A0000000-0000-4000-8000-000000000001}""#;
    let said = |text: &str| {
        format!(
            r#"<p188:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></p188:txBody>"#
        )
    };
    let pinned: String = pinned()
        .iter()
        .zip(3..)
        .map(|((text, place), n)| {
            format!(
                r#"<p188:cm id="{{C0000000-0000-4000-8000-00000000000{n}}}" {author} created="2026-01-07T09:00:00.000">{place}{}</p188:cm>"#,
                said(text)
            )
        })
        .collect();
    let comments = format!(
        r#"<p188:cmLst {NAMESPACES} {P188}><p188:cm id="{{C0000000-0000-4000-8000-000000000001}}" {author} status="resolved" created="2026-01-05T09:00:00.000" startDate="2026-01-05T09:00:00.000" dueDate="2026-02-01T09:00:00.000" title="Check the date"><p188:pos x="10" y="10"/><p188:replyLst><p188:reply id="{{C0000000-0000-4000-8000-000000000002}}" {author} created="2026-01-06T09:00:00.000">{}</p188:reply></p188:replyLst>{}</p188:cm>{pinned}</p188:cmLst>"#,
        said("Done"),
        said("Is this the final date?")
    );
    RawSlide::new(1, &[text_shape(2, "Title 1", Some(("title", 0)), "Schedule"), zooms()].concat())
        .notes("Say when the crane comes")
        .part("rIdCm", "comments", "comments/modernComment_1.xml", comments.as_bytes())
        .part("rIdImg", "image", "media/image1.png", b"a picture")
}

/// The picture on the notes page.
const NOTES_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image1.png"/></Relationships>"#;

/// The deck described above.
pub fn everything() -> RawDeck {
    let title_def = |id: u32, text_box: &str, body: &str| {
        crate::placeholder_def(id, "Title Placeholder 1", ("title", 0), (838_200, 365_125, 10_515_600, 1_325_563), body)
            .replace("<a:bodyPr/>", text_box)
    };
    let logo = crate::placed_box(
        9,
        "Logo",
        "Harbour Co",
        (0, 0, 914_400, 300_000),
        r#"<a:solidFill><a:schemeClr val="bg2"/></a:solidFill><a:effectLst><a:outerShdw dist="12700"><a:srgbClr val="000000"/></a:outerShdw></a:effectLst>"#,
    );
    let styles = format!(
        "<p:titleStyle>{TEXT_STYLE}</p:titleStyle><p:bodyStyle>{TEXT_STYLE}</p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{TEXT_STYLE}</p:otherStyle>"
    );
    RawDeck::new()
        .theme("Harbour", &theme())
        .master(&[title_def(2, r#"<a:bodyPr vert="horz" lIns="180000" anchor="b"><a:noAutofit/></a:bodyPr>"#, ""), logo.clone()].concat(), &styles)
        .layout_shapes(1, &[title_def(2, r#"<a:bodyPr anchor="ctr"><a:normAutofit/></a:bodyPr>"#, r#"<a:lvl1pPr><a:defRPr sz="2400"/></a:lvl1pPr>"#), logo].concat())
        .slide(shapes_slide())
        .slide(pictures_slide())
        .slide(frames_slide())
        .slide(comments_slide().hidden())
        .section("Works", &[0, 1])
        .section("Money", &[2, 3])
        .presentation_xml(&format!(
            r#"<p:custShowLst><p:custShow name="Short" id="0"><p:sldLst><p:sld r:id="rId2"/><p:sld r:id="rId4"/></p:sldLst></p:custShow></p:custShowLst><p:custDataLst><p:tags r:id="rIdP10"/></p:custDataLst><p:embeddedFontLst><p:embeddedFont><p:font typeface="Harbour Sans" panose="020B0604020202020204" pitchFamily="34" charset="0"/><p:regular r:id="rIdP4"/><p:bold r:id="rIdP6"/><p:italic r:id="rIdP7"/><p:boldItalic r:id="rIdP8"/></p:embeddedFont></p:embeddedFontLst><p:kinsoku invalStChars="!%)" invalEndChars="$("/><p:defaultTextStyle>{TEXT_STYLE}</p:defaultTextStyle><p:modifyVerifier algorithmName="SHA-512" hashData="AAAA" saltData="BBBB" spinValue="100000"/>"#
        ))
        .presentation_rel("authors", "authors.xml")
        .presentation_rel("commentAuthors", "commentAuthors.xml")
        .presentation_rel("tableStyles", "tableStyles.xml")
        .presentation_rel("font", "fonts/font1.fntdata")
        .presentation_rel("vbaProject", "vbaProject.bin")
        .presentation_rel("font", "fonts/font2.fntdata")
        .presentation_rel("font", "fonts/font3.fntdata")
        .presentation_rel("font", "fonts/font4.fntdata")
        .presentation_rel("handoutMaster", "handoutMasters/handoutMaster1.xml")
        .presentation_rel("tags", "tags/tag1.xml")
        .text_part("ppt/authors.xml", AUTHORS)
        .text_part("ppt/commentAuthors.xml", LEGACY_AUTHORS)
        .text_part("ppt/tableStyles.xml", TABLE_STYLES)
        .text_part("ppt/charts/_rels/chart1.xml.rels", CHART_RELS)
        .text_part("ppt/drawings/drawing1.xml", CHART_DRAWING)
        .text_part("ppt/theme/themeOverride1.xml", &theme_override())
        .text_part("ppt/fonts/font1.fntdata", "a font")
        .text_part("ppt/fonts/font2.fntdata", "its bold")
        .text_part("ppt/fonts/font3.fntdata", "its italic")
        .text_part("ppt/fonts/font4.fntdata", "its bold italic")
        .text_part("ppt/handoutMasters/handoutMaster1.xml", &format!("<p:handoutMaster {NAMESPACES}/>"))
        .text_part("ppt/tags/tag1.xml", &format!(r#"<p:tagLst {NAMESPACES}><p:tag name="ADD-IN" val="1"/></p:tagLst>"#))
        .text_part("ppt/drawings/_rels/vmlDrawing1.vml.rels", VML_RELS)
        .text_part("ppt/media/image3.emf", "a picture of the older workbook")
        .text_part("ppt/activeX/_rels/activeX1.xml.rels", CONTROL_RELS)
        .text_part("ppt/activeX/activeX1.bin", "what the control was set to")
        .text_part("ppt/vbaProject.bin", "macros")
        .edit_part("ppt/presentation.xml", |xml| {
            let settings = format!(r#"<p:presentation {MC} {MV} mc:Ignorable="mv" serverZoom="50000" firstSlideNum="5" showSpecialPlsOnTitleSld="0" rtl="1" embedTrueTypeFonts="1" saveSubsetFonts="1" autoCompressPictures="0" bookmarkIdSeed="4" compatMode="1" "#);
            let handouts = r#"</p:sldMasterIdLst><p:handoutMasterIdLst><p:handoutMasterId r:id="rIdP9"/></p:handoutMasterIdLst>"#;
            let guides = format!(r#"<p:extLst><p:ext uri="{{EFAFB233-063F-42B5-8137-9DF3F51BA10A}}"><p15:sldGuideLst {P15}><p15:guide id="1" orient="horz" pos="2160"/></p15:sldGuideLst></p:ext><p:ext uri="{{2D200454-40CA-4A62-9FC3-DE9A4176ACB9}}"><p15:notesGuideLst {P15}><p15:guide id="1" pos="2160"/></p15:notesGuideLst></p:ext>"#);
            xml.replacen("<p:presentation ", &settings, 1)
                .replacen("</p:sldMasterIdLst>", handouts, 1)
                .replacen(r#"cy="6858000"/>"#, r#"cy="6858000" type="custom"/>"#, 1)
                .replacen("<p:extLst>", &guides, 1)
        })
        .edit_part("ppt/slideMasters/slideMaster1.xml", |xml| {
            let background = r#"<p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>"#;
            let map = r#"</p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;
            let footers = r#"</p:sldLayoutIdLst><p:hf sldNum="0" hdr="0" ftr="0" dt="0"/>"#;
            xml.replacen("<p:cSld>", background, 1).replacen("</p:cSld>", map, 1).replacen("</p:sldLayoutIdLst>", footers, 1)
        })
        .edit_part("ppt/slideLayouts/slideLayout2.xml", |xml| {
            let own = r"</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
            xml.replacen("<p:sldLayout ", r#"<p:sldLayout type="obj" matchingName="Title and Content 2" preserve="1" userDrawn="1" showMasterSp="0" "#, 1)
                .replacen("</p:cSld>", own, 1)
        })
        .edit_part("ppt/slides/slide3.xml", |xml| xml.replacen("</p:spTree>", &format!("</p:spTree>{}", controls()), 1))
        .text_part("ppt/notesSlides/_rels/notesSlide4.xml.rels", NOTES_RELS)
        .edit_part("ppt/notesSlides/notesSlide4.xml", |xml| {
            let formatted = r#"<a:p><a:pPr algn="ctr"/><a:r><a:rPr b="1"/>"#;
            let sketch = [crate::picture(3, "Sketch"), crate::placed_box(4, "Label", "The crane", (0, 0, 914_400, 300_000), "<a:grpFill/>")];
            xml.replacen("<a:p><a:r>", formatted, 1).replacen("</p:spTree>", &format!("{}</p:spTree>", sketch.concat()), 1)
        })
        .edit_part("ppt/comments/comment2.xml", |xml| {
            xml.replacen(r#"idx="1""#, r#"dt="2026-01-05T09:00:00.000" idx="1""#, 1)
        })
        .edit_part("ppt/slides/slide2.xml", |xml| xml.replacen("<p:sld ", r#"<p:sld showMasterSp="0" showMasterPhAnim="0" "#, 1))
}
