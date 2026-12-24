//! A deck of charts that hold what the one PowerPoint saved for these tests
//! lacks: a secondary axis, dates, two levels of categories, trendlines,
//! error bars, a series filtered out, shapes on a chart, and the newer kinds.
//! The XML follows ECMA-376, the documentation of PowerPoint's extensions
//! (MS-ODRAWXML), and charts in public decks; no PowerPoint has saved it.

use crate::{RawDeck, RawSlide, chart_frame, frame, rels, uri};

const MAIN: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart""#;
const C15: &str = r#"xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart""#;
const C16: &str = r#"xmlns:c16="http://schemas.microsoft.com/office/drawing/2014/chart""#;
const CX: &str = r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;

/// A cell range and what the chart keeps of it.
fn cells(element: &str, formula: &str, code: &str, points: &[&str]) -> String {
    let kind = if code.is_empty() { "str" } else { "num" };
    let code = if code.is_empty() { String::new() } else { format!("<c:formatCode>{code}</c:formatCode>") };
    let count = points.len();
    let points: String =
        points.iter().enumerate().map(|(n, v)| format!(r#"<c:pt idx="{n}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(
        r#"<c:{element}><c:{kind}Ref><c:f>Sheet1!{formula}</c:f><c:{kind}Cache>{code}<c:ptCount val="{count}"/>{points}</c:{kind}Cache></c:{kind}Ref></c:{element}>"#
    )
}

fn color(rgb: &str) -> String {
    format!(r#"<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></c:spPr>"#)
}

/// How a text without words of its own is formatted.
fn formatted(size: u32) -> String {
    format!(
        r#"<c:txPr><a:bodyPr rot="-2700000" vert="horz"/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}" b="1"/></a:pPr><a:endParaRPr lang="en-GB"/></a:p></c:txPr>"#
    )
}

fn title(words: &str) -> String {
    format!(
        r#"<c:title><c:tx><c:rich><a:bodyPr rot="0"/><a:lstStyle/>{words}</c:rich></c:tx><c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.25"/><c:y val="0.05"/></c:manualLayout></c:layout><c:overlay val="0"/>{}</c:title>"#,
        color("223344")
    )
}

fn line_of_text(size: u32, words: &str) -> String {
    format!(
        r#"<a:p><a:pPr algn="l"><a:defRPr sz="{size}" i="1"/></a:pPr><a:r><a:rPr lang="en-GB" sz="{size}" b="1"/><a:t>{words}</a:t></a:r></a:p>"#
    )
}

const SHOWN: &str = r#"<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>"#;

fn axis(kind: &str, id: u32, crosses: u32, more: &str, last: &str) -> String {
    format!(
        r#"<c:{kind}><c:axId val="{id}"/><c:scaling>{more}</c:scaling><c:delete val="0"/><c:axPos val="b"/>{last}<c:crossAx val="{crosses}"/><c:crosses val="autoZero"/></c:{kind}>"#
    )
}

fn part(body: &str, after: &str) -> String {
    format!(
        r#"<c:chartSpace {C} {MAIN}><c:date1904 val="0"/><c:lang val="en-GB"/><c:roundedCorners val="0"/>{body}{after}</c:chartSpace>"#
    )
}

/// Bars and a line on a second axis over months, with nearly everything a
/// chart can say about its series.
fn combined() -> String {
    let months = cells("cat", "$A$2:$A$4", "mmm\\-yy", &["45292", "45323", "45352"]);
    let label = format!(
        r#"<c:dLbl><c:idx val="1"/><c:layout><c:manualLayout><c:x val="0.02"/><c:y val="-0.03"/></c:manualLayout></c:layout><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB" i="1"/><a:t>Storm: </a:t></a:r><a:fld id="{{1}}" type="VALUE"><a:rPr lang="en-GB" b="1"/><a:pPr/><a:t>[VALUE]</a:t></a:fld></a:p></c:rich></c:tx><c:numFmt formatCode="0.0" sourceLinked="0"/>{}<c:dLblPos val="outEnd"/>{SHOWN}<c:separator>; </c:separator><c:extLst><c:ext uri="{{2}}" {C15}><c15:dlblFieldTable><c15:dlblFTEntry><c15:txfldGUID>{{1}}</c15:txfldGUID><c15:f>Sheet1!$D$3</c15:f><c15:dlblFieldTableCache><c:ptCount val="1"/><c:pt idx="0"><c:v>windy</c:v></c:pt></c15:dlblFieldTableCache></c15:dlblFTEntry></c15:dlblFieldTable><c15:showDataLabelsRange val="1"/></c:ext></c:extLst></c:dLbl><c:dLbl><c:idx val="2"/><c:delete val="1"/></c:dLbl>"#,
        color("FFEEDD")
    );
    let range = format!(
        r#"<c:extLst><c:ext uri="{{3}}" {C15}><c15:datalabelsRange><c15:f>Sheet1!$D$2:$D$4</c15:f><c15:dlblRangeCache><c:ptCount val="3"/><c:pt idx="0"><c:v>calm</c:v></c:pt><c:pt idx="1"><c:v>windy</c:v></c:pt></c15:dlblRangeCache></c15:datalabelsRange></c:ext><c:ext uri="{{4}}" {C16}><c16:uniqueId val="{{00000001-5AF1}}"/></c:ext></c:extLst>"#
    );
    let timber = format!(
        r#"<c:ser><c:idx val="4"/><c:order val="0"/>{name}{fill}<c:invertIfNegative val="0"/><c:pictureOptions><c:pictureFormat val="stretch"/></c:pictureOptions><c:dPt><c:idx val="2"/><c:invertIfNegative val="0"/><c:bubble3D val="0"/>{point}</c:dPt><c:dLbls>{label}<c:numFmt formatCode="0" sourceLinked="0"/>{text}<c:dLblPos val="inEnd"/>{SHOWN}<c:separator>
</c:separator><c:showLeaderLines val="0"/></c:dLbls><c:trendline><c:name>Pace</c:name>{line}<c:trendlineType val="poly"/><c:order val="3"/><c:forward val="0.5"/><c:backward val="0.5"/><c:intercept val="2"/><c:dispRSqr val="1"/><c:dispEq val="0"/><c:trendlineLbl><c:layout><c:manualLayout><c:x val="0.1"/><c:y val="0.2"/></c:manualLayout></c:layout><c:numFmt formatCode="0.00" sourceLinked="0"/>{text}</c:trendlineLbl></c:trendline><c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="1.5"/>{line}</c:errBars>{months}{values}<c:shape val="cylinder"/>{range}</c:ser>"#,
        name = cells("tx", "$B$1", "", &["Timber"]),
        fill = color("405060"),
        point = color("C00000"),
        text = formatted(900),
        line = r#"<c:spPr><a:ln w="19050"><a:solidFill><a:srgbClr val="808080"/></a:solidFill><a:prstDash val="dash"/></a:ln></c:spPr>"#,
        values = cells("val", "$B$2:$B$4", "#,##0", &["12", "18", "15"]).replacen(
            r#"<c:pt idx="1">"#,
            r##"<c:pt idx="1" formatCode="#,##0.0">"##,
            1
        ),
    );
    let steel = format!(
        "<c:ser><c:idx val=\"1\"/><c:order val=\"2\"/>{}{months}{}</c:ser>",
        cells("tx", "$C$1", "", &["Steel"]),
        cells("val", "$C$2:$C$4", "General", &["30", "#N/A", "20"])
    );
    let hours = format!(
        r#"<c:ser><c:idx val="2"/><c:order val="1"/>{}<c:marker><c:symbol val="diamond"/><c:size val="8"/>{}</c:marker><c:dPt><c:idx val="0"/><c:marker><c:symbol val="none"/></c:marker></c:dPt>{months}{}<c:smooth val="1"/></c:ser>"#,
        cells("tx", "$E$1", "", &["Hours"]),
        color("00AA88"),
        cells("val", "$E$2:$E$4", "0%", &["0.4", "0.5", "0.6"])
    );
    // The cells of a series whose categories are filtered.
    let whole = format!(
        r#"<c:extLst><c:ext uri="{{02D57815-91ED-43cb-92C2-25804820EDAC}}" {C15}><c15:fullRef><c15:sqref>Sheet1!$C$2:$C$9</c15:sqref></c15:fullRef><c15:levelRef><c15:sqref>Sheet1!$C$2</c15:sqref></c15:levelRef></c:ext></c:extLst><c:f>Sheet1!$C"#
    );
    let steel = steel.replace("<c:f>Sheet1!$C", &whole);
    // The way PowerPoint 2013 and later keep a series that is filtered out.
    let filtered = format!(
        r#"<c:extLst><c:ext uri="{{02D57815-91ED-43cb-92C2-25804820EDAC}}" {C15}><c15:filteredLineSeries><c15:ser><c:idx val="3"/><c:order val="3"/><c:tx><c:strRef><c:extLst><c:ext uri="{{5}}"><c15:formulaRef><c15:sqref>Sheet1!$F$1</c15:sqref></c15:formulaRef></c:ext></c:extLst><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>Overtime</c:v></c:pt></c:strCache></c:strRef></c:tx>{months}{}</c15:ser></c15:filteredLineSeries></c:ext></c:extLst>"#,
        cells("val", "$F$2:$F$4", "0%", &["0.1", "0.2", "0.1"])
    );
    let body = format!(
        r#"<c:style val="10"/><c:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><c:chart>{title}<c:autoTitleDeleted val="0"/><c:plotArea><c:layout><c:manualLayout><c:layoutTarget val="inner"/><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.1"/><c:y val="0.2"/><c:w val="0.8"/><c:h val="0.6"/></c:manualLayout></c:layout><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{timber}{steel}<c:gapWidth val="80"/><c:overlap val="-10"/><c:serLines>{line}</c:serLines><c:axId val="101"/><c:axId val="102"/></c:barChart><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{hours}<c:dropLines>{line}</c:dropLines><c:hiLowLines>{line}</c:hiLowLines><c:upDownBars><c:gapWidth val="120"/><c:upBars>{line}</c:upBars><c:downBars>{line}</c:downBars></c:upDownBars><c:marker val="1"/><c:axId val="103"/><c:axId val="104"/>{filtered}</c:lineChart>{dates}{amounts}{other_dates}{shares}<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="0"/><c:showOutline val="1"/><c:showKeys val="1"/>{line}{text}</c:dTable>{fill}</c:plotArea><c:legend><c:legendPos val="r"/><c:legendEntry><c:idx val="1"/><c:delete val="1"/></c:legendEntry><c:legendEntry><c:idx val="0"/>{text}</c:legendEntry><c:layout><c:manualLayout><c:x val="0.85"/><c:y val="0.3"/><c:w val="0.1"/><c:h val="0.2"/></c:manualLayout></c:layout><c:overlay val="0"/>{fill}{text}</c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/><c:showDLblsOverMax val="0"/></c:chart>{fill}{text}"#,
        title = title(&[line_of_text(1400, "Use of materials"), line_of_text(1000, "(tonnes)")].concat()),
        line = color("909090"),
        fill = color("F4F4F4"),
        text = formatted(800),
        dates = axis(
            "dateAx",
            101,
            102,
            r#"<c:orientation val="minMax"/><c:max val="45400"/><c:min val="45200"/>"#,
            &format!(
                r#"{}<c:numFmt formatCode="mmm\-yy" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="low"/>"#,
                title(&line_of_text(900, "Month"))
            )
        )
        .replace(
            "</c:dateAx>",
            r#"<c:auto val="1"/><c:lblOffset val="80"/><c:baseTimeUnit val="months"/><c:majorUnit val="2"/><c:majorTimeUnit val="months"/><c:minorUnit val="1"/><c:minorTimeUnit val="months"/></c:dateAx>"#
        ),
        amounts = axis(
            "valAx",
            102,
            101,
            r#"<c:logBase val="10"/><c:orientation val="minMax"/><c:max val="40"/><c:min val="1"/>"#,
            &format!(
                r##"<c:majorGridlines>{grid}</c:majorGridlines><c:minorGridlines>{grid}</c:minorGridlines><c:numFmt formatCode="#,##0" sourceLinked="0"/><c:majorTickMark val="none"/><c:minorTickMark val="in"/><c:tickLblPos val="nextTo"/>{grid}{}"##,
                formatted(700),
                grid = color("DDDDDD"),
            )
        )
        .replace(
            "</c:valAx>",
            &format!(
                r#"<c:crossBetween val="between"/><c:majorUnit val="10"/><c:minorUnit val="2.5"/><c:dispUnits><c:builtInUnit val="hundreds"/><c:dispUnitsLbl><c:layout/>{}</c:dispUnitsLbl></c:dispUnits></c:valAx>"#,
                formatted(600)
            )
        ),
        other_dates = axis("dateAx", 103, 104, r#"<c:orientation val="maxMin"/>"#, "")
            .replace(r#"<c:delete val="0"/>"#, r#"<c:delete val="1"/>"#),
        shares = axis("valAx", 104, 103, r#"<c:orientation val="minMax"/><c:max val="1"/>"#, "")
            .replace(r#"<c:crosses val="autoZero"/>"#, r#"<c:crosses val="max"/>"#),
    );
    part(
        &body,
        r#"<c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData><c:printSettings><c:headerFooter/><c:pageMargins b="0.75" l="0.7" r="0.7" t="0.75" header="0.3" footer="0.3"/><c:pageSetup orientation="landscape"/></c:printSettings><c:userShapes r:id="rId2"/>"#,
    )
}

/// Two axes that both have values, and a size for each point.
fn points() -> String {
    let series = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Soil</c:v></c:tx><c:spPr><a:ln w="28575"><a:noFill/></a:ln></c:spPr><c:errBars><c:errDir val="x"/><c:errBarType val="plus"/><c:errValType val="cust"/><c:noEndCap val="1"/>{plus}{minus}</c:errBars><c:errBars><c:errDir val="y"/><c:errBarType val="minus"/><c:errValType val="percentage"/><c:val val="5"/></c:errBars>{x}{y}<c:smooth val="0"/></c:ser>"#,
        plus = cells("plus", "$D$2:$D$3", "General", &["0.1", "0.2"]),
        minus = cells("minus", "$E$2:$E$3", "General", &["0.3", "0.4"]),
        x = cells("xVal", "$A$2:$A$3", "General", &["1.5", "2.5"]),
        y = cells("yVal", "$B$2:$B$3", "0.0", &["7", "9"]),
    );
    let bubbles = format!(
        r#"<c:ser><c:idx val="1"/><c:order val="1"/>{}<c:invertIfNegative val="0"/>{}{}{}<c:bubble3D val="1"/></c:ser>"#,
        cells("tx", "$F$1:$G$1", "", &["Wells", "north"]),
        cells("xVal", "$F$2:$F$3", "General", &["1", "2"]),
        cells("yVal", "$G$2:$G$3", "General", &["3", "4"]),
        cells("bubbleSize", "$H$2:$H$3", "0", &["10", "20"]),
    );
    part(
        &format!(
            r#"<c:chart><c:title><c:overlay val="1"/></c:title><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{series}<c:axId val="201"/><c:axId val="202"/></c:scatterChart><c:bubbleChart><c:varyColors val="1"/>{bubbles}<c:bubbleScale val="70"/><c:showNegBubbles val="1"/><c:sizeRepresents val="w"/><c:axId val="201"/><c:axId val="202"/></c:bubbleChart>{}{}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="span"/></c:chart>"#,
            axis("valAx", 201, 202, r#"<c:orientation val="minMax"/>"#, &title(&line_of_text(900, "Depth"))),
            axis("valAx", 202, 201, r#"<c:orientation val="minMax"/>"#, &title(&line_of_text(900, "Load")))
                .replace(r#"<c:crosses val="autoZero"/>"#, r#"<c:crossesAt val="1.5"/><c:crossBetween val="midCat"/>"#),
        ),
        "",
    )
}

/// Bars in depth over years and quarters, with an axis along the series.
fn deep() -> String {
    let level = |labels: &[&str]| -> String {
        let points = labels
            .iter()
            .enumerate()
            .map(|(n, v)| format!(r#"<c:pt idx="{}"><c:v>{v}</c:v></c:pt>"#, n * 2 / labels.len()));
        format!("<c:lvl>{}</c:lvl>", points.collect::<String>())
    };
    let quarters = format!(
        r#"<c:cat><c:multiLvlStrRef><c:f>Sheet1!$A$2:$B$3</c:f><c:multiLvlStrCache><c:ptCount val="2"/>{}{}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"#,
        level(&["Spring", "Autumn"]),
        level(&["2031"])
    );
    let series = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:invertIfNegative val="0"/>{quarters}{}</c:ser><c:ser><c:idx val="1"/><c:order val="1"/>{quarters}{}</c:ser>"#,
        cells("val", "$C$2:$C$3", "General", &["5", "6"]),
        cells("val", "$D$2:$D$3", "General", &["7", "8"]),
    );
    let wall = r#"<c:thickness val="2"/><c:spPr><a:solidFill><a:srgbClr val="EEEEEE"/></a:solidFill></c:spPr>"#;
    let along = axis("serAx", 303, 301, r#"<c:orientation val="minMax"/>"#, "")
        .replace("</c:serAx>", r#"<c:tickLblSkip val="2"/><c:tickMarkSkip val="2"/></c:serAx>"#);
    part(
        &format!(
            r#"<c:chart><c:autoTitleDeleted val="1"/><c:view3D><c:rotX val="20"/><c:hPercent val="90"/><c:rotY val="30"/><c:depthPercent val="80"/><c:rAngAx val="0"/><c:perspective val="40"/></c:view3D><c:floor>{wall}</c:floor><c:sideWall>{wall}</c:sideWall><c:backWall>{wall}</c:backWall><c:plotArea><c:layout/><c:bar3DChart><c:barDir val="col"/><c:grouping val="standard"/><c:varyColors val="0"/>{series}<c:gapWidth val="60"/><c:gapDepth val="70"/><c:shape val="cone"/><c:axId val="301"/><c:axId val="302"/><c:axId val="303"/></c:bar3DChart>{}{}{along}</c:plotArea></c:chart>"#,
            axis("catAx", 301, 302, r#"<c:orientation val="minMax"/>"#, "").replace(
                "</c:catAx>",
                r#"<c:auto val="0"/><c:lblAlgn val="l"/><c:lblOffset val="50"/><c:tickLblSkip val="2"/><c:tickMarkSkip val="3"/><c:noMultiLvlLbl val="0"/></c:catAx>"#
            ),
            axis("valAx", 302, 301, r#"<c:orientation val="minMax"/>"#, "").replace(
                "</c:valAx>",
                r#"<c:dispUnits><c:custUnit val="25"/></c:dispUnits></c:valAx>"#
            ),
        ),
        "",
    )
}

/// Rings and slices, whose parts of the whole come first.
fn slices() -> String {
    let series = |n: usize| {
        format!(
            r#"<c:ser><c:idx val="{n}"/><c:order val="{n}"/><c:explosion val="12"/><c:dPt><c:idx val="1"/><c:bubble3D val="0"/><c:explosion val="25"/></c:dPt><c:dLbls>{SHOWN}<c:showLeaderLines val="1"/><c:leaderLines>{}</c:leaderLines></c:dLbls>{}{}</c:ser>"#,
            color("777777"),
            cells("cat", "$A$2:$A$4", "", &["Sand", "Clay", "Peat"]),
            cells("val", "$B$2:$B$4", "General", &["5", "3", "2"])
        )
    };
    part(
        &format!(
            r#"<c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:doughnutChart><c:varyColors val="1"/>{}<c:firstSliceAng val="45"/><c:holeSize val="60"/></c:doughnutChart><c:ofPieChart><c:ofPieType val="bar"/><c:varyColors val="1"/>{}<c:gapWidth val="110"/><c:splitType val="cust"/><c:splitPos val="2"/><c:custSplit><c:secondPiePt val="1"/></c:custSplit><c:secondPieSize val="65"/></c:ofPieChart></c:plotArea></c:chart>"#,
            series(0),
            series(1)
        ),
        "",
    )
}

/// Shapes drawn on a chart: a box, a picture, and a group.
const DRAWING: &str = r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.2</cdr:y></cdr:from><cdr:to><cdr:x>0.4</cdr:x><cdr:y>0.5</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="Remark" descr="A remark"/><cdr:cNvSpPr txBox="1"/></cdr:nvSpPr><cdr:spPr><a:xfrm rot="600000"><a:off x="100" y="200"/><a:ext cx="300" cy="300"/></a:xfrm><a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 9000"/></a:avLst></a:prstGeom><a:solidFill><a:srgbClr val="FFFFCC"/></a:solidFill></cdr:spPr><cdr:style><a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="2"><a:schemeClr val="accent2"/></a:fillRef><a:effectRef idx="1"><a:schemeClr val="accent3"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="tx1"/></a:fontRef></cdr:style><cdr:txBody><a:bodyPr wrap="none"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB" sz="1100"/><a:t>Floods in </a:t></a:r><a:r><a:rPr lang="en-GB" sz="1100" b="1"/><a:t>February</a:t></a:r></a:p></cdr:txBody></cdr:sp></cdr:relSizeAnchor><cdr:absSizeAnchor><cdr:from><cdr:x>0.6</cdr:x><cdr:y>0.1</cdr:y></cdr:from><cdr:ext cx="400000" cy="300000"/><cdr:pic><cdr:nvPicPr><cdr:cNvPr id="3" name="Gauge"/><cdr:cNvPicPr/></cdr:nvPicPr><cdr:blipFill><a:blip r:embed="rId1"/><a:srcRect l="10000"/><a:stretch><a:fillRect/></a:stretch></cdr:blipFill><cdr:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></cdr:spPr></cdr:pic></cdr:absSizeAnchor><cdr:relSizeAnchor><cdr:from><cdr:x>0.7</cdr:x><cdr:y>0.7</cdr:y></cdr:from><cdr:to><cdr:x>0.9</cdr:x><cdr:y>0.9</cdr:y></cdr:to><cdr:grpSp><cdr:nvGrpSpPr><cdr:cNvPr id="4" name="Marks"/><cdr:cNvGrpSpPr/></cdr:nvGrpSpPr><cdr:grpSpPr/><cdr:cxnSp macro=""><cdr:nvCxnSpPr><cdr:cNvPr id="5" name="Arrow"/><cdr:cNvCxnSpPr/></cdr:nvCxnSpPr><cdr:spPr><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:tailEnd type="triangle"/></a:ln></cdr:spPr></cdr:cxnSp></cdr:grpSp></cdr:relSizeAnchor>"#;

/// A dimension of a newer chart.
fn dimension(element: &str, kind: &str, code: &str, points: &[&str]) -> String {
    let code = if code.is_empty() { String::new() } else { format!(r#" formatCode="{code}""#) };
    let count = points.len();
    let points: String = points.iter().enumerate().map(|(n, v)| format!(r#"<cx:pt idx="{n}">{v}</cx:pt>"#)).collect();
    format!(
        r#"<cx:{element} type="{kind}"><cx:f>Sheet1!$A$2:$A$9</cx:f><cx:nf>Sheet1!$A$1</cx:nf><cx:lvl ptCount="{count}"{code}>{points}</cx:lvl></cx:{element}>"#
    )
}

fn newer(data: &str, chart: &str) -> String {
    format!(
        r#"<cx:chartSpace {CX} {MAIN}><cx:chartData><cx:externalData r:id="rId1" cx:autoUpdate="0"/>{data}</cx:chartData><cx:chart>{chart}</cx:chart><cx:spPr><a:solidFill><a:srgbClr val="FAFAFA"/></a:solidFill></cx:spPr><cx:clrMapOvr bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><cx:fmtOvrs><cx:fmtOvr idx="1"><cx:spPr><a:solidFill><a:srgbClr val="336699"/></a:solidFill></cx:spPr></cx:fmtOvr></cx:fmtOvrs><cx:printSettings><cx:headerFooter/></cx:printSettings></cx:chartSpace>"#
    )
}

const NEWER_TEXT: &str = r#"<cx:txPr><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"><a:defRPr/></a:pPr><a:endParaRPr lang="en-GB" sz="1200" b="1"/></a:p></cx:txPr>"#;

/// How a budget got from one year to the next.
fn waterfall() -> String {
    let data = format!(
        r#"<cx:data id="0">{}{}</cx:data><cx:data id="1">{}</cx:data>"#,
        dimension("strDim", "cat", "", &["Opening", "Repairs", "Closing"]),
        dimension("numDim", "val", "0.0", &["120", "-30", "90"]),
        dimension("numDim", "val", "General", &["1", "2", "3"]),
    );
    let fill = r#"<cx:spPr><a:solidFill><a:srgbClr val="557799"/></a:solidFill></cx:spPr>"#;
    let series = format!(
        r#"<cx:series layoutId="waterfall" uniqueId="{{A1}}" formatIdx="0"><cx:tx><cx:txData><cx:f>Sheet1!$B$1</cx:f><cx:v>Budget</cx:v></cx:txData></cx:tx>{fill}<cx:valueColors><cx:minColor><a:srgbClr val="FFFFFF"/></cx:minColor><cx:maxColor><a:srgbClr val="112233"/></cx:maxColor></cx:valueColors><cx:valueColorPositions count="3"><cx:min><cx:extremeValue/></cx:min><cx:mid><cx:percent val="40"/></cx:mid><cx:max><cx:number val="9"/></cx:max></cx:valueColorPositions><cx:dataPt idx="1">{fill}</cx:dataPt><cx:dataLabels pos="outEnd"><cx:numFmt formatCode="0" sourceLinked="0"/>{fill}{NEWER_TEXT}<cx:visibility seriesName="0" categoryName="0" value="1"/><cx:separator>; </cx:separator><cx:dataLabel idx="0" pos="ctr"><cx:numFmt formatCode="0.00" sourceLinked="0"/><cx:visibility seriesName="1" categoryName="0" value="1"/><cx:separator>, </cx:separator></cx:dataLabel><cx:dataLabelHidden idx="2"/></cx:dataLabels><cx:dataId val="0"/><cx:layoutPr><cx:visibility connectorLines="0"/><cx:subtotals><cx:idx val="0"/><cx:idx val="2"/></cx:subtotals></cx:layoutPr><cx:axisId val="1"/></cx:series><cx:series layoutId="waterfall" hidden="1" uniqueId="{{A2}}"><cx:tx><cx:txData><cx:v>Reserve</cx:v></cx:txData></cx:tx><cx:dataId val="1"/><cx:axisId val="2"/></cx:series>"#
    );
    let titled = |words: &str| {
        format!(
            r#"<cx:title pos="b" align="min" overlay="1"><cx:tx><cx:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB" sz="1000"/><a:t>{words}</a:t></a:r></a:p></cx:rich></cx:tx>{fill}{NEWER_TEXT}</cx:title>"#
        )
    };
    newer(
        &data,
        &format!(
            r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>From year to year</cx:v></cx:txData></cx:tx>{NEWER_TEXT}</cx:title><cx:plotArea><cx:plotAreaRegion><cx:plotSurface>{fill}</cx:plotSurface>{series}</cx:plotAreaRegion><cx:axis id="0"><cx:catScaling gapWidth="0.5"/>{}<cx:majorTickMarks type="out"/><cx:minorTickMarks type="in"/><cx:tickLabels/><cx:numFmt formatCode="General" sourceLinked="1"/>{fill}{NEWER_TEXT}</cx:axis><cx:axis id="1" hidden="1"><cx:valScaling max="150" min="0" majorUnit="50" minorUnit="10"/><cx:units unit="hundreds"><cx:unitsLabel><cx:tx><cx:txData><cx:v>Hundreds</cx:v></cx:txData></cx:tx></cx:unitsLabel></cx:units><cx:majorGridlines>{fill}</cx:majorGridlines><cx:minorGridlines/><cx:tickLabels/></cx:axis><cx:axis id="2"><cx:valScaling/></cx:axis>{fill}</cx:plotArea><cx:legend pos="b" align="min" overlay="1">{fill}{NEWER_TEXT}</cx:legend>"#,
            titled("Step")
        ),
    )
}

/// What the other newer kinds have of their own, by the schema alone.
fn other_newer() -> String {
    let labels = dimension("strDim", "cat", "", &["Oak", "Pine"]).replace(
        "</cx:lvl>",
        r#"</cx:lvl><cx:lvl ptCount="2" name="Group"><cx:pt idx="0">Trees</cx:pt><cx:pt idx="1">Trees</cx:pt></cx:lvl>"#,
    );
    let data = format!(
        r#"<cx:data id="0">{labels}{}</cx:data><cx:data id="1">{}</cx:data><cx:data id="2">{}{}</cx:data><cx:data id="9">{}</cx:data>"#,
        dimension("numDim", "size", "General", &["8", "5"]),
        dimension("numDim", "val", "General", &["3", "4", "4"]),
        dimension("strDim", "entityId", "", &["1", "2"]),
        dimension("numDim", "colorVal", "General", &["6", "7"]),
        dimension("numDim", "val", "General", &["42", "17"]),
    );
    let series = |kind: &str, id: u32, layout: &str| {
        format!(
            r#"<cx:series layoutId="{kind}"><cx:dataId val="{id}"/><cx:layoutPr>{layout}</cx:layoutPr></cx:series>"#
        )
    };
    let all = [
        series("treemap", 0, r#"<cx:parentLabelLayout val="banner"/>"#),
        series(
            "clusteredColumn",
            1,
            r#"<cx:binning intervalClosed="r" underflow="1" overflow="9"><cx:binSize val="2"/></cx:binning>"#,
        ),
        series(
            "boxWhisker",
            1,
            r#"<cx:visibility meanLine="1" meanMarker="0" nonoutliers="0" outliers="1"/><cx:statistics quartileMethod="exclusive"/>"#,
        ),
        series(
            "regionMap",
            2,
            r#"<cx:regionLabelLayout val="showAll"/><cx:geography projectionType="mercator" viewedRegionType="world" cultureLanguage="en-GB" cultureRegion="GB" attribution="A map maker"><cx:geoCache provider="{B}"><cx:binary>AAAA</cx:binary></cx:geoCache></cx:geography>"#,
        ),
        r#"<cx:series layoutId="paretoLine" ownerIdx="1"><cx:axisId val="5"/></cx:series>"#.to_owned(),
    ];
    newer(
        &data,
        &format!(
            r#"<cx:plotArea><cx:plotAreaRegion>{}</cx:plotAreaRegion><cx:axis id="4"><cx:catScaling gapWidth="0"/></cx:axis><cx:axis id="5"><cx:valScaling max="1"/></cx:axis></cx:plotArea>"#,
            all.concat()
        ),
    )
}

/// A frame that holds one of the newer charts.
pub fn newer_chart_frame(id: u32, name: &str, rid: &str) -> String {
    frame(id, name, uri::NEWER_CHART, &format!(r#"<cx:chart {CX} r:id="{rid}"/>"#))
}

/// The deck, one chart to a slide.
pub fn charts() -> RawDeck {
    let slide = |name: &str, xml: &str| {
        RawSlide::new(1, &chart_frame(4, name, "rIdC")).part(
            "rIdC",
            "chart",
            &format!("charts/{}.xml", name.to_lowercase()),
            xml.as_bytes(),
        )
    };
    let newer = |name: &str, xml: &str| {
        RawSlide::new(1, &newer_chart_frame(4, name, "rIdC")).part(
            "rIdC",
            "chartEx",
            &format!("charts/{}.xml", name.to_lowercase()),
            xml.as_bytes(),
        )
    };
    let xdr = r#"xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing""#;
    RawDeck::new()
        .slide(slide("Combined", &combined()).part("rIdW", "package", "embeddings/Workbook1.xlsx", b"figures").part(
            "rIdI",
            "image",
            "media/gauge.png",
            b"a gauge",
        ))
        .slide(slide("Points", &points()))
        .slide(slide("Deep", &deep()))
        .slide(slide("Slices", &slices()))
        .slide(newer("Waterfall", &waterfall()).part("rIdW", "package", "embeddings/Workbook2.xlsx", b"budget"))
        .slide(newer("Others", &other_newer()))
        .text_part(
            "ppt/charts/_rels/combined.xml.rels",
            &rels(&[
                ("rId1", "package", "../embeddings/Workbook1.xlsx"),
                ("rId2", "chartUserShapes", "../drawings/drawing1.xml"),
            ]),
        )
        .text_part("ppt/drawings/drawing1.xml", &format!("<c:userShapes {C} {MAIN} {xdr}>{DRAWING}</c:userShapes>"))
        .text_part("ppt/drawings/_rels/drawing1.xml.rels", &rels(&[("rId1", "image", "../media/gauge.png")]))
        .text_part("ppt/charts/_rels/waterfall.xml.rels", &rels(&[("rId1", "package", "../embeddings/Workbook2.xlsx")]))
        .text_part(
            "ppt/charts/_rels/others.xml.rels",
            &rels(&[("rId1", "oleObject", "https://harbour.example/species.xlsx")])
                .replace(r#"species.xlsx""#, r#"species.xlsx" TargetMode="External""#),
        )
}
