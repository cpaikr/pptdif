//! The self-contained HTML report: each slide pair side by side, shapes,
//! paragraphs, and table cells drawn where they sit, with every difference
//! marked on both slides. J and K step through the differences, with Shift
//! from slide to slide; hovering one lights it on both sides and shows both
//! values, or a long changed text once with its changes in place.
//!
//! The report draws what the comparison paired (`Comparison::slides`); it
//! never pairs anything again, so it cannot disagree with the JSON. Slides
//! are schematic (shapes with their text and tables) unless the caller hands
//! in slide images, which PowerPoint renders; differences are then tinted
//! over them. Everything is inline: no external URL is fetched.

mod number;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::time::Duration;

use dif_core::textdiff::Part;
use serde_json::{Value, json};

use crate::diff::{Change, Comparison, Kind, ObjectChange, ShapeRef, Side, SlidePair, Status, TablePair};
use crate::model::{Geometry, Paragraph, Presentation, Shape, ShapeKind, Size, Slide, Table};

/// Slide images by 1-based slide position.
#[derive(Debug, Default, Clone)]
pub struct Images {
    pub base: HashMap<usize, SlideImage>,
    pub other: HashMap<usize, SlideImage>,
    /// Why some have none.
    pub why: Option<NoImage>,
}

/// Why PowerPoint gave no image of a slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoImage {
    /// It draws them on Windows only.
    NotWindows,
    /// It isn't installed.
    NoPowerPoint,
    /// It didn't finish in this time.
    TooLong(Duration),
    /// It didn't answer: it was at something else, or a dialog was open in it.
    Busy,
    /// In its own words.
    Refused(String),
    /// There was no copy of the deck for it to open, in the system's words.
    NoCopy(String),
    /// PowerShell, which asks it, didn't run, in the system's words.
    NoPowerShell(String),
}

impl Images {
    /// The slides of either deck that a report draws open, so that an image
    /// serves: those of every pair that differs.
    pub fn wanted(comparison: &Comparison) -> [Vec<usize>; 2] {
        let pairs = || comparison.slides.iter().filter(|p| p.status != Status::Same);
        [
            pairs().filter_map(|p| Some(p.base.as_ref()?.index)).collect(),
            pairs().filter_map(|p| Some(p.other.as_ref()?.index)).collect(),
        ]
    }

    /// Those of them without an image, which the report draws as shapes and
    /// text.
    pub fn missing(&self, comparison: &Comparison) -> [Vec<usize>; 2] {
        let [mut base, mut other] = Self::wanted(comparison);
        base.retain(|n| !self.base.contains_key(n));
        other.retain(|n| !self.other.contains_key(n));
        [base, other]
    }
}

/// `3, 5-9`: slide numbers, those that follow one another as one.
pub fn numbers(slides: &[usize]) -> String {
    let mut slides = slides.to_vec();
    slides.sort_unstable();
    let runs = slides.chunk_by(|a, b| a + 1 == *b).map(|run| match run {
        [first, .., last] => format!("{first}-{last}"),
        _ => run[0].to_string(),
    });
    runs.collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Default, Clone)]
pub struct SlideImage {
    pub uri: String,
    /// Top-level tables by shape id, measured when exporting this image.
    pub tables: HashMap<u32, TableLayout>,
}

/// PowerPoint can reflow a table on opening the deck. These measurements
/// (EMU) belong only to the rendered image, never to the comparison.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TableLayout {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
    pub widths: Vec<i64>,
    pub heights: Vec<i64>,
}

impl TableLayout {
    fn fits(&self, table: &Table) -> bool {
        self.cx > 0
            && self.cy > 0
            && self.heights.len() == table.rows.len()
            && self.widths.len() == table_columns(table)
            && self.heights.iter().chain(&self.widths).all(|&size| size > 0)
    }
}

/// The slide size PowerPoint uses when a deck states none (16:9).
const DEFAULT_SIZE: Size = Size { cx: 12_192_000, cy: 6_858_000 };
/// A text box's default insets: 0.1 in left and right, 0.05 in top and bottom.
const INSET_X: f64 = 91_440.0;
const INSET_Y: f64 = 45_720.0;
const EMU_PER_POINT: f64 = 12_700.0;
/// Text with no size in effect is drawn at PowerPoint's default.
const DEFAULT_POINTS: f64 = 18.0;

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // Field markers (NUL) and other controls never reach the page.
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// `text` with the marked UTF-16 ranges wrapped in `<mark>`.
fn marked(text: &str, ranges: &[(u32, u32)]) -> String {
    let mut out = String::new();
    let mut unit = 0u32;
    let mut open = false;
    for c in text.chars() {
        let inside = ranges.iter().any(|&(s, e)| unit >= s && unit < e);
        if inside && !open {
            out.push_str("<mark>");
            open = true;
        } else if !inside && open {
            out.push_str("</mark>");
            open = false;
        }
        out.push_str(&esc(&c.to_string()));
        unit += c.len_utf16() as u32;
    }
    if open {
        out.push_str("</mark>");
    }
    out
}

/// The status as a class name.
const fn status_class(status: Status) -> &'static str {
    match status {
        Status::Same => "same",
        Status::Changed => "changed",
        Status::OnlyBase => "removed",
        Status::OnlyOther => "added",
        Status::Moved => "moved",
    }
}

/// The status as the report says it.
const fn status_label(status: Status) -> &'static str {
    match status {
        Status::Same => "같음",
        Status::Changed => "변경",
        Status::OnlyBase => "삭제",
        Status::OnlyOther => "추가",
        Status::Moved => "이동",
    }
}

const fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Deck => "프레젠테이션",
        Kind::Slide => "슬라이드",
        Kind::Shape => "도형",
        Kind::Text => "텍스트",
        Kind::Notes => "노트",
        Kind::Geometry => "위치/크기",
        Kind::Format => "서식",
        Kind::Table => "표",
        Kind::Picture => "그림",
        Kind::Chart => "차트",
        Kind::Comment => "메모",
        Kind::Section => "구역",
        Kind::Layout => "레이아웃",
        Kind::Master => "마스터",
        Kind::Theme => "테마",
    }
}

/// A property's name as the report says it. A name that is a path is
/// translated word by word, and what is only in the file's own terms stays.
fn property_label(name: &str) -> String {
    let mut words = name.split('.');
    let first = words.next().unwrap_or_default();
    // What follows these is a name somebody gave.
    let given = matches!(first, "customShows" | "embeddedFonts" | "tableStyles" | "parts");
    let label = |word: &str| {
        let (plain, index) = word.split_once('[').unwrap_or((word, ""));
        let index = index.trim_end_matches(']');
        let plain = property_word(plain).unwrap_or(plain);
        if index.is_empty() { plain.to_owned() } else { format!("{plain} {index}") }
    };
    let rest = words.map(|word| if given { word.to_owned() } else { label(word) });
    std::iter::once(label(first)).chain(rest).collect::<Vec<_>>().join(" ")
}

fn property_word(word: &str) -> Option<&'static str> {
    Some(match word {
        // The deck.
        "format" => "파일 형식",
        "slideSize" => "슬라이드 크기",
        "firstSlideNumber" | "bulletStart" => "시작 번호",
        "direction" => "방향",
        "embeddedFonts" => "포함된 글꼴",
        "customShows" => "재구성한 쇼",
        "macros" => "매크로",
        "passwordToModify" => "수정 암호",
        "tableStyles" => "표 스타일",
        "parts" => "그 밖의 파일",
        "masters" => "마스터 순서",
        "slides" => "슬라이드",
        "order" => "순서",
        // Slides, layouts, and masters.
        "layout" => "레이아웃",
        "layouts" => "레이아웃 순서",
        "background" => "배경",
        "masterShapes" => "마스터 도형 표시",
        "transition" => "화면 전환",
        "colorMap" => "테마 색 대응",
        "themeOverride" => "이 페이지의 테마",
        "animations" => "애니메이션",
        "timeline" => "애니메이션 순서",
        "shape" => "도형",
        "shapes" => "도형 수",
        "titleStyle" => "제목 스타일",
        "bodyStyle" => "본문 스타일",
        "otherStyle" => "그 밖의 스타일",
        "defaultTextStyle" => "기본 글자 스타일",
        "majorFont" => "제목 글꼴",
        "minorFont" => "본문 글꼴",
        "majorFontEastAsian" => "제목 한글 글꼴",
        "minorFontEastAsian" => "본문 한글 글꼴",
        "majorFontComplex" => "제목 복합 문자 글꼴",
        "minorFontComplex" => "본문 복합 문자 글꼴",
        "backgroundStyle" => "배경 스타일",
        "dk1" => "텍스트/배경 어두운 색 1",
        "lt1" => "텍스트/배경 밝은 색 1",
        "dk2" => "텍스트/배경 어두운 색 2",
        "lt2" => "텍스트/배경 밝은 색 2",
        "accent1" => "강조색 1",
        "accent2" => "강조색 2",
        "accent3" => "강조색 3",
        "accent4" => "강조색 4",
        "accent5" => "강조색 5",
        "accent6" => "강조색 6",
        "hlink" => "하이퍼링크 색",
        "folHlink" => "열어 본 하이퍼링크 색",
        // Shapes.
        "kind" => "종류",
        "name" => "이름",
        "hidden" => "숨김",
        "placeholder" => "개체 틀",
        "altText" => "대체 텍스트",
        "altTitle" => "대체 텍스트 제목",
        "link" => "링크",
        "hoverLink" => "마우스를 올릴 때 링크",
        "startsAt" => "연결선 시작",
        "endsAt" => "연결선 끝",
        "object" => "포함된 개체",
        "media" => "동영상이나 소리",
        "ink" => "잉크 그림",
        "diagram" => "SmartArt",
        "content" => "내용",
        "preview" => "미리 보기",
        "zOrder" => "쌓인 순서",
        "group" => "그룹",
        // Position and size.
        "geometry" => "위치와 크기",
        "x" => "가로 위치",
        "y" => "세로 위치",
        "width" => "너비",
        "height" => "높이",
        "rotation" | "rot" => "회전",
        "flipH" => "좌우 대칭",
        "flipV" => "상하 대칭",
        "childFrame" => "그룹 안 좌표",
        "columnWidths" => "열 너비",
        "rowHeights" => "행 높이",
        // Formatting of shapes and cells.
        "outline" => "모양",
        "adjustments" => "모양 조정",
        "fill" => "채우기",
        "line" | "ln" => "선",
        "effects" | "effect" => "효과",
        "scene3d" => "3차원 장면",
        "sp3d" => "3차원 서식",
        "style" => "스타일",
        "lineStyle" => "선 스타일",
        "fillStyle" => "채우기 스타일",
        "effectStyle" => "효과 스타일",
        "fontStyle" => "글꼴 스타일",
        "textBox" => "글상자",
        "anchor" => "세로 맞춤",
        "anchorCtr" => "가로 가운데",
        "autofit" => "자동 맞춤",
        "wrap" => "줄 바꿈",
        "warp" => "글자 모양 변형",
        "vert" => "글자 방향",
        "numCol" => "단 수",
        "spcCol" => "단 간격",
        "lIns" | "marginLeft" => "왼쪽 여백",
        "rIns" | "marginRight" => "오른쪽 여백",
        "tIns" | "marginTop" => "위쪽 여백",
        "bIns" | "marginBottom" => "아래쪽 여백",
        "borderLeft" => "왼쪽 테두리",
        "borderRight" => "오른쪽 테두리",
        "borderTop" => "위쪽 테두리",
        "borderBottom" => "아래쪽 테두리",
        "borderDiagonalDown" => "내려가는 대각선",
        "borderDiagonalUp" => "올라가는 대각선",
        // Text.
        "fields" => "필드",
        "level" => "수준",
        "align" => "맞춤",
        "indent" => "들여쓰기",
        "lineSpacing" => "줄 간격",
        "spaceBefore" => "단락 앞 간격",
        "spaceAfter" => "단락 뒤 간격",
        "bullet" => "글머리 기호",
        "bulletColor" => "글머리 기호 색",
        "bulletSize" => "글머리 기호 크기",
        "bulletFont" => "글머리 기호 글꼴",
        "bulletPicture" => "글머리 기호 그림",
        "font" => "글꼴",
        "fontEastAsian" => "한글 글꼴",
        "fontComplex" => "복합 문자 글꼴",
        "size" => "크기",
        "color" | "colors" => "색",
        "bold" => "굵게",
        "italic" => "기울임꼴",
        "underline" => "밑줄",
        "strike" => "취소선",
        "highlight" => "강조색",
        "baseline" => "위/아래 첨자",
        "caps" => "대문자",
        "spacing" => "글자 간격",
        "kerning" => "커닝",
        "equation" => "수식",
        // Charts. A series, an axis, or a label shares some words above.
        "categoryAxis" => "가로(항목) 축",
        "valueAxis" => "세로(값) 축",
        "seriesAxis" => "계열 축",
        "secondaryCategoryAxis" => "보조 가로(항목) 축",
        "secondaryValueAxis" => "보조 세로(값) 축",
        "secondarySeriesAxis" => "보조 계열 축",
        "secondaryAxis" => "보조 축",
        "legend" => "범례",
        "labels" => "데이터 레이블",
        "shows" => "표시 내용",
        "unset" => "표시 여부가 정해지지 않은 내용",
        "separator" => "구분 기호",
        "trendline" => "추세선",
        "errorBars" => "오차 막대",
        "xErrorBars" => "가로 오차 막대",
        "yErrorBars" => "세로 오차 막대",
        "numberFormat" => "표시 형식",
        "point" => "데이터 요소",
        "sizes" => "거품 크기",
        "text" => "글자",
        "workbook" => "차트 데이터 파일",
        "drawing" => "차트 위 도형",
        "grouping" => "묶는 방식",
        "gapWidth" => "간격 너비",
        "overlap" => "계열 겹치기",
        "varyColors" => "요소마다 다른 색",
        "majorGridlines" => "주 눈금선",
        "minorGridlines" => "보조 눈금선",
        "majorTickMark" | "majorTickMarks" => "주 눈금",
        "minorTickMark" | "minorTickMarks" => "보조 눈금",
        "tickLabels" => "축 레이블",
        "max" => "최대값",
        "min" => "최소값",
        "majorUnit" => "주 단위",
        "minorUnit" => "보조 단위",
        "logBase" => "로그 눈금 간격",
        "position" => "위치",
        "marker" => "표식",
        "smooth" => "부드러운 선",
        "explosion" => "쪼개기",
        "plotArea" => "그림 영역",
        "chartArea" => "차트 영역",
        "dTable" => "데이터 표",
        "subtotals" => "합계로 표시한 요소",
        "view3D" => "3차원 회전",
        // SmartArt: its boxes, and the connectors between them.
        "dir" => "진행 방향",
        "unusedConnections" => "이어지지 않은 연결",
        "box" => "상자",
        "assistant" => "보조자",
        "connector" => "연결선",
        "fromParent" => "윗상자와의 연결선",
        "toNext" => "다음 상자와의 연결선",
        "unconnected" => "연결 끊김",
        "withPrevious" => "앞 문단과 함께",
        "hierBranch" => "아래 상자 배치",
        "custScaleX" => "너비 배율",
        "custScaleY" => "높이 배율",
        "custSzX" => "직접 정한 너비",
        "custSzY" => "직접 정한 높이",
        "custLinFactX" | "custLinFactNeighborX" => "가로로 옮긴 거리",
        "custLinFactY" | "custLinFactNeighborY" => "세로로 옮긴 거리",
        "custAng" => "직접 돌린 각도",
        "custFlipHor" => "직접 뒤집음(좌우)",
        "custFlipVert" => "직접 뒤집음(상하)",
        "custT" => "글자 크기를 직접 정함",
        // Tables, pictures, charts, and comments.
        "table" => "표",
        "cells" => "셀",
        "merged" => "병합",
        "span" => "병합 범위",
        "firstRow" => "머리글 행",
        "lastRow" => "요약 행",
        "firstCol" => "첫째 열",
        "lastCol" => "마지막 열",
        "bandRow" => "줄무늬 행",
        "bandCol" => "줄무늬 열",
        "image" => "그림",
        "crop" => "자르기",
        "linkedFile" => "연결된 파일",
        "chart" => "차트",
        "kinds" => "차트 종류",
        "title" => "제목",
        "categories" | "entry" => "항목",
        "values" => "값",
        "author" => "작성자",
        "replies" => "답글",
        "resolved" => "해결됨",
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Placement

/// A shape as drawn: its rectangle on the slide (EMU) and rotation, once
/// every group around it has mapped its child frame onto the slide.
#[derive(Clone, Copy)]
struct Placed {
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    degrees: f64,
}

/// Maps a group's child coordinates onto the slide.
#[derive(Clone, Copy)]
struct Frame {
    ox: f64,
    oy: f64,
    sx: f64,
    sy: f64,
    chx: f64,
    chy: f64,
}

const IDENTITY: Frame = Frame { ox: 0.0, oy: 0.0, sx: 1.0, sy: 1.0, chx: 0.0, chy: 0.0 };

fn place(g: &Geometry, f: Frame) -> Placed {
    Placed {
        x: f.ox + (g.x as f64 - f.chx) * f.sx,
        y: f.oy + (g.y as f64 - f.chy) * f.sy,
        cx: g.cx as f64 * f.sx,
        cy: g.cy as f64 * f.sy,
        degrees: g.rotation as f64 / 60_000.0,
    }
}

/// Every shape in drawing order (depth first, groups before their
/// members), each with where it lands; members are counted as the
/// comparison counts leaves.
fn placed(slide: &Slide) -> Vec<(&Shape, Option<Placed>)> {
    fn walk<'a>(shapes: &'a [Shape], frame: Frame, out: &mut Vec<(&'a Shape, Option<Placed>)>) {
        for shape in shapes {
            let at = shape.effective_geometry.or(shape.geometry).map(|g| place(&g, frame));
            out.push((shape, at));
            if shape.kind == ShapeKind::Group {
                let inner = match (shape.effective_geometry.or(shape.geometry), at) {
                    (Some(g), Some(p)) => {
                        let (chx, chy, chcx, chcy) = g.child.unwrap_or((g.x, g.y, g.cx, g.cy));
                        let scale = |to: f64, from: i64| if from > 0 { to / from as f64 } else { 1.0 };
                        Frame {
                            ox: p.x,
                            oy: p.y,
                            sx: scale(p.cx, chcx),
                            sy: scale(p.cy, chcy),
                            chx: chx as f64,
                            chy: chy as f64,
                        }
                    }
                    _ => frame,
                };
                walk(&shape.children, inner, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&slide.shapes, IDENTITY, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Differences and where they sit

/// Which drawn shape a change sits on: a leaf by its position (1-based, as
/// the comparison numbers them), a group by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Mark {
    Leaf(usize),
    Group(Option<u32>),
}

/// A difference on a paragraph: its report-wide number and that side's word
/// marks (character ranges).
type MarkedDifference = (usize, Vec<(u32, u32)>);

/// The differences (by report-wide number) on one drawn shape.
#[derive(Debug, Default)]
struct OnShape {
    whole: Vec<usize>,
    /// By 1-based paragraph, with that side's word marks.
    paragraphs: BTreeMap<usize, Vec<MarkedDifference>>,
    /// By 1-based row and column; a whole row or column is listed on each
    /// of its cells.
    cells: BTreeMap<(usize, usize), Vec<usize>>,
    rows: BTreeMap<usize, Vec<usize>>,
    columns: BTreeMap<usize, Vec<usize>>,
}

/// One side's differences: on its shapes, on the slide as a whole, and
/// off the slide (notes, comments, and shapes the comparison names but the
/// drawing cannot find).
#[derive(Debug, Default)]
struct OnSide {
    shapes: HashMap<Mark, OnShape>,
    slide: Vec<usize>,
    off: Vec<usize>,
}

/// One numbered difference: the change and which side it shows on.
struct Difference<'a> {
    source: Source<'a>,
    pair: Option<&'a SlidePair>,
}

enum Source<'a> {
    Slide(&'a Change),
    /// A replaced table as one difference, standing for these changes.
    Replaced(&'a TablePair, Vec<&'a Change>),
    Deck(&'a ObjectChange),
}

impl OnSide {
    fn add(&mut self, n: usize, change: &Change, side: &Side, marks: Option<Vec<(u32, u32)>>) {
        let on_slide = matches!(change.kind, Kind::Slide) && side.shape.is_none();
        if on_slide {
            self.slide.push(n);
            return;
        }
        let Some(shape) = side.shape.as_ref().filter(|_| !matches!(change.kind, Kind::Notes | Kind::Comment)) else {
            self.off.push(n);
            return;
        };
        let key = if shape.position == 0 { Mark::Group(shape.id) } else { Mark::Leaf(shape.position) };
        let on = self.shapes.entry(key).or_default();
        match (change.kind, side.paragraph, side.row, side.column) {
            // A cell's formatting is drawn on the cell, ahead of its paragraph.
            (Kind::Table | Kind::Format, _, Some(r), Some(c)) => on.cells.entry((r, c)).or_default().push(n),
            (Kind::Text | Kind::Format, Some(p), _, _) => {
                on.paragraphs.entry(p).or_default().push((n, marks.unwrap_or_default()));
            }
            (Kind::Table, _, Some(r), None) => on.rows.entry(r).or_default().push(n),
            (Kind::Table, _, None, Some(c)) => on.columns.entry(c).or_default().push(n),
            _ => on.whole.push(n),
        }
    }
}

/// The pairs as the report lists them: in the later deck's order, each
/// removed slide after the slide it followed in the earlier one. The
/// comparison lists them by the earlier deck, added slides last.
fn reading_order(comparison: &Comparison) -> Vec<&SlidePair> {
    let mut pairs: Vec<&SlidePair> = comparison.slides.iter().filter(|p| p.other.is_some()).collect();
    pairs.sort_by_key(|p| p.other.as_ref().map(|r| r.index));
    let mut removed: Vec<&SlidePair> = comparison.slides.iter().filter(|p| p.other.is_none()).collect();
    removed.sort_by_key(|p| p.base.as_ref().map(|r| r.index));
    for pair in removed {
        let before = |p: &SlidePair| p.base.as_ref().zip(pair.base.as_ref()).is_some_and(|(p, r)| p.index < r.index);
        let followed =
            pairs.iter().enumerate().filter(|(_, p)| before(p)).max_by_key(|(_, p)| p.base.as_ref().map(|r| r.index));
        pairs.insert(followed.map_or(0, |(i, _)| i + 1), pair);
    }
    pairs
}

/// The replaced table a change belongs to, when the report folds it: its
/// rows, columns, and cells, and what changed on the shape itself. Position
/// and formatting stay apart, for the formatting toggle to show or hide.
fn replaced_table<'a>(pair: &'a SlidePair, change: &Change) -> Option<&'a TablePair> {
    let on = |c: &Change, t: &TablePair| {
        let sits = |side: &Option<Side>, shape: &ShapeRef| {
            side.as_ref().is_none_or(|s| s.shape.as_ref().is_some_and(|s| s.position == shape.position))
        };
        sits(&c.base, &t.base) && sits(&c.other, &t.other)
    };
    if change.kind != Kind::Table && !(change.kind == Kind::Shape && change.status == Status::Changed) {
        return None;
    }
    pair.table_pairs.iter().filter(|t| t.replaced).find(|t| {
        // `--kind` can leave the rows and columns out; then nothing is folded.
        on(change, t) && pair.changes.iter().any(|c| c.kind == Kind::Table && on(c, t))
    })
}

/// Every difference in report order, and where each pair's differences sit
/// on each side, by pair in that order.
fn differences<'a>(
    comparison: &'a Comparison,
    pairs: &[&'a SlidePair],
) -> (Vec<Difference<'a>>, Vec<(OnSide, OnSide)>) {
    let mut all = Vec::new();
    let mut sides = Vec::new();
    for &pair in pairs {
        let (mut a, mut b) = (OnSide::default(), OnSide::default());
        // Where each replaced table's one difference is, by its base shape.
        let mut replaced: HashMap<usize, usize> = HashMap::new();
        for c in &pair.changes {
            let n = all.len();
            if let Some(table) = replaced_table(pair, c) {
                let at = *replaced.entry(table.base.position).or_insert(n);
                if at == n {
                    for (side, shape) in [(&mut a, &table.base), (&mut b, &table.other)] {
                        side.shapes.entry(Mark::Leaf(shape.position)).or_default().whole.push(n);
                    }
                    all.push(Difference { source: Source::Replaced(table, Vec::new()), pair: Some(pair) });
                }
                if let Source::Replaced(_, folded) = &mut all[at].source {
                    folded.push(c);
                }
                continue;
            }
            let marks = c.marks.as_ref();
            if let Some(side) = &c.base {
                a.add(n, c, side, marks.map(|m| m.ranges(Part::Removed)));
            }
            if let Some(side) = &c.other {
                b.add(n, c, side, marks.map(|m| m.ranges(Part::Added)));
            }
            // A slide added or removed whole has nothing to point at on the
            // missing side; its empty slide frame stands for it there.
            let whole = matches!(c.kind, Kind::Slide)
                && [&c.base, &c.other].iter().all(|side| side.as_ref().is_none_or(|side| side.shape.is_none()));
            if whole {
                if c.base.is_none() {
                    a.slide.push(n);
                }
                if c.other.is_none() {
                    b.slide.push(n);
                }
            }
            all.push(Difference { source: Source::Slide(c), pair: Some(pair) });
        }
        sides.push((a, b));
    }
    for o in &comparison.objects {
        all.push(Difference { source: Source::Deck(o), pair: None });
    }
    (all, sides)
}

/// The attributes that make an element a difference target: its numbers,
/// the status of the first, and keyboard focus.
fn target(numbers: &[usize], statuses: &[Status]) -> String {
    let Some(&first) = numbers.first() else { return String::new() };
    let list = numbers.iter().map(usize::to_string).collect::<Vec<_>>().join(" ");
    format!(r#" data-d="{list}" data-s="{}" tabindex="-1""#, status_class(statuses[first]))
}

// ---------------------------------------------------------------------------
// Drawing

/// Font size in points from a run's or paragraph's effective formatting.
fn points(format: &crate::model::Format) -> Option<f64> {
    format.get("size").and_then(|s| s.trim_end_matches("pt").parse().ok())
}

fn bold(format: &crate::model::Format) -> bool {
    format.get("bold").is_some_and(|v| v == "1" || v == "true")
}

/// The CSS for a paragraph: size relative to the slide's width, weight,
/// alignment, and indent by outline level.
fn paragraph_style(p: &Paragraph, slide_cx: f64) -> String {
    let first = p.runs.iter().find(|r| !r.text.is_empty());
    let size = first.and_then(|r| points(&r.effective)).or_else(|| points(&p.effective)).unwrap_or(DEFAULT_POINTS);
    let mut style = format!("font-size:{:.3}cqw", size * EMU_PER_POINT * 100.0 / slide_cx);
    if first.is_some_and(|r| bold(&r.effective)) {
        style.push_str(";font-weight:700");
    }
    match p.effective.get("align").map(String::as_str) {
        Some("ctr") => style.push_str(";text-align:center"),
        Some("r") => style.push_str(";text-align:right"),
        Some("just" | "dist") => style.push_str(";text-align:justify"),
        _ => {}
    }
    if p.level > 0 {
        let _ = write!(style, ";padding-left:{}em", f64::from(p.level) * 1.5);
    }
    style
}

/// How a paragraph without a text reads where it stands for an empty box of a
/// `SmartArt`. No other is ever listed.
const EMPTY_BOX: &str = "(빈 상자)";

/// A side's text as the report says it.
fn text_of(side: &Side) -> Option<&str> {
    let text = side.text.as_deref()?;
    let is_box = text.is_empty() && side.paragraph.is_some() && side.row.is_none();
    Some(if is_box { EMPTY_BOX } else { text })
}

/// A shape's paragraphs, each its own element so a difference can sit on it.
fn paragraphs(out: &mut String, text: &[Paragraph], on: Option<&OnShape>, statuses: &[Status], slide_cx: f64) {
    for (i, p) in text.iter().enumerate() {
        let here = on.and_then(|on| on.paragraphs.get(&(i + 1)));
        let numbers: Vec<usize> = here.map(|v| v.iter().map(|(n, _)| *n).collect()).unwrap_or_default();
        let ranges: Vec<(u32, u32)> =
            here.map(|v| v.iter().flat_map(|(_, m)| m.iter().copied()).collect()).unwrap_or_default();
        let content = p.text();
        let body = match content.as_str() {
            "" if numbers.is_empty() => "\u{200b}".to_owned(),
            "" => EMPTY_BOX.to_owned(),
            text => marked(text, &ranges),
        };
        let _ = write!(
            out,
            r#"<p class="para{}" style="{}"{}>{body}</p>"#,
            if numbers.is_empty() { "" } else { " d" },
            paragraph_style(p, slide_cx),
            target(&numbers, statuses)
        );
    }
}

fn table_columns(table: &Table) -> usize {
    table.rows.iter().map(Vec::len).max().unwrap_or(0).max(table.widths.len())
}

fn table_grid(
    out: &mut String,
    table: &Table,
    layout: Option<&TableLayout>,
    on: Option<&OnShape>,
    statuses: &[Status],
    slide_cx: f64,
) {
    let columns = table_columns(table);
    let track = |sizes: &[i64], count: usize| {
        (0..count)
            .map(|i| match sizes.get(i) {
                Some(&w) if w > 0 => format!("{w}fr"),
                _ => "1fr".to_owned(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let _ = write!(
        out,
        r#"<div class="grid" style="grid-template-columns:{};grid-template-rows:{}">"#,
        track(layout.map_or(&table.widths, |l| &l.widths), columns),
        track(layout.map_or(&table.heights, |l| &l.heights), table.rows.len())
    );
    let missing = crate::model::Cell {
        text: Vec::new(),
        merged: true,
        span: (1, 1),
        list_style: None,
        fill: None,
        look: std::sync::Arc::default(),
    };
    for (r, row) in table.rows.iter().enumerate() {
        // A short row's missing cells are drawn only to hold a difference,
        // so only those positions are visited beyond the stored cells.
        let mut visit: std::collections::BTreeSet<usize> = (0..row.len()).collect();
        if let Some(on) = on {
            let r1 = r + 1;
            visit.extend(on.cells.range((r1, 1)..=(r1, usize::MAX)).map(|(&(_, c1), _)| c1 - 1));
            visit.extend(on.columns.keys().map(|c1| c1 - 1));
            if row.is_empty() && on.rows.contains_key(&r1) {
                visit.insert(0);
            }
        }
        for c in visit.into_iter().filter(|&c| c < columns) {
            let cell = row.get(c).unwrap_or(&missing);
            let (r1, c1) = (r + 1, c + 1);
            let mut numbers: Vec<usize> = Vec::new();
            if let Some(on) = on {
                for list in [on.cells.get(&(r1, c1)), on.rows.get(&r1), on.columns.get(&c1)].into_iter().flatten() {
                    numbers.extend(list);
                }
            }
            // A cell covered by a merge is drawn by the cell that spans it,
            // unless a difference sits on it.
            if cell.merged && numbers.is_empty() {
                continue;
            }
            let (cs, rs) = if cell.merged { (1, 1) } else { cell.span };
            let _ = write!(
                out,
                r#"<div class="cell{}" style="grid-area:{r1}/{c1}/span {rs}/span {cs}"{}>"#,
                if numbers.is_empty() { "" } else { " d" },
                target(&numbers, statuses)
            );
            paragraphs(out, &cell.text, None, statuses, slide_cx);
            out.push_str("</div>");
        }
    }
    out.push_str("</div>");
}

/// One side's slide: shapes placed by their effective geometry through
/// their groups, with their text and tables, and the differences on them.
fn slide_box(
    out: &mut String,
    slide: Option<&Slide>,
    size: Size,
    on: &OnSide,
    statuses: &[Status],
    image: Option<&SlideImage>,
) {
    let ratio = format!("{} / {}", size.cx.max(1), size.cy.max(1));
    let Some(slide) = slide else {
        let _ = write!(
            out,
            r#"<div class="frame"><div class="slide none{}" style="aspect-ratio:{ratio}"{}><span>슬라이드 없음</span></div></div>"#,
            if on.slide.is_empty() { "" } else { " d" },
            target(&on.slide, statuses)
        );
        return;
    };
    let mut class = String::from("slide");
    for (flag, name) in [(slide.hidden, " hidden"), (image.is_some(), " imaged"), (!on.slide.is_empty(), " d")] {
        if flag {
            class.push_str(name);
        }
    }
    let background = image.map_or(String::new(), |img| format!(";background-image:url('{}')", img.uri));
    let _ = write!(
        out,
        r#"<div class="frame"><div class="{class}" style="aspect-ratio:{ratio}{background}"{}>"#,
        target(&on.slide, statuses)
    );
    let (w, h) = (size.cx.max(1) as f64, size.cy.max(1) as f64);
    // Shapes with no position written or inherited are listed under the
    // slide instead, so a difference on them still shows.
    let mut unplaced = String::new();
    let mut leaf = 0usize;
    for (shape, mut at) in placed(slide) {
        let group = shape.kind == ShapeKind::Group;
        let key = if group {
            Mark::Group(shape.id)
        } else {
            leaf += 1;
            Mark::Leaf(leaf)
        };
        let here = on.shapes.get(&key);
        let whole = here.map(|o| o.whole.as_slice()).unwrap_or_default();
        let marked_class = if whole.is_empty() { "" } else { " d" };
        let mut inner = String::new();
        if let Some(table) = &shape.table {
            let layout = image.and_then(|img| img.tables.get(&shape.id?)).filter(|l| l.fits(table));
            if let Some(l) = layout {
                at = Some(Placed {
                    x: l.x as f64,
                    y: l.y as f64,
                    cx: l.cx as f64,
                    cy: l.cy as f64,
                    degrees: at.map_or(0.0, |p| p.degrees),
                });
            }
            table_grid(&mut inner, table, layout, here, statuses, w);
        } else if let Some(text) = &shape.text {
            paragraphs(&mut inner, text, here, statuses, w);
        }
        let Some(p) = at else {
            if !group {
                let _ = write!(
                    unplaced,
                    r#"<div class="shape unplaced{marked_class}" title="{}"{}>{inner}</div>"#,
                    esc(&shape.name),
                    target(whole, statuses)
                );
            }
            continue;
        };
        let mut style = format!(
            "left:{:.3}%;top:{:.3}%;width:{:.3}%;height:{:.3}%",
            p.x * 100.0 / w,
            p.y * 100.0 / h,
            p.cx * 100.0 / w,
            p.cy * 100.0 / h
        );
        if shape.table.is_none() && !group {
            let _ = write!(style, ";padding:{:.3}cqw {:.3}cqw", INSET_Y * 100.0 / w, INSET_X * 100.0 / w);
        }
        if p.degrees != 0.0 {
            let _ = write!(style, ";transform:rotate({:.2}deg)", p.degrees);
        }
        let _ = write!(
            out,
            r#"<div class="shape k-{}{}{marked_class}" style="{style}" title="{}"{}>{inner}</div>"#,
            format!("{:?}", shape.kind).to_lowercase(),
            if group { " group" } else { "" },
            esc(&shape.name),
            target(whole, statuses)
        );
    }
    out.push_str("</div></div>");
    if !unplaced.is_empty() {
        let _ = write!(out, r#"<div class="unplaced-list" title="자체 위치가 없는 도형">{unplaced}</div>"#);
    }
}

/// Where a side of a change is, in words: the shape and the paragraph,
/// cell, row, or column.
fn location(side: &Side) -> String {
    let mut at = Vec::new();
    if let Some(shape) = &side.shape {
        at.push(shape.name.clone());
    }
    if let Some(p) = side.paragraph {
        at.push(format!("{p}번째 문단"));
    }
    match (side.row, side.column) {
        (Some(r), Some(c)) => at.push(format!("{r}행 {c}열")),
        (Some(r), None) => at.push(format!("{r}행")),
        (None, Some(c)) => at.push(format!("{c}열")),
        (None, None) => {}
    }
    at.join(" · ")
}

/// A property value as text.
fn shown(v: &Value) -> String {
    match v {
        Value::Null => "(없음)".to_owned(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// A difference's text once, as `[part, text]` pieces: a text both sides
/// have (its format or place changed), or a changed paragraph by its word
/// marks. Null when one side has no text or the two share too little to be
/// read as one.
fn merged(c: &Change) -> Value {
    let text = |side: &Option<Side>| side.as_ref().and_then(text_of).map(str::to_owned);
    let (Some(base), Some(other)) = (text(&c.base), text(&c.other)) else { return Value::Null };
    if base == other {
        return json!([["same", fold(&base)]]);
    }
    let Some(marks) = &c.marks else { return Value::Null };
    let [base, other] = [base, other].map(|text| text.encode_utf16().collect::<Vec<u16>>());
    let cut = |units: &[u16], start: u32, end: u32| String::from_utf16_lossy(&units[start as usize..end as usize]);
    marks
        .0
        .iter()
        .map(|&(part, start, end)| match part {
            Part::Same => json!(["same", fold(&cut(&base, start, end))]),
            Part::Removed => json!(["old", cut(&base, start, end)]),
            Part::Added => json!(["new", cut(&other, start, end)]),
        })
        .collect()
}

/// How much of an unchanged stretch stays at each of its ends, in
/// characters, and the least it must hide for folding to be worth it.
const CONTEXT: usize = 24;
const MIN_HIDDEN: usize = 16;

/// A long unchanged stretch cut to its two ends, at word boundaries where
/// there are any.
fn fold(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 * CONTEXT + MIN_HIDDEN {
        return text.to_owned();
    }
    // One character more than an end keeps, so that a boundary right at its
    // edge is seen.
    let (head, tail) = (&chars[..=CONTEXT], &chars[chars.len() - CONTEXT - 1..]);
    let head = &head[..head.iter().rposition(|c| c.is_whitespace()).filter(|&i| i > 0).unwrap_or(CONTEXT)];
    let tail = &tail[tail.iter().position(|c| c.is_whitespace()).filter(|&i| i < CONTEXT).unwrap_or(0) + 1..];
    head.iter().chain(&[' ', '…', ' ']).chain(tail).collect()
}

/// The difference of a changed text, paragraph or table cell, whose two
/// sides are each one number (`number::dif`), or null.
fn number_dif(c: &Change) -> Value {
    fn text(side: Option<&Side>) -> Option<&str> {
        side?.text.as_deref()
    }
    let found = match (c.kind, c.status, text(c.base.as_ref()), text(c.other.as_ref())) {
        (Kind::Text | Kind::Table | Kind::Notes, Status::Changed, Some(base), Some(other)) => number::dif(base, other),
        _ => None,
    };
    found.map_or(Value::Null, |d| json!(d))
}

/// How many of a replaced table's rows and columns only one side has.
fn unmatched(folded: &[&Change], status: Status) -> String {
    let count = |row: bool| {
        let on = |s: &Side| if row { s.row.is_some() } else { s.column.is_some() };
        folded
            .iter()
            .filter(|c| c.kind == Kind::Table && c.status == status)
            .filter(|c| c.base.as_ref().or(c.other.as_ref()).is_some_and(on))
            .count()
    };
    let parts: Vec<String> = [(count(true), "행"), (count(false), "열")]
        .into_iter()
        .filter(|&(n, _)| n > 0)
        .map(|(n, what)| format!("{what} {n}개"))
        .collect();
    format!("{} {}", parts.join(", "), status_label(status))
}

/// Whether the 서식 toggle hides a change: formatting, and a slide's layout
/// or a shape's name when nothing else about it changed. Neither is content:
/// what another layout does to the slide is reported as its own changes, and
/// a name shows nowhere on the slide.
fn is_formatting(c: &Change) -> bool {
    let only = |name| !c.properties.is_empty() && c.properties.iter().all(|p| p.name == name);
    match c.kind {
        Kind::Format => true,
        Kind::Slide => only("layout"),
        Kind::Shape => only("name"),
        _ => false,
    }
}

/// The page's data for one difference: what the card and the off-slide
/// list show.
fn difference_data(d: &Difference<'_>) -> Value {
    let props = |p: &[crate::diff::Property]| -> Vec<Value> {
        p.iter().map(|p| json!([property_label(&p.name), shown(&p.base), shown(&p.other)])).collect()
    };
    match &d.source {
        Source::Slide(c) => {
            let side =
                |s: &Option<Side>| s.as_ref().map(|s| json!({"slide": s.slide, "at": location(s), "text": text_of(s)}));
            json!({
                "id": c.id,
                "pair": d.pair.map(|p| p.id.as_str()),
                "place": d.pair.map(slide_name),
                "kind": kind_label(c.kind),
                // The 서식 toggle hides these.
                "format": is_formatting(c),
                // Drawn in their own colour, apart from edits of content.
                "geometry": c.kind == Kind::Geometry,
                "status": status_class(c.status),
                "label": status_label(c.status),
                "base": side(&c.base),
                "other": side(&c.other),
                "props": props(&c.properties),
                "merged": merged(c),
                "dif": number_dif(c),
            })
        }
        Source::Replaced(table, folded) => {
            let side = |s: &ShapeRef, status| json!({"at": s.name, "text": unmatched(folded, status)});
            // What changed on the table itself; its cells are on the slides.
            let own = |c: &&&Change| c.base.as_ref().is_some_and(|s| s.row.is_none() && s.column.is_none());
            let own: Vec<Value> = folded.iter().filter(own).flat_map(|c| props(&c.properties)).collect();
            json!({
                "id": format!("{}:table:{}:{}", d.pair.map_or("", |p| p.id.as_str()), table.base.position, table.other.position),
                "pair": d.pair.map(|p| p.id.as_str()),
                "place": d.pair.map(slide_name),
                "kind": kind_label(Kind::Table),
                "status": status_class(Status::Changed),
                "label": "전체 교체",
                "base": side(&table.base, Status::OnlyBase),
                "other": side(&table.other, Status::OnlyOther),
                "props": own,
            })
        }
        Source::Deck(o) => {
            let name = |v: &Option<Value>| v.as_ref().map(|v| json!({"text": shown(v)}));
            json!({
                "id": o.id,
                "pair": "objects",
                "place": "프레젠테이션 전체",
                "kind": kind_label(o.kind),
                "status": status_class(o.status),
                "label": status_label(o.status),
                "base": name(&o.base),
                "other": name(&o.other),
                "props": props(&o.properties),
            })
        }
    }
}

/// Differences that have no place on the slide (notes, comments, and
/// shapes the drawing cannot find), as a short list under the slide.
fn off_slide(out: &mut String, numbers: &[usize], all: &[Difference<'_>], statuses: &[Status], base: bool) {
    if numbers.is_empty() {
        return;
    }
    out.push_str(r#"<ul class="off">"#);
    for &n in numbers {
        let Source::Slide(c) = &all[n].source else { continue };
        let side = if base { c.base.as_ref() } else { c.other.as_ref() };
        let text = side.and_then(|s| s.text.as_deref()).unwrap_or_default();
        let _ = write!(
            out,
            r#"<li class="d"{}><b>{}</b> <span class="said">{}</span></li>"#,
            target(&[n], statuses),
            kind_label(c.kind),
            esc(text)
        );
    }
    out.push_str("</ul>");
}

/// The slide's number in the later deck; a removed slide has only its old one.
fn slide_label(pair: &SlidePair) -> String {
    match (&pair.base, &pair.other) {
        (_, Some(r)) => r.index.to_string(),
        (Some(r), None) => format!("이전 {}", r.index),
        (None, None) => String::new(),
    }
}

/// Where a copied difference is, for a reader without the report: the slide
/// in the later deck, and its number in the earlier one if that differs.
fn slide_name(pair: &SlidePair) -> String {
    match (&pair.base, &pair.other) {
        (Some(a), Some(b)) if a.index != b.index => format!("슬라이드 {} (이전 {})", b.index, a.index),
        (_, Some(r)) => format!("슬라이드 {}", r.index),
        (Some(r), None) => format!("이전 슬라이드 {}", r.index),
        (None, None) => String::new(),
    }
}

/// A pair's slide number, or both numbers where the two sides differ.
fn pair_number(pair: &SlidePair) -> String {
    match (&pair.base, &pair.other) {
        (Some(a), Some(b)) if a.index != b.index => format!("{} → {}", a.index, b.index),
        _ => slide_label(pair),
    }
}

fn pair_title(pair: &SlidePair) -> String {
    let title = pair.other.as_ref().or(pair.base.as_ref()).and_then(|r| r.title.clone()).unwrap_or_default();
    if pair.inferred { format!("[추정 매칭] {title}") } else { title }
}

const STYLE: &str = include_str!("html/report.css");
const SCRIPT: &str = include_str!("html/report.js");

/// JSON for an inline `<script>`: with `<`, `>`, and `&` escaped, no text
/// can end the element early or put the parser in its `<!--` state.
fn inline_json(value: &Value) -> String {
    value.to_string().replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026")
}

/// The report as one HTML document. `images` is what PowerPoint drew of the
/// slides, `None` where it was not asked.
pub fn render(comparison: &Comparison, base: &Presentation, other: &Presentation, images: Option<&Images>) -> String {
    let pairs = reading_order(comparison);
    let (all, sides) = differences(comparison, &pairs);
    let statuses: Vec<Status> = all
        .iter()
        .map(|d| match &d.source {
            Source::Slide(c) => c.status,
            Source::Replaced(..) => Status::Changed,
            Source::Deck(o) => o.status,
        })
        .collect();
    let mut out = String::new();
    let title = format!("{} → {}", comparison.base.file, comparison.other.file);
    let _ = write!(
        out,
        r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title><style>{STYLE}</style></head><body>"#,
        esc(&title)
    );
    header(&mut out, comparison, all.len());
    out.push_str("<main>");
    out.push_str(r#"<div class="side" id="side">"#);
    toggles(&mut out, pairs.iter().any(|p| p.status != Status::Same));
    slide_list(&mut out, comparison, &pairs, &all);
    key_list(&mut out);
    out.push_str("</div>");
    out.push_str(r#"<div id="pairs">"#);
    for notice in notices(comparison, base, other) {
        let _ = write!(out, r#"<p class="warn">{}</p>"#, esc(&notice));
    }
    if let Some((notice, why)) = images.and_then(|images| without_image(images, comparison)) {
        let _ = write!(out, r#"<p class="warn" title="{}">{}</p>"#, esc(&why), esc(&notice));
    }
    for (&pair, (on_a, on_b)) in pairs.iter().zip(&sides) {
        // An unchanged slide starts collapsed to its heading, so the changed
        // slides are not lost among full-size copies of identical ones.
        let collapsed = pair.status == Status::Same;
        let _ = write!(
            out,
            r#"<section class="pair {}" id="{}">{}<h2><span class="no">{}</span> {} <span class="status{}">{}</span></h2>{}"#,
            status_class(pair.status),
            esc(&pair.id),
            if collapsed { "<details><summary>" } else { "" },
            pair_number(pair),
            esc(&pair_title(pair)),
            if collapsed { String::new() } else { format!(" tone {}", status_class(pair.status)) },
            status_label(pair.status),
            if collapsed { "</summary>" } else { "" }
        );
        if let (Some(x), Some(y)) = (&pair.base, &pair.other) {
            let count = |deck: &Presentation, index: usize| {
                deck.slides[index - 1].all_shapes().filter(|s| s.table.is_some()).count()
            };
            let (m, n) = (count(base, x.index), count(other, y.index));
            if m + n > 0 {
                let k = pair.table_pairs.len();
                let cells: usize = pair.table_pairs.iter().map(|p| p.compared_cells).sum();
                let interior: usize = pair.table_pairs.iter().map(|p| p.interior_cells).sum();
                let inferred = pair.table_pairs.iter().filter(|p| p.inferred).count();
                let _ = write!(
                    out,
                    r#"<p class="coverage">표 {k}쌍 연결 (추정 {inferred}쌍) | {cells}셀 비교 (첫 행과 열 제외 {interior}셀) | 미연결 표 이전 {}, 이후 {}"#,
                    m - k,
                    n - k
                );
                if cells == 0 {
                    out.push_str(" | 셀 비교 안 됨");
                } else if interior == 0 {
                    out.push_str(" | 머리글과 첫 열만 비교");
                } else if inferred > 0 {
                    out.push_str(" | 대응이 확인된 행과 열만 비교");
                }
                out.push_str("</p>");
            }
        }
        for id in &pair.related {
            if let Some(target) = pairs.iter().find(|p| p.id == *id) {
                let _ = write!(
                    out,
                    r##"<a class="coverage" href="#{}">관련 표 후보 {}</a> "##,
                    esc(id),
                    pair_number(target)
                );
            }
        }
        out.push_str(r#"<div class="panes">"#);
        for (is_base, label, deck, r, on, images) in [
            (true, &comparison.base.file, base, &pair.base, on_a, images.map(|i| &i.base)),
            (false, &comparison.other.file, other, &pair.other, on_b, images.map(|i| &i.other)),
        ] {
            let slide = r.as_ref().and_then(|r| deck.slides.get(r.index.wrapping_sub(1)).map(|s| (s, r.index)));
            let image = slide.and_then(|(_, n)| images.and_then(|m| m.get(&n)));
            let _ = write!(
                out,
                r#"<div class="pane {}"><div class="pane-label"><b>{}</b> {}<span class="file">{}</span></div>"#,
                if is_base { "base" } else { "other" },
                if is_base { "이전" } else { "이후" },
                slide.map_or(String::new(), |(_, n)| format!("<span class=\"no\">슬라이드 {n}</span> ")),
                esc(label)
            );
            slide_box(&mut out, slide.map(|(s, _)| s), deck.slide_size.unwrap_or(DEFAULT_SIZE), on, &statuses, image);
            off_slide(&mut out, &on.off, &all, &statuses, is_base);
            out.push_str("</div>");
        }
        out.push_str(if collapsed { "</div></details></section>" } else { "</div></section>" });
    }
    if !comparison.objects.is_empty() {
        out.push_str(r#"<section class="pair changed" id="objects"><h2>프레젠테이션 전체 <span class="status">속성, 구역, 레이아웃, 마스터, 테마</span></h2><ul class="off deck">"#);
        let first = all.len() - comparison.objects.len();
        for (i, o) in comparison.objects.iter().enumerate() {
            let name = o.other.as_ref().or(o.base.as_ref()).map(shown).unwrap_or_default();
            let _ = write!(
                out,
                r#"<li class="d"{}><b>{}</b> <span class="said">{}</span> <span class="status">{}</span></li>"#,
                target(&[first + i], &statuses),
                kind_label(o.kind),
                esc(&name),
                status_label(o.status)
            );
        }
        out.push_str("</ul></section>");
    }
    let data: Vec<Value> = all.iter().map(difference_data).collect();
    let _ = writeln!(
        out,
        r#"</div></main><div id="tip" role="group" aria-label="차이 설명" hidden></div><div id="desc" hidden></div><script type="application/json" id="diffs">{}</script><script>{SCRIPT}</script></body></html>"#,
        inline_json(&Value::Array(data))
    );
    out
}

fn header(out: &mut String, comparison: &Comparison, total: usize) {
    let summary = crate::diff::summarize(comparison);
    let _ = write!(
        out,
        r#"<header><button type="button" id="panel" aria-expanded="true" aria-controls="side" aria-label="왼쪽 패널" title="왼쪽 패널 숨기기 또는 보이기 (B)"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M6 2.5v11"/></svg></button><div class="files"><span class="file base" title="{0}">{0}</span><svg viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.5" role="img" aria-label="에서"><path d="M1 7h11M8 3l4 4-4 4"/></svg><span class="file other" title="{1}">{1}</span></div><div class="counts">"#,
        esc(&comparison.base.file),
        esc(&comparison.other.file)
    );
    if [summary.slides_changed, summary.slides_only_other, summary.slides_only_base, summary.slides_moved] != [0; 4] {
        out.push_str("<span>슬라이드</span>");
    }
    for (n, what, class) in [
        (summary.slides_changed, "변경", "changed"),
        (summary.slides_only_other, "추가", "added"),
        (summary.slides_only_base, "삭제", "removed"),
        (summary.slides_moved, "이동", "moved"),
    ] {
        if n > 0 {
            let _ = write!(out, r#"<span class="count tone {class}">{what} <b>{n}</b></span>"#);
        }
    }
    out.push_str(r#"</div><div class="find" role="search"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3.5 3.5"/></svg><input type="search" id="find" placeholder="검색 (/)" aria-label="슬라이드 내용 검색" autocomplete="off" spellcheck="false" enterkeyhint="search"><output id="found" aria-live="polite"></output><span class="go" title="다음 결과 (Enter), 이전 결과 (Shift+Enter)"><kbd>Enter</kbd> 다음</span><span class="hop"><button type="button" id="prevhit" aria-label="이전 검색 결과"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3.5 10 8 5.5l4.5 4.5"/></svg></button><button type="button" id="nexthit" aria-label="다음 검색 결과"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3.5 6 8 10.5 12.5 6"/></svg></button></span><label title="변경된 내용에서만 검색 (Alt+C)"><input type="checkbox" role="switch" id="findin" aria-keyshortcuts="Alt+C"> 변경 내역만<kbd aria-hidden="true">Alt+C</kbd></label></div><div class="ride"><button type="button" id="prevslide" aria-label="이전 변경 슬라이드"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M8 3.5 3.5 8 8 12.5M13 3.5 8.5 8l4.5 4.5"/></svg></button><button type="button" id="prev" title="이전 차이 (K), Shift+K는 이전 변경 슬라이드">이전</button><output id="pos" aria-live="polite">"#);
    let _ = write!(out, "{}", if total == 0 { "차이 없음".to_owned() } else { format!("- / {total}") });
    out.push_str(r#"</output><button type="button" id="next" title="다음 차이 (J), Shift+J는 다음 변경 슬라이드">다음</button><button type="button" id="nextslide" aria-label="다음 변경 슬라이드"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M8 3.5 12.5 8 8 12.5M3 3.5 7.5 8 3 12.5"/></svg></button></div>"#);
    out.push_str("</header>");
}

/// What the reader should know before the slides: what was not compared, or
/// not as closely as the rest.
fn notices(comparison: &Comparison, base: &Presentation, other: &Presentation) -> Vec<String> {
    let mut out = Vec::new();
    for (side, file, deck) in [("이전", &comparison.base.file, base), ("이후", &comparison.other.file, other)] {
        if !deck.unread.is_empty() {
            let parts = deck.unread.join(", ");
            out.push(format!("{side} 파일({file})에 읽지 못해 비교하지 못한 내용이 있습니다: {parts}"));
        }
    }
    if comparison.fell_back {
        out.push(
            "항목이 너무 많아 일부는 가까운 위치끼리 짝지어 비교했습니다. 더 알맞은 짝이 있을 수 있습니다.".to_owned(),
        );
    }
    if comparison.tables_by_text {
        out.push(
            "아주 큰 표는 셀 단위가 아니라 통째로 비교했습니다. 어느 셀이 달라졌는지는 나타내지 않습니다.".to_owned(),
        );
    }
    out
}

/// Which slides are drawn without PowerPoint's image, and why.
fn without_image(images: &Images, comparison: &Comparison) -> Option<(String, String)> {
    let missing = images.missing(comparison);
    let slides: Vec<String> = (["이전", "이후"].iter().zip(&missing))
        .filter(|(_, slides)| !slides.is_empty())
        .map(|(side, slides)| format!("{side} {}", numbers(slides)))
        .collect();
    if slides.is_empty() {
        return None;
    }
    let notice = if missing == Images::wanted(comparison) {
        "PowerPoint로 슬라이드 그림을 만들지 못해 도형과 글자만으로 나타냈습니다.".to_owned()
    } else {
        format!("PowerPoint로 그림을 만들지 못한 슬라이드는 도형과 글자만으로 나타냈습니다 ({}).", slides.join(", "))
    };
    let why = match &images.why {
        Some(NoImage::NotWindows) => "슬라이드 그림은 Windows에서 PowerPoint로만 만들 수 있습니다.".to_owned(),
        Some(NoImage::NoPowerPoint) => "이 컴퓨터에 PowerPoint가 설치되어 있지 않습니다.".to_owned(),
        Some(NoImage::TooLong(limit)) => format!(
            "PowerPoint가 {}초 안에 끝내지 못했습니다. PowerPoint에 대화 상자가 열려 있었을 수 있습니다.",
            limit.as_secs()
        ),
        Some(NoImage::Busy) => "PowerPoint가 다른 작업 중이거나 대화 상자가 열려 있어 응답하지 않았습니다. 대화 상자를 닫고 다시 실행해 주세요.".to_owned(),
        Some(NoImage::Refused(said)) => format!("PowerPoint가 그림을 만들지 못했습니다: {said}"),
        Some(NoImage::NoCopy(said)) => format!("PowerPoint로 열 사본을 만들지 못했습니다: {said}"),
        Some(NoImage::NoPowerShell(said)) => format!("PowerShell을 실행하지 못했습니다: {said}"),
        None => String::new(),
    };
    Some((notice, why))
}

/// What the report shows, over the slide list. It opens on the changed
/// slides alone, unless no slide changed: then the unchanged ones are all
/// there is to show.
fn toggles(out: &mut String, any_changed: bool) {
    out.push_str(r#"<div class="toggles" role="group" aria-label="보기">"#);
    let only = if any_changed { " checked" } else { "" };
    // Each toggle names its key, which report.js answers to.
    for (id, checked, label, title, key) in [
        ("only", only, "변경된 슬라이드만", "변경된 슬라이드만 보기 (O)", 'O'),
        ("expand", "", "같은 슬라이드 펼치기", "같은 슬라이드 펼치기 (E)", 'E'),
        ("drawn", " checked", "변경 표시", "변경 표시와 차이 이동 켜기 또는 끄기 (H)", 'H'),
        ("fmtck", "", "서식 변경 표시", "서식, 위치/크기 변경 표시 (F)", 'F'),
    ] {
        let _ = write!(
            out,
            r#"<label title="{title}"><input type="checkbox" role="switch" id="{id}"{checked} aria-keyshortcuts="{key}"> {label}<kbd aria-hidden="true">{key}</kbd></label>"#
        );
    }
    out.push_str("</div>");
}

/// What the slide list says of a pair: how many differences it has, after
/// the status word where the slide itself came, went, or moved. A lone
/// difference there is the one the word already names.
fn slide_count(pair: &SlidePair, n: usize) -> String {
    let (word, named) = match pair.status {
        Status::Same | Status::Changed => (String::new(), 0),
        s => (format!(r#"<span class="tone {}">{}</span>"#, status_class(s), status_label(s)), 1),
    };
    // report.js lowers the count while formatting is hidden.
    let count = if n > named { format!(r#"<span class="c">{n}</span>"#) } else { String::new() };
    if word.is_empty() && count.is_empty() { word } else { format!(r#"<span class="n">{word}{count}</span>"#) }
}

/// The slide list: a run of two or more unchanged slides shows as one line,
/// so the list leads with what changed. Only the toggles switch between that
/// line and the slides it stands for.
fn slide_list(out: &mut String, comparison: &Comparison, pairs: &[&SlidePair], all: &[Difference<'_>]) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for pair in all.iter().filter_map(|d| d.pair) {
        *counts.entry(pair.id.as_str()).or_default() += 1;
    }
    out.push_str(r#"<nav aria-label="슬라이드">"#);
    for run in pairs.chunk_by(|a, b| a.status == Status::Same && b.status == Status::Same) {
        let folded = run.len() > 1 && run[0].status == Status::Same;
        if folded {
            let _ = write!(
                out,
                r#"<div class="run"><div class="fold"><span class="no">{} ~ {}</span><span class="t">같은 슬라이드 {}장</span></div>"#,
                slide_label(run[0]),
                slide_label(run[run.len() - 1]),
                run.len()
            );
        }
        for pair in run {
            let _ = write!(
                out,
                r##"<a href="#{}" class="{}"><span class="no">{}</span><span class="t">{}</span>{}</a>"##,
                esc(&pair.id),
                status_class(pair.status),
                slide_label(pair),
                esc(&pair_title(pair)),
                slide_count(pair, counts.get(pair.id.as_str()).copied().unwrap_or(0))
            );
        }
        if folded {
            out.push_str("</div>");
        }
    }
    if !comparison.objects.is_empty() {
        let _ = write!(
            out,
            r##"<a href="#objects" class="changed"><span class="no">전체</span><span class="t">프레젠테이션</span><span class="n">{}</span></a>"##,
            comparison.objects.len()
        );
    }
    out.push_str("</nav>");
}

/// The keys `report.js` answers to, under the slide list. The toggles show
/// theirs beside them.
fn key_list(out: &mut String) {
    out.push_str(r#"<div class="keys" role="group" aria-label="단축키"><dl>"#);
    for (keys, action) in [
        (&["J"][..], "다음 차이"),
        (&["K"], "이전 차이"),
        (&["Shift", "J"], "다음 변경 슬라이드"),
        (&["Shift", "K"], "이전 변경 슬라이드"),
        (&["/"], "검색"),
        (&["Enter"], "다음 검색 결과"),
        (&["Alt", "C"], "변경 내역만 검색"),
        (&["C"], "차이 설명 복사"),
        (&["B"], "왼쪽 패널 숨기기"),
        (&["Esc"], "설명, 검색 닫기"),
    ] {
        // Keys pressed together join with +; separate keys stand apart.
        let joint = if matches!(keys.first(), Some(&("Shift" | "Alt"))) { " + " } else { " " };
        let caps = keys.iter().map(|key| format!("<kbd>{key}</kbd>")).collect::<Vec<_>>().join(joint);
        // The stepping keys, and the one that copies the card, rest while the
        // marks are off.
        let step = if matches!(keys, ["C"] | [.., "J" | "K"]) { r#" class="step""# } else { "" };
        let _ = write!(out, "<dt{step}>{caps}</dt><dd>{action}</dd>");
    }
    out.push_str("</dl></div>");
}

/// Standard base64, for embedding slide images as `data:` URIs.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }

    /// `overflow-x: hidden` (or `auto`/`scroll`) on `html` or `body` makes
    /// `body` a scroll container, so the sticky header and sidebar stick to
    /// a box that never scrolls and leave the screen. `clip` hides the
    /// overflow without creating a scroll container.
    #[test]
    fn page_overflow_keeps_header_and_nav_sticky() {
        let style: String = super::STYLE.split_whitespace().collect();
        let rule = style.split('}').find(|r| r.starts_with("html,body{")).expect("html,body rule");
        assert!(rule.contains("overflow-x:clip"), "{rule}");
        assert!(!["hidden", "auto", "scroll"].iter().any(|v| rule.contains(&format!("overflow-x:{v}"))), "{rule}");
        assert!(style.contains("header{position:sticky"));
        assert!(style.contains(".side{position:sticky"));
    }

    /// On a phone the card docks over the stepper instead of floating over the
    /// header; `report.js` learns of it only from the property `report.css` sets.
    #[test]
    fn the_card_docks_where_the_page_is_small() {
        let style: String = super::STYLE.split_whitespace().collect();
        assert!(style.contains(":root{--docked:1;--dock:52px;}"));
        assert!(style.contains("#tip{inset:auto0var(--dock);"));
        assert!(super::SCRIPT.contains("getPropertyValue('--docked')"));
    }

    /// Position and size changes, and formatting, are flagged for the page so
    /// it draws each in its own line apart from edits of content.
    #[test]
    fn difference_data_flags_geometry_and_format() {
        use crate::diff::{Change, Kind, Status};
        let flags = |kind| {
            let change = Change {
                id: "p1".into(),
                kind,
                status: Status::Changed,
                base: None,
                other: None,
                properties: Vec::new(),
                marks: None,
            };
            let data = super::difference_data(&super::Difference { source: super::Source::Slide(&change), pair: None });
            (data["geometry"].as_bool(), data["format"].as_bool())
        };
        assert_eq!(flags(Kind::Geometry), (Some(true), Some(false)));
        assert_eq!(flags(Kind::Format), (Some(false), Some(true)));
        assert_eq!(flags(Kind::Table), (Some(false), Some(false)));
        let style: String = super::STYLE.split_whitespace().collect();
        assert!(style.contains(".d.geo,.tone.geo{--c:var(--place);}"), "geometry line missing");
        assert!(style.contains(".d.fmt,.tone.fmt{--c:var(--format);}"), "formatting line missing");
    }

    /// A cell's formatting is drawn on its cell, so the formatting toggle
    /// hides it there, even though it also names its paragraph.
    #[test]
    fn cell_formatting_is_drawn_on_its_cell() {
        use crate::diff::{Change, Kind, ShapeRef, Side, Status};
        let shape = ShapeRef { id: Some(4), name: "Table 5".into(), placeholder: None, position: 2 };
        let side = Side {
            slide: 1,
            shape: Some(shape),
            paragraph: Some(1),
            row: Some(11),
            column: Some(3),
            text: Some("33".into()),
        };
        let change = Change {
            id: "p1".into(),
            kind: Kind::Format,
            status: Status::Changed,
            base: Some(side.clone()),
            other: Some(side.clone()),
            properties: Vec::new(),
            marks: None,
        };
        let mut on = super::OnSide::default();
        on.add(0, &change, &side, None);
        let drawn = &on.shapes[&super::Mark::Leaf(2)];
        assert_eq!(drawn.cells.get(&(11, 3)), Some(&vec![0]));
        assert!(drawn.paragraphs.is_empty());
    }

    #[test]
    fn a_changed_paragraph_reads_as_one_text() {
        use crate::diff::{Change, Kind, Side, Status};
        let side = |text: &str| Side {
            slide: 1,
            shape: None,
            paragraph: Some(1),
            row: None,
            column: None,
            text: Some(text.to_owned()),
        };
        // Characters outside the BMP take two units each.
        let (base, other) = ("😀 order the timber railings", "😀 order the steel 😀 railings");
        let change = Change {
            id: "p1".into(),
            kind: Kind::Text,
            status: Status::Changed,
            base: Some(side(base)),
            other: Some(side(other)),
            properties: Vec::new(),
            marks: dif_core::textdiff::Marker::default().marks(base, other),
        };
        let expected = [["same", "😀 order the "], ["old", "timber"], ["new", "steel 😀"], ["same", " railings"]];
        assert_eq!(super::merged(&change), serde_json::json!(expected));
    }

    #[test]
    fn only_long_unchanged_stretches_fold() {
        let short = "a ".repeat(20);
        assert_eq!(super::fold(&short), short);
        let long = format!("The first words stay here {} and so do the last ones.", "hidden ".repeat(20));
        assert_eq!(super::fold(&long), "The first words stay … and so do the last ones.");
        // Nothing to cut at: the ends are cut by length.
        assert_eq!(super::fold(&"가".repeat(100)), format!("{0} … {0}", "가".repeat(24)));
    }

    #[test]
    fn marks_wrap_utf16_ranges() {
        assert_eq!(super::marked("a 한글 b", &[(2, 4)]), "a <mark>한글</mark> b");
        assert_eq!(super::marked("<x>", &[]), "&lt;x&gt;");
    }

    #[test]
    fn inline_json_cannot_close_its_script() {
        let value = serde_json::json!(["</script><b>", "<!--<script>", "a & b"]);
        let text = super::inline_json(&value);
        assert!(!text.contains('<') && !text.contains('>'), "{text}");
        assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap(), value);
    }
}
