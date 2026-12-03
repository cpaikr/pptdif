//! The self-contained HTML report: each slide pair side by side, shapes
//! drawn where they sit and outlined by how they changed, with the changes
//! listed under each pair and the deck-level changes at the end.
//!
//! The report draws what the comparison paired (`Comparison::slides`); it
//! never pairs anything again, so it cannot disagree with the JSON. Slides
//! are schematic (shape outlines with their text) unless the caller hands
//! in slide images, which PowerPoint renders; outlines are then drawn over
//! them. Everything is inline: no external URL is fetched.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::diff::{Change, Comparison, ObjectChange, SlidePair, Status};
use crate::model::{Geometry, Presentation, Shape, ShapeKind, Size, Slide};
use crate::textdiff::Marks;

/// Slide images by 1-based slide position, as `data:` URIs.
#[derive(Debug, Default, Clone)]
pub struct Images {
    pub base: HashMap<usize, String>,
    pub other: HashMap<usize, String>,
}

/// What the report shows besides the comparison.
#[derive(Debug, Default, Clone)]
pub struct Report<'a> {
    /// Warnings to show under the header, as `(code, message)`.
    pub warnings: &'a [(String, String)],
    pub images: Option<&'a Images>,
}

/// Text longer than this is cut in the schematic (the details keep all).
const SHAPE_TEXT: usize = 160;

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

const fn status_word(status: Status) -> &'static str {
    match status {
        Status::Same => "same",
        Status::Changed => "changed",
        Status::OnlyBase => "removed",
        Status::OnlyOther => "added",
        Status::Moved => "moved",
    }
}

fn shape_text(shape: &Shape) -> String {
    let mut text: Vec<String> = shape.text.iter().flatten().map(crate::model::Paragraph::text).collect();
    if let Some(table) = &shape.table {
        for row in &table.rows {
            let cells: Vec<String> = row
                .iter()
                .map(|c| c.text.iter().map(crate::model::Paragraph::text).collect::<Vec<_>>().join(" "))
                .collect();
            text.push(cells.join(" | "));
        }
    }
    let text = text.join("\n");
    if text.chars().count() > SHAPE_TEXT {
        format!("{}…", text.chars().take(SHAPE_TEXT).collect::<String>())
    } else {
        text
    }
}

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

/// One side's slide: shapes placed by their effective geometry through
/// their groups, outlined by the status of the change on them.
fn slide_box(
    out: &mut String,
    slide: Option<(&Slide, usize)>,
    size: Option<Size>,
    marks: &ShapeMarks,
    image: Option<&String>,
) {
    let size = size.unwrap_or(Size { cx: 12_192_000, cy: 6_858_000 });
    let ratio = format!("{} / {}", size.cx.max(1), size.cy.max(1));
    let Some((slide, _)) = slide else {
        let _ = write!(out, r#"<div class="slide none" style="aspect-ratio:{ratio}"><span>no slide</span></div>"#);
        return;
    };
    let class = match (slide.hidden, image.is_some()) {
        (true, true) => "slide hidden imaged",
        (true, false) => "slide hidden",
        (false, true) => "slide imaged",
        (false, false) => "slide",
    };
    let background = image.map_or(String::new(), |uri| format!(";background-image:url('{uri}')"));
    let _ = write!(out, r#"<div class="{class}" style="aspect-ratio:{ratio}{background}">"#);
    let (w, h) = (size.cx.max(1) as f64, size.cy.max(1) as f64);
    // Shapes with no position written or inherited are listed under the
    // slide instead, so a change on them still shows.
    let mut unplaced = String::new();
    let mut leaf = 0usize;
    for (shape, at) in placed(slide) {
        let key = if shape.kind == ShapeKind::Group {
            Mark::Group(shape.id)
        } else {
            leaf += 1;
            Mark::Leaf(leaf)
        };
        let target = marks.get(&key).map_or(String::new(), |(_, ids)| {
            format!(
                r#" data-change="{}" data-changes="{}" tabindex="0" role="button""#,
                esc(&ids[0]),
                esc(&ids.join(" "))
            )
        });
        let status = marks.get(&key).map_or("", |(s, _)| status_word(*s));
        let Some(p) = at else {
            if shape.kind != ShapeKind::Group {
                let _ = write!(
                    unplaced,
                    r#"<span class="shape unplaced {status}" title="{}"{target}>{}</span>"#,
                    esc(&shape.name),
                    esc(&shape_text(shape))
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
        if p.degrees != 0.0 {
            let _ = write!(style, ";transform:rotate({:.2}deg)", p.degrees);
        }
        let group = shape.kind == ShapeKind::Group;
        let text = if image.is_some() || group { String::new() } else { esc(&shape_text(shape)) };
        let _ = write!(
            out,
            r#"<div class="shape {status} k-{:?}{}" style="{style}" title="{}"{target}>{text}</div>"#,
            shape.kind,
            if group { " group" } else { "" },
            esc(&shape.name)
        );
    }
    out.push_str("</div>");
    if !unplaced.is_empty() {
        let _ =
            write!(out, r#"<div class="unplaced-list" title="shapes with no position of their own">{unplaced}</div>"#);
    }
}

/// Which drawn shape a change sits on: a leaf by its position (1-based, as
/// the comparison numbers them), a group by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Mark {
    Leaf(usize),
    Group(Option<u32>),
}

/// Drawn shapes with the status of the first change on them and the ids of
/// every change on them, first first.
type ShapeMarks = HashMap<Mark, (Status, Vec<String>)>;

/// The shape positions each side's changes sit on, with the first change's
/// status and every change's id.
fn shape_marks(pair: &SlidePair) -> (ShapeMarks, ShapeMarks) {
    let (mut a, mut b) = (HashMap::new(), HashMap::new());
    for c in &pair.changes {
        for (side, map) in [(&c.base, &mut a), (&c.other, &mut b)] {
            // Group changes carry position 0 and the group's id.
            if let Some(shape) = side.as_ref().and_then(|s| s.shape.as_ref()) {
                let key = if shape.position == 0 { Mark::Group(shape.id) } else { Mark::Leaf(shape.position) };
                map.entry(key).or_insert_with(|| (c.status, Vec::new())).1.push(c.id.clone());
            }
        }
    }
    (a, b)
}

fn side_text(side: Option<&crate::diff::Side>, label: &str, marks: Option<&[(u32, u32)]>) -> String {
    let Some(side) = side else { return "<span class=\"absent\">—</span>".to_owned() };
    let mut out = String::new();
    let mut at = Vec::new();
    if let Some(shape) = &side.shape {
        at.push(esc(&shape.name));
    }
    if let Some(p) = side.paragraph {
        at.push(format!("paragraph {p}"));
    }
    match (side.row, side.column) {
        (Some(r), Some(c)) => at.push(format!("cell {r},{c}")),
        (Some(r), None) => at.push(format!("row {r}")),
        (None, Some(c)) => at.push(format!("column {c}")),
        (None, None) => {}
    }
    let _ = write!(
        out,
        r#"<div class="at"><b>{}</b> · slide {}{}</div>"#,
        esc(label),
        side.slide,
        at.iter().fold(String::new(), |mut s, a| {
            let _ = write!(s, " · {a}");
            s
        })
    );
    if let Some(text) = &side.text {
        let body = match marks {
            Some(m) if !m.is_empty() => marked(text, m),
            _ => esc(text),
        };
        let _ = write!(out, r#"<div class="text">{body}</div>"#);
    }
    out
}

fn properties(out: &mut String, props: &[crate::diff::Property], labels: &Labels) {
    if props.is_empty() {
        return;
    }
    let _ = write!(
        out,
        r#"<table class="props"><tr><th>property</th><th>{}</th><th>{}</th></tr>"#,
        esc(&labels.0),
        esc(&labels.1)
    );
    for p in props {
        let show = |v: &serde_json::Value| match v {
            serde_json::Value::Null => "—".to_owned(),
            serde_json::Value::String(s) => esc(s),
            v => esc(&v.to_string()),
        };
        let _ = write!(out, "<tr><td>{}</td><td>{}</td><td>{}</td></tr>", esc(p.name), show(&p.base), show(&p.other));
    }
    out.push_str("</table>");
}

fn change_row(out: &mut String, c: &Change, labels: &Labels) {
    let marks: Option<&Marks> = c.marks.as_ref();
    let _ = write!(
        out,
        r#"<div class="change {}" id="{}"><div class="head"><span class="kind">{}</span><span class="status">{}</span></div><div class="sides"><div>{}</div><div>{}</div></div>"#,
        status_word(c.status),
        esc(&c.id),
        c.kind.as_str(),
        status_word(c.status),
        side_text(c.base.as_ref(), &labels.0, marks.map(|m| m.base.as_slice())),
        side_text(c.other.as_ref(), &labels.1, marks.map(|m| m.other.as_slice())),
    );
    properties(out, &c.properties, labels);
    out.push_str("</div>");
}

/// A changed table cell with nothing to show but its text: on the same
/// table, such cells are listed together as rows of one grid.
fn cell_of(c: &Change) -> Option<(&crate::diff::Side, &crate::diff::Side)> {
    let (a, b) = (c.base.as_ref()?, c.other.as_ref()?);
    let cell = |s: &crate::diff::Side| s.row.is_some() && s.column.is_some() && s.paragraph.is_none();
    (c.kind == crate::diff::Kind::Table && c.status == Status::Changed && c.properties.is_empty() && cell(a) && cell(b))
        .then_some((a, b))
}

/// Changed cells of one table, one row each, so a table whose figures
/// were updated reads as a table rather than as dozens of cards.
fn cell_grid(out: &mut String, cells: &[&Change], labels: &Labels) {
    let (a, _) = cell_of(cells[0]).expect("only cells are grouped");
    let name = a.shape.as_ref().map_or(String::new(), |s| esc(&s.name));
    let _ = write!(
        out,
        r#"<div class="cells changed"><div class="head"><span class="kind">table</span><span class="status">{} cells changed</span> <span class="at">slide {} · {name}</span></div><table class="grid"><tr><th>cell</th><th>{}</th><th>{}</th></tr>"#,
        cells.len(),
        a.slide,
        esc(&labels.0),
        esc(&labels.1)
    );
    for c in cells {
        let (x, y) = cell_of(c).expect("only cells are grouped");
        let at = |s: &crate::diff::Side| format!("{},{}", s.row.unwrap_or(0), s.column.unwrap_or(0));
        let place = if at(x) == at(y) { at(x) } else { format!("{} → {}", at(x), at(y)) };
        let text = |s: &crate::diff::Side, m: Option<&Vec<(u32, u32)>>| {
            let t = s.text.as_deref().unwrap_or_default();
            m.filter(|m| !m.is_empty()).map_or_else(|| esc(t), |m| marked(t, m))
        };
        let _ = write!(
            out,
            r#"<tr class="change changed" id="{}"><td>{place}</td><td class="text">{}</td><td class="text">{}</td></tr>"#,
            esc(&c.id),
            text(x, c.marks.as_ref().map(|m| &m.base)),
            text(y, c.marks.as_ref().map(|m| &m.other)),
        );
    }
    out.push_str("</table></div>");
}

/// A pair's changes in order, with each run of changed cells of one table
/// drawn as one grid.
fn change_list(out: &mut String, changes: &[Change], labels: &Labels) {
    let table =
        |c: &Change| cell_of(c).and_then(|(a, b)| Some((a.shape.as_ref()?.position, b.shape.as_ref()?.position)));
    let mut i = 0;
    while i < changes.len() {
        let Some(t) = table(&changes[i]) else {
            change_row(out, &changes[i], labels);
            i += 1;
            continue;
        };
        let run: Vec<&Change> = changes[i..].iter().take_while(|c| table(c) == Some(t)).collect();
        if run.len() > 1 {
            cell_grid(out, &run, labels);
        } else {
            change_row(out, run[0], labels);
        }
        i += run.len();
    }
}

fn object_row(out: &mut String, o: &ObjectChange, labels: &Labels) {
    let name = |v: &Option<serde_json::Value>| {
        v.as_ref().map_or("—".to_owned(), |v| esc(v.as_str().unwrap_or(&v.to_string())))
    };
    let _ = write!(
        out,
        r#"<div class="change {}" id="{}"><div class="head"><span class="kind">{}</span><span class="status">{}</span></div><div class="sides"><div>{}</div><div>{}</div></div>"#,
        status_word(o.status),
        esc(&o.id),
        o.kind.as_str(),
        status_word(o.status),
        name(&o.base),
        name(&o.other),
    );
    properties(out, &o.properties, labels);
    out.push_str("</div>");
}

/// What the report calls the base and other deck.
type Labels = (String, String);

/// Short labels telling the two files apart: their names without the
/// prefix and suffix they share, cut at word boundaries, so
/// `deck_v5.2.pptx` and `deck_v5.3.pptx` become `v5.2` and `v5.3`. The
/// whole names when that leaves nothing to tell them apart, and `base` and
/// `other` when the names are the same.
fn labels(base: &str, other: &str) -> Labels {
    let name = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_owned();
    let (a, b) = (name(base), name(other));
    if a == b {
        return ("base".to_owned(), "other".to_owned());
    }
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut pre = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    while pre > 0 && !matches!(ac[pre - 1], '_' | ' ' | '-') {
        pre -= 1;
    }
    let room = ac.len().min(bc.len()) - pre;
    let mut suf = ac.iter().rev().zip(bc.iter().rev()).take(room).take_while(|(x, y)| x == y).count();
    while suf > 0 && !matches!(ac[ac.len() - suf], '_' | ' ' | '-' | '.') {
        suf -= 1;
    }
    let cut = |c: &[char]| c[pre..c.len() - suf].iter().collect::<String>().trim().to_owned();
    let (x, y) = (cut(&ac), cut(&bc));
    if x.is_empty() || y.is_empty() || x == y { (a, b) } else { (x, y) }
}

fn pair_title(pair: &SlidePair) -> String {
    let at = |r: &Option<crate::diff::SlideRef>| r.as_ref().map_or("–".to_owned(), |r| r.index.to_string());
    let title = pair.other.as_ref().or(pair.base.as_ref()).and_then(|r| r.title.clone()).unwrap_or_default();
    format!("{} → {} {}", at(&pair.base), at(&pair.other), title)
}

const STYLE: &str = r"
:root{--bg:#fff;--fg:#1d2330;--muted:#5d6676;--line:#d7dce4;--panel:#f5f7fa;--changed:#c77700;--added:#1d7f3a;--removed:#c0262d;--moved:#5b4ccf;--mark:#ffe08a;--del:#ffc8c8;--ins:#bfeccb}
@media (prefers-color-scheme:dark){:root{--bg:#14171c;--fg:#e3e7ee;--muted:#98a2b3;--line:#323a46;--panel:#1c2027;--mark:#7a5d00;--del:#74262b;--ins:#1f5f36}}
/* clip, not hidden: hidden makes body a scroll container that never
   scrolls, and the sticky header and slide list would scroll away. */
*{box-sizing:border-box}html,body{overflow-x:clip}body{margin:0;font:14px/1.45 system-ui,sans-serif;background:var(--bg);color:var(--fg)}
header{position:sticky;top:0;z-index:5;background:var(--bg);border-bottom:1px solid var(--line);padding:10px 16px}
h1{font-size:16px;margin:0 0 6px}.chips span{display:inline-block;margin:0 6px 4px 0;padding:1px 8px;border:1px solid var(--line);border-radius:10px;color:var(--muted)}
.warn{color:var(--changed);font-size:13px;margin:4px 0 0}.tools{margin-top:6px;display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px}.tools button,.tools label{font:inherit}#pos{color:var(--muted);font-variant-numeric:tabular-nums;min-width:6em;text-align:center}
main{display:flex}nav{width:240px;flex:none;border-right:1px solid var(--line);padding:8px;position:sticky;top:var(--head,96px);align-self:flex-start;max-height:calc(100vh - var(--head,96px));overflow:auto}
nav a{display:block;padding:2px 6px;color:var(--fg);text-decoration:none;border-left:3px solid transparent;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
nav a.changed{border-color:var(--changed)}nav a.added{border-color:var(--added)}nav a.removed{border-color:var(--removed)}nav a.moved{border-color:var(--moved)}nav a .n{color:var(--muted)}nav a.active{background:var(--panel);font-weight:600}
#pairs{flex:1;min-width:0;padding:12px 16px}section.pair{margin-bottom:28px}section.pair h2{font-size:14px;margin:0 0 6px}
.panes{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:12px}.panes>div{min-width:0}.pane-label{color:var(--muted);font-size:12px;margin-bottom:2px}
.slide{position:relative;border:1px solid var(--line);background:#fff no-repeat center/100% 100%;overflow:hidden;width:100%}
.slide.hidden{opacity:.55}.slide.none{display:flex;align-items:center;justify-content:center;background:repeating-linear-gradient(45deg,var(--panel),var(--panel) 8px,var(--bg) 8px,var(--bg) 16px)}
.slide.none span{color:var(--muted)}
.shape{position:absolute;border:1px dashed #b8c0cc;color:#333;font-size:clamp(6px,1.1vw,12px);line-height:1.2;overflow:hidden;padding:2px;white-space:pre-wrap;cursor:default}
.imaged .shape:not(.changed):not(.added):not(.removed):not(.moved){border-color:transparent}
.shape.changed{border:2px solid var(--changed);background:rgba(199,119,0,.08);cursor:pointer}.shape.added{border:2px solid var(--added);background:rgba(29,127,58,.08);cursor:pointer}
.shape.removed{border:2px solid var(--removed);background:rgba(192,38,45,.08);cursor:pointer}.shape.moved{border:2px solid var(--moved);cursor:pointer}
.unplaced-list{display:flex;flex-wrap:wrap;gap:4px;margin-top:4px}.shape.unplaced{position:static;display:inline-block;max-width:100%;font-size:12px;color:var(--fg);border-color:var(--line)}
.shape.group{border:1px dotted transparent;background:none;pointer-events:none}.shape.group.changed,.shape.group.moved{pointer-events:auto}
section.pair,.change{scroll-margin-top:var(--head,140px)}body.only-changes nav a.same{display:none}
.changes{margin-top:8px}div.change,.cells{border:1px solid var(--line);border-left:4px solid var(--line);padding:6px 8px;margin:6px 0;background:var(--panel)}
div.change.changed,.cells{border-left-color:var(--changed)}div.change.added{border-left-color:var(--added)}div.change.removed{border-left-color:var(--removed)}div.change.moved{border-left-color:var(--moved)}
table.grid{border-collapse:collapse;margin-top:4px;width:100%;table-layout:fixed}table.grid th:first-child{width:6.5em}
table.grid td,table.grid th{border:1px solid var(--line);padding:2px 6px;text-align:left;vertical-align:top}table.grid td:first-child{color:var(--muted);white-space:nowrap;font-variant-numeric:tabular-nums}
table.grid td:nth-child(2) mark{background:var(--del)}table.grid td:nth-child(3) mark{background:var(--ins)}tr.change.current{outline:2px solid var(--fg);outline-offset:-2px}
.change{cursor:pointer}.change.current{outline:2px solid var(--fg)}.shape.current{outline:3px solid var(--fg);outline-offset:-1px;z-index:2}.head .kind{font-weight:600;margin-right:8px}.head .status{color:var(--muted)}
.sides{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:12px}.at{color:var(--muted);font-size:12px}.text{white-space:pre-wrap;overflow-wrap:anywhere}
mark{background:var(--mark);color:inherit;border-radius:2px}.sides>div:first-child mark{background:var(--del)}.sides>div:last-child mark{background:var(--ins)}.pane-label b,.at b{color:var(--fg)}.absent{color:var(--muted)}table.props{border-collapse:collapse;margin-top:4px;font-size:12px;width:100%}
table.props td,table.props th{border:1px solid var(--line);padding:2px 6px;text-align:left;vertical-align:top;overflow-wrap:anywhere}
body.only-changes section.pair.same{display:none}body.stack .panes{grid-template-columns:minmax(0,1fr)}
nav details.run>summary{padding:2px 6px;color:var(--muted);cursor:pointer;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}nav details.run a{padding-left:18px}body.only-changes nav details.run{display:none}
section.pair.same{margin-bottom:6px}section.pair.same>details>summary{cursor:pointer;color:var(--muted)}section.pair.same>details>summary h2{display:inline;font-weight:normal}section.pair.same>details[open]{margin-bottom:22px}
@media (max-width:760px){main{display:block}nav{position:static;width:auto;max-height:none;border-right:0;border-bottom:1px solid var(--line)}.panes,.sides{grid-template-columns:minmax(0,1fr)}#pairs{padding:12px}header{padding:10px 12px}}
";

const SCRIPT: &str = r"
(function(){
var changes=[].slice.call(document.querySelectorAll('.change')),at=-1,header=document.querySelector('header'),
nav=document.querySelector('nav'),pos=document.getElementById('pos'),
shapes=[].slice.call(document.querySelectorAll('.shape[data-changes]'));
function head(){document.documentElement.style.setProperty('--head',header.offsetHeight+'px');}
head();window.addEventListener('resize',head);
function shown(){return changes.filter(function(c){return c.offsetParent!==null});}
function count(){var s=shown(),i=s.indexOf(changes[at]);pos.textContent=i<0?s.length+(s.length===1?' change':' changes'):(i+1)+' / '+s.length;}
// Bring a change into view with its slides when both fit on screen.
function show(c){var sec=c.closest('section'),room=window.innerHeight-header.offsetHeight,
top=sec.getBoundingClientRect().top,bottom=c.getBoundingClientRect().bottom;
if(bottom-top<=room-16)window.scrollTo({top:window.scrollY+top-header.offsetHeight-8});else c.scrollIntoView({block:'center'});}
function select(c,scroll){changes.forEach(function(x){x.classList.remove('current')});c.classList.add('current');at=changes.indexOf(c);
shapes.forEach(function(s){s.classList.toggle('current',s.getAttribute('data-changes').split(' ').indexOf(c.id)>=0)});
count();if(scroll)show(c);}
function go(d){var s=shown();if(!s.length)return;var cur=s.indexOf(changes[at]);
select(s[cur<0?(d>0?0:s.length-1):(cur+d+s.length)%s.length],true);}
document.getElementById('next').onclick=function(){go(1)};document.getElementById('prev').onclick=function(){go(-1)};
document.getElementById('only').onchange=function(e){document.body.classList.toggle('only-changes',e.target.checked);count();spy();};
document.getElementById('stack').onchange=function(e){document.body.classList.toggle('stack',e.target.checked);spy();};
var folds=[].slice.call(document.querySelectorAll('section.pair.same>details,nav details.run'));
function reveal(id){var s=document.getElementById(id),d=s&&s.querySelector(':scope>details');if(d)d.open=true;
[].forEach.call(document.querySelectorAll('nav details.run a'),function(a){if(a.getAttribute('href')==='#'+id)a.parentNode.open=true;});}
function fromHash(){if(location.hash)reveal(decodeURIComponent(location.hash.slice(1)));}
fromHash();window.addEventListener('hashchange',fromHash);
document.querySelectorAll('nav a').forEach(function(a){a.addEventListener('click',function(){reveal(a.getAttribute('href').slice(1))})});
document.getElementById('expand').onchange=function(e){folds.forEach(function(d){d.open=e.target.checked});spy();};
document.addEventListener('keydown',function(e){if(e.target.tagName==='INPUT'||e.ctrlKey||e.metaKey||e.altKey)return;
if(e.key==='n'||e.key==='j')go(1);if(e.key==='p'||e.key==='k')go(-1);});
changes.forEach(function(c){c.addEventListener('click',function(){if(!String(window.getSelection()))select(c,false);})});
shapes.forEach(function(s){
s.onkeydown=function(e){if(e.key==='Enter'||e.key===' '){e.preventDefault();s.onclick();}};
s.onclick=function(){var c=document.getElementById(s.getAttribute('data-change'));if(c)select(c,true);}});
// The slide list follows the page: the pair at the top of the screen is
// marked and kept in view in the list.
var links={},sections=[].slice.call(document.querySelectorAll('#pairs>section')),active=null,ticking=false;
[].forEach.call(nav.querySelectorAll('a'),function(a){links[a.getAttribute('href').slice(1)]=a;});
function spy(){ticking=false;var line=header.offsetHeight+24,cur=null;
for(var i=0;i<sections.length;i++){var s=sections[i];if(s.offsetParent===null)continue;if(!cur||s.getBoundingClientRect().top<=line)cur=s;else break;}
var a=cur&&links[cur.id];if(a===active)return;if(active)active.classList.remove('active');active=a;if(!a)return;a.classList.add('active');
if(a.offsetParent!==null){var r=a.getBoundingClientRect(),n=nav.getBoundingClientRect();
if(r.top<n.top||r.bottom>n.bottom)nav.scrollTop+=r.top-n.top-n.height/2;}}
function later(){if(!ticking){ticking=true;requestAnimationFrame(spy);}}
window.addEventListener('scroll',later);window.addEventListener('resize',later);document.addEventListener('toggle',later,true);
count();spy();
})();
";

/// The report as one HTML document.
pub fn render(comparison: &Comparison, base: &Presentation, other: &Presentation, report: &Report<'_>) -> String {
    let mut out = String::new();
    let title = format!("{} → {}", comparison.base.file, comparison.other.file);
    let _ = write!(
        out,
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title><style>{STYLE}</style></head><body>"#,
        esc(&title)
    );
    let summary = crate::diff::summarize(comparison);
    let labels = labels(&comparison.base.file, &comparison.other.file);
    let _ = write!(
        out,
        r#"<header><h1 title="{}">{} → {}</h1><div class="chips">"#,
        esc(&title),
        esc(&labels.0),
        esc(&labels.1)
    );
    for (n, what) in [
        (summary.slides_changed, "slides changed"),
        (summary.slides_only_other, "added"),
        (summary.slides_only_base, "removed"),
        (summary.slides_moved, "moved"),
    ] {
        let _ = write!(out, "<span>{n} {what}</span>");
    }
    for (kind, n) in summary.changes.iter().filter(|(_, n)| **n > 0) {
        let _ = write!(out, "<span>{kind} {n}</span>");
    }
    out.push_str("</div>");
    for (code, message) in report.warnings {
        let _ = write!(out, r#"<div class="warn">{}: {}</div>"#, esc(code), esc(message));
    }
    out.push_str(r#"<div class="tools"><button id="prev">◀ previous (P)</button><span id="pos"></span><button id="next">next (N) ▶</button><label><input type="checkbox" id="only"> changes only</label><label><input type="checkbox" id="expand"> expand unchanged</label><label><input type="checkbox" id="stack"> stack slides</label></div></header><main><nav>"#);
    // A run of two or more unchanged slides folds into one entry, as the
    // slides themselves do, so the list leads with what changed.
    for run in comparison.slides.chunk_by(|a, b| a.status == Status::Same && b.status == Status::Same) {
        let folded = run.len() > 1 && run[0].status == Status::Same;
        if folded {
            let at = |p: &SlidePair| pair_title(p).split(' ').take(3).collect::<Vec<_>>().join(" ");
            let _ = write!(
                out,
                r#"<details class="run"><summary>{} unchanged <span class="n">{} … {}</span></summary>"#,
                run.len(),
                esc(&at(&run[0])),
                esc(&at(&run[run.len() - 1]))
            );
        }
        for pair in run {
            let _ = write!(
                out,
                r##"<a href="#{}" class="{}">{} <span class="n">{}</span></a>"##,
                esc(&pair.id),
                status_word(pair.status),
                esc(&pair_title(pair)),
                if pair.changes.is_empty() { String::new() } else { format!("({})", pair.changes.len()) }
            );
        }
        if folded {
            out.push_str("</details>");
        }
    }
    if !comparison.objects.is_empty() {
        let _ = write!(
            out,
            r##"<a href="#objects" class="changed">deck <span class="n">({})</span></a>"##,
            comparison.objects.len()
        );
    }
    out.push_str(r#"</nav><div id="pairs">"#);
    for pair in &comparison.slides {
        let (ma, mb) = shape_marks(pair);
        // An unchanged slide starts collapsed to its heading, so the changed
        // slides are not lost among full-size copies of identical ones.
        let collapsed = pair.status == Status::Same;
        let _ = write!(
            out,
            r#"<section class="pair {}" id="{}">{}<h2>{} · {}</h2>{}<div class="panes">"#,
            status_word(pair.status),
            esc(&pair.id),
            if collapsed { "<details><summary>" } else { "" },
            esc(&pair_title(pair)),
            status_word(pair.status),
            if collapsed { "</summary>" } else { "" }
        );
        for (file, label, deck, r, marks, images) in [
            (&comparison.base.file, &labels.0, base, &pair.base, &ma, report.images.map(|i| &i.base)),
            (&comparison.other.file, &labels.1, other, &pair.other, &mb, report.images.map(|i| &i.other)),
        ] {
            let slide = r.as_ref().and_then(|r| deck.slides.get(r.index.wrapping_sub(1)).map(|s| (s, r.index)));
            let image = slide.and_then(|(_, n)| images.and_then(|m| m.get(&n)));
            let _ = write!(
                out,
                r#"<div><div class="pane-label" title="{}"><b>{}</b>{}</div>"#,
                esc(file),
                esc(label),
                slide.map_or(String::new(), |(_, n)| format!(" · slide {n}"))
            );
            slide_box(&mut out, slide, deck.slide_size, marks, image);
            out.push_str("</div>");
        }
        out.push_str("</div><div class=\"changes\">");
        change_list(&mut out, &pair.changes, &labels);
        out.push_str(if collapsed { "</div></details></section>" } else { "</div></section>" });
    }
    if !comparison.objects.is_empty() {
        out.push_str(r#"<section class="pair changed" id="objects"><h2>Deck · sections, layouts, masters, themes</h2><div class="changes">"#);
        for o in &comparison.objects {
            object_row(&mut out, o, &labels);
        }
        out.push_str("</div></section>");
    }
    let _ = writeln!(out, "</div></main><script>{SCRIPT}</script></body></html>");
    out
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

    #[test]
    fn labels_keep_what_tells_the_files_apart() {
        let l = super::labels;
        assert_eq!(l("Deck_2026_v5.2.pptx", "Deck_2026_v5.3.pptx"), ("v5.2".into(), "v5.3".into()));
        assert_eq!(l("dir/Plan v4.2 - review.pptx", "Plan v4.12 - review.pptx"), ("v4.2".into(), "v4.12".into()));
        assert_eq!(l("a/deck.pptx", "b/deck.pptx"), ("base".into(), "other".into()));
        assert_eq!(l("old.pptx", "new.pptx"), ("old".into(), "new".into()));
        // Nothing left once cut at word boundaries: the whole names.
        assert_eq!(l("plan_.pptx", "plan_b.pptx"), ("plan_.pptx".into(), "plan_b.pptx".into()));
    }

    #[test]
    fn marks_wrap_utf16_ranges() {
        assert_eq!(super::marked("a 한글 b", &[(2, 4)]), "a <mark>한글</mark> b");
        assert_eq!(super::marked("<x>", &[]), "&lt;x&gt;");
    }
}
