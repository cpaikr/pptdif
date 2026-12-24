//! `SmartArt` (`dgm:dataModel`): a tree of boxes with text.
//!
//! The part is a list of points and a list of connections between them. A
//! point is a box (`node`, or `asst` for an assistant), the whole (`doc`), a
//! connector (`parTrans` into a box, `sibTrans` on to the next), or a shape
//! that the layout draws for one of these (`pres`), which holds what somebody
//! did to that shape by hand. The text becomes the paragraphs of the frame,
//! in the order of the connections, a box's depth in the tree as their level.
//! What is said of a box is formatting of its text, by names that begin with
//! `box`, so that a change is shown with the words it is on.
//!
//! PowerPoint's own drawing of it isn't read, nor are the definitions of the
//! layout, the style, and the colours: the data names those three.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek};

use dif_core::align::fnv;
use dif_core::xml::Element;

use super::{FILLS, Reader, chart::painted, identity, line, shape_style};
use crate::Error;
use crate::inherit::inherit;
use crate::model::{Format, Levels, Line, Paragraph, Shape, ShapeKind};
use crate::node::{self, Node, Source, settled};

/// What a frame takes from the part it shows.
#[derive(Default)]
pub(super) struct Diagram {
    pub(super) text: Vec<Paragraph>,
    pub(super) about: Format,
    pub(super) look: Format,
    pub(super) fill: Option<String>,
    pub(super) line: Option<Line>,
}

#[derive(Default)]
struct Point {
    id: String,
    kind: String,
    text: Vec<Paragraph>,
    /// What is said of its shape.
    says: Format,
    /// For a shape of the layout: the point it is for, and what the layout
    /// calls it.
    of: String,
    called: String,
}

impl Point {
    fn is_blank(&self) -> bool {
        self.text.iter().all(is_blank)
    }

    fn is_connector(&self) -> bool {
        matches!(self.kind.as_str(), "parTrans" | "sibTrans")
    }

    fn is_box(&self) -> bool {
        !self.is_connector() && !matches!(self.kind.as_str(), "doc" | "pres")
    }
}

/// From a box to one below it, and the connectors that belong to that one.
struct Connection {
    from: String,
    to: String,
    order: u64,
    into: String,
    on: String,
}

/// A point whose turn it is.
struct Turn {
    point: usize,
    depth: usize,
    /// No connection leads here from the whole.
    unconnected: bool,
    /// The connectors into the box and on to the next, where they say nothing
    /// themselves, so that what is said of them is said with the box.
    connectors: [Option<usize>; 2],
}

/// What a connector is to the box it belongs to, as the names have it.
const CONNECTORS: [&str; 2] = ["fromParent", "toNext"];

/// The longest name of a layout's shape that is kept. The layout gives them,
/// and they are short; a hostile one would be repeated on every property.
const MAX_NAME: usize = 64;

fn is_blank(paragraph: &Paragraph) -> bool {
    paragraph.runs.iter().all(|run| run.text.trim().is_empty())
}

fn below(path: &str, format: Format) -> impl Iterator<Item = (crate::model::Key, String)> {
    format.into_iter().map(move |(name, value)| (format!("{path}.{name}").into(), value))
}

/// `process1` of `urn:microsoft.com/office/officeart/2005/8/layout/process1#1`:
/// the number is only for a file that holds one twice. A name that is not
/// PowerPoint's own stays whole.
fn plain_type(id: &str) -> String {
    let id = id.split('#').next().unwrap_or_default();
    match id.strip_prefix("urn:microsoft.com/office/officeart/").and_then(|own| own.rsplit('/').next()) {
        Some(name) => name.to_owned(),
        None => id.to_owned(),
    }
}

impl<R: Read + Seek> Reader<'_, R> {
    pub(super) fn diagram_part(&mut self, part: &str) -> Result<Diagram, Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["dataModel"])?;
        let mut left = self.start(&rels, root)?;
        let mut out = Diagram::default();
        let mut points = Vec::new();
        let mut connections = Vec::new();
        while let Some(e) = xml.child()? {
            match e.name.as_str() {
                "ptLst" | "cxnLst" => {
                    let mut list = self.start(&rels, e)?;
                    while let Some(e) = xml.child()? {
                        match e.name.as_str() {
                            "pt" => points.push(self.point(&mut xml, e)?),
                            "cxn" => connections.extend(self.connection(&mut xml, e, &mut out.look)?),
                            _ => list.children.push(self.node(&mut xml, e)?),
                        }
                    }
                    left.put(list);
                }
                // What is behind it all, and the line around it. Nothing gives
                // these effects, so none has to be turned off.
                "bg" | "whole" => {
                    let mut node = self.node(&mut xml, e)?;
                    if let Some(fill) = node.one_of(FILLS) {
                        out.fill = Some(settled(fill.describe()));
                    }
                    if let Some(ln) = node.child("ln") {
                        out.line = Some(line(&ln)).filter(|l| *l != Line::default());
                    }
                    node.children.retain(|c| c.name != "effectLst" || !c.is_bare());
                    node::rest(&mut out.look, if node.name == "bg" { "background" } else { "" }, node);
                }
                _ => left.children.push(self.node(&mut xml, e)?),
            }
        }
        node::rest(&mut out.look, "diagram", left);
        self.arrange(points, &connections, &mut out)?;
        self.other_parts(&rels, &mut out.about)?;
        Ok(out)
    }

    fn point(&mut self, xml: &mut Source<'_>, e: Element) -> Result<Point, Error> {
        self.budget.take()?;
        let mut left = self.start(xml.rels, e)?;
        let mut point = Point {
            id: left.attr("modelId").unwrap_or_default(),
            kind: left.attr("type").unwrap_or_else(|| "node".to_owned()),
            ..Point::default()
        };
        while let Some(e) = xml.child()? {
            if e.name == "t" {
                let mut body = self.text_body(xml, e)?;
                if let Some(levels) = &body.levels {
                    self.dress(&mut body.paragraphs, levels)?;
                }
                point.text.append(&mut body.paragraphs);
                // The one default that no style or layout can give.
                body.text_box.retain(|name, value| name.as_ref() != "upright" || value != "0");
                point.says.extend(below("textBox", body.text_box));
                left.put(body.left);
                continue;
            }
            let node = self.node(xml, e)?;
            match node.name.as_str() {
                "prSet" => settings(node, &mut point),
                "spPr" => painted(node, &mut left),
                // Alternative text, and a link (that one unverified; TODO.md).
                "cNvPr" => {
                    let mut shape = Shape::new(ShapeKind::Shape);
                    let node = Node { children: vec![node], ..Node::named("nvPr") };
                    identity(node, &mut shape, &mut point.says);
                    point.says.extend((!shape.name.is_empty()).then(|| ("name".into(), shape.name)));
                    point.says.extend(shape.hidden.then(|| ("hidden".into(), "1".to_owned())));
                }
                _ => left.children.push(node),
            }
        }
        node::rest(&mut point.says, "", left);
        // That a text has a size of its own is in its size, and WPS Office
        // writes a 0 where it has none.
        let sized = point.text.iter().flat_map(|p| &p.runs).any(|run| run.format.contains_key("size"));
        if sized || point.says.get("custT").is_some_and(|own| own == "0") {
            point.says.remove("custT");
        }
        // Text where there should be none: PowerPoint leaves it empty.
        if !point.is_box() && !point.is_connector() && !point.is_blank() {
            let words: Vec<String> = point.text.iter().map(Paragraph::text).collect();
            point.says.insert("text".into(), words.join("\n"));
        }
        self.budget.take_n(point.says.len())?;
        Ok(point)
    }

    /// Gives a text the formatting of its own list style.
    fn dress(&mut self, text: &mut [Paragraph], levels: &Levels) -> Result<(), Error> {
        for paragraph in text {
            let Some(style) = levels.get(usize::from(paragraph.level).min(8)) else { continue };
            let mut format = Format::clone(&paragraph.format);
            inherit(&mut format, &style.paragraph);
            paragraph.format = self.budget.share(format)?;
            for run in &mut paragraph.runs {
                let mut format = Format::clone(&run.format);
                inherit(&mut format, &style.run);
                run.format = self.budget.share(format)?;
            }
        }
        Ok(())
    }

    /// A connection of the tree. Those to the layout's shapes say again what
    /// the shapes say.
    fn connection(&mut self, xml: &mut Source<'_>, e: Element, look: &mut Format) -> Result<Option<Connection>, Error> {
        self.budget.take()?;
        let mut node = self.node(xml, e)?;
        let kind = node.attr("type");
        let mut end = |name| node.attr(name).unwrap_or_default();
        let (from, to, into, on) = (end("srcId"), end("destId"), end("parTransId"), end("sibTransId"));
        let order = end("srcOrd").parse().unwrap_or(u64::MAX);
        node::rest(look, "diagram.connection", node);
        let of_the_layout = kind.is_some_and(|kind| kind.starts_with("pres"));
        Ok((!of_the_layout).then_some(Connection { from, to, order, into, on }))
    }

    /// Puts the points in order, and what is said of each where it belongs.
    fn arrange(&mut self, mut points: Vec<Point>, connections: &[Connection], out: &mut Diagram) -> Result<(), Error> {
        said_by_layout(&mut points, out);
        for whole in points.iter_mut().filter(|p| p.kind == "doc") {
            let mut says = std::mem::take(&mut whole.says);
            out.about.extend(says.remove("loTypeId").map(|id| ("diagram.layout".into(), plain_type(&id))));
            out.look.extend(says.remove("qsTypeId").map(|id| ("diagram.style".into(), plain_type(&id))));
            out.look.extend(says.remove("csTypeId").map(|id| ("diagram.colors".into(), plain_type(&id))));
            for (name, value) in below("diagram", says) {
                node::file(&mut out.look, name.into(), value);
            }
        }
        let (turns, unused) = turns(&points, connections);
        if unused > 0 {
            out.about.insert("diagram.unusedConnections".into(), unused.to_string());
        }
        let (mut boxes, mut empty) = (0, BTreeMap::new());
        for turn in turns {
            let point = std::mem::take(&mut points[turn.point]);
            let is_box = point.is_box();
            let mut says = point.says;
            for (what, connector) in CONNECTORS.iter().zip(turn.connectors) {
                if let Some(connector) = connector {
                    says.extend(below(what, std::mem::take(&mut points[connector].says)));
                }
            }
            says.extend(match point.kind.as_str() {
                "asst" => Some(("assistant".into(), "1".to_owned())),
                "parTrans" => Some(("connector".into(), CONNECTORS[0].to_owned())),
                "sibTrans" => Some(("connector".into(), CONNECTORS[1].to_owned())),
                _ => None,
            });
            if turn.unconnected {
                says.insert("unconnected".into(), "1".to_owned());
            }
            boxes += usize::from(is_box);
            let mut text = point.text;
            let depth = u8::try_from(turn.depth).unwrap_or(u8::MAX);
            for paragraph in &mut text {
                paragraph.level = paragraph.level.saturating_add(depth);
            }
            if let Some(first) = text.iter_mut().find(|p| !is_blank(p)) {
                if !says.is_empty() {
                    let mut format = Format::clone(&first.format);
                    format.extend(below("box", says));
                    first.format = self.budget.share(format)?;
                }
            } else if is_box {
                // Nothing in it to show it with, so it goes by its number.
                *empty.entry(depth).or_insert(0) += 1;
                out.look.extend(below(&format!("box[{boxes}]"), says));
            } else {
                for (name, value) in below("diagram.connector", says) {
                    node::file(&mut out.look, name.into(), value);
                }
            }
            out.text.append(&mut text);
        }
        if !empty.is_empty() {
            let all: usize = empty.values().sum();
            let below = empty.iter().filter(|(depth, _)| **depth > 0);
            let below: Vec<String> = below.map(|(depth, n)| format!("{n} at level {depth}")).collect();
            let below = if below.is_empty() { String::new() } else { format!(" ({})", below.join(", ")) };
            out.about.insert("diagram.emptyBoxes".into(), format!("{all}{below}"));
        }
        Ok(())
    }
}

/// What a point has set for it and its shape (`dgm:prSet`).
fn settings(mut node: Node, point: &mut Point) {
    point.of = node.attr("presAssocID").unwrap_or_default();
    point.called = node.attr("presName").unwrap_or_default();
    if point.called.len() > MAX_NAME {
        point.called = format!("{:016x}", fnv(&[point.called.as_bytes()]));
    }
    // The layout sets these for itself, but for two that PowerPoint has
    // buttons for: right to left, and how boxes hang below another.
    if let Some(variables) = node.children.iter().find(|c| c.name == "presLayoutVars") {
        for (name, usual, default) in [("dir", "norm", "norm"), ("hierBranch", "init", "std")] {
            let Some(set) = variables.children.iter().find(|c| c.name == name) else { continue };
            let value = set.attrs.iter().find(|a| a.name == "val").map_or(default, |a| a.value.as_str());
            point.says.extend((value != usual).then(|| (name.into(), value.to_owned())));
        }
    }
    if let Some(mut style) = node.child("style") {
        let own = shape_style(&mut style);
        for (name, value) in
            [("lineStyle", own.line), ("fillStyle", own.fill), ("effectStyle", own.effect), ("fontStyle", own.font)]
        {
            point.says.extend(value.map(|value| (name.into(), value)));
        }
        node.put(style);
    }
    node::rest(&mut point.says, "", node);
}

/// Hands what is said of the layout's shapes to the points they are for.
fn said_by_layout(points: &mut [Point], out: &mut Diagram) {
    let index = by_id(points);
    let shapes: Vec<(Option<usize>, usize)> = (0..points.len())
        .filter(|&n| points[n].kind == "pres" && !points[n].says.is_empty())
        .map(|n| (index.get(points[n].of.as_str()).copied(), n))
        .collect();
    for (whose, n) in shapes {
        let (says, called) = (std::mem::take(&mut points[n].says), std::mem::take(&mut points[n].called));
        for (name, value) in says {
            // Which way it runs, and how what is below a box hangs there, is
            // said of the whole and of the box, whatever shape it is set on.
            let path = match called.as_str() {
                _ if matches!(name.as_ref(), "dir" | "hierBranch") => name.into(),
                "" => name.into(),
                called => format!("{called}.{name}"),
            };
            match whose {
                Some(n) if points[n].kind != "pres" => node::file(&mut points[n].says, path, value),
                _ => node::file(&mut out.look, format!("diagram.{path}"), value),
            }
        }
    }
}

fn by_id(points: &[Point]) -> HashMap<&str, usize> {
    let mut index = HashMap::with_capacity(points.len());
    for (n, point) in points.iter().enumerate() {
        index.entry(point.id.as_str()).or_insert(n);
    }
    index
}

/// The boxes, and the connectors that have a text, in the order one reads
/// them, and how many connections led to nothing new. Every box and every
/// text comes up exactly once, whatever the connections say.
fn turns(points: &[Point], connections: &[Connection]) -> (Vec<Turn>, usize) {
    enum Next {
        /// Through a connection to a box.
        Box(Option<usize>, usize, usize),
        /// The connector to the next box, once all below this one is told.
        Connector(usize, usize),
    }
    let index = by_id(points);
    let mut below: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    let mut led_to = vec![false; points.len()];
    for (c, connection) in connections.iter().enumerate() {
        let ends = (index.get(connection.from.as_str()), index.get(connection.to.as_str()));
        if let (Some(&from), Some(&to)) = ends
            && points[to].is_box()
        {
            below.entry(from).or_default().push((c, to));
            led_to[to] = true;
        }
    }
    for children in below.values_mut() {
        children.sort_by_key(|&(c, _)| connections[c].order);
    }
    // The whole, then what doesn't hang on it: first where nothing leads to,
    // then what goes around in circles.
    let starts = |wanted: &dyn Fn(usize) -> bool| (0..points.len()).filter(|&n| wanted(n)).collect::<Vec<_>>();
    let whole = starts(&|n| points[n].kind == "doc");
    let loose = starts(&|n| points[n].is_box() && !led_to[n]);
    let circles = starts(&|n| points[n].is_box() && led_to[n]);

    let mut told = vec![false; points.len()];
    let mut turns = Vec::new();
    let mut used = 0;
    let mut stack = Vec::new();
    let mut open = |stack: &mut Vec<Next>, n: usize, depth: usize| {
        for (c, to) in below.remove(&n).into_iter().flatten().rev() {
            stack.push(Next::Box(Some(c), to, depth));
        }
    };
    for (start, is_whole) in whole.iter().map(|&n| (n, true)).chain(loose.iter().chain(&circles).map(|&n| (n, false))) {
        if is_whole {
            open(&mut stack, start, 0);
        } else {
            stack.push(Next::Box(None, start, 0));
        }
        while let Some(next) = stack.pop() {
            let (through, n, depth) = match next {
                Next::Box(through, n, depth) => (through, n, depth),
                Next::Connector(point, depth) => {
                    turns.push(Turn { point, depth, unconnected: false, connectors: [None; 2] });
                    continue;
                }
            };
            if std::mem::replace(&mut told[n], true) {
                continue;
            }
            used += usize::from(through.is_some());
            let mut connectors = [None; 2];
            if let Some(connection) = through.map(|c| &connections[c]) {
                for (place, id) in connectors.iter_mut().zip([&connection.into, &connection.on]) {
                    let connector = index.get(id.as_str()).copied().filter(|&n| points[n].is_connector());
                    *place = connector.filter(|&n| !std::mem::replace(&mut told[n], true));
                }
            }
            let [into, on] = connectors.map(|c| c.filter(|&n| !points[n].is_blank()));
            if let Some(point) = into {
                turns.push(Turn { point, depth, unconnected: false, connectors: [None; 2] });
            }
            let connectors = connectors.map(|c| c.filter(|&n| points[n].is_blank()));
            turns.push(Turn { point: n, depth, unconnected: through.is_none(), connectors });
            stack.extend(on.map(|point| Next::Connector(point, depth)));
            open(&mut stack, n, depth + 1);
        }
    }
    for (point, p) in points.iter().enumerate() {
        if p.is_connector() && !told[point] && !(p.is_blank() && p.says.is_empty()) {
            turns.push(Turn { point, depth: 0, unconnected: true, connectors: [None; 2] });
        }
    }
    (turns, connections.len() - used)
}
