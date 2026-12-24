//! Charts, the older kinds (`c:chartSpace`) and the newer ones
//! (`cx:chartSpace`): what PowerPoint last drew, and everything else the part
//! says by its path. A workbook behind a chart compares as a file; xldif
//! compares what is in it.
//!
//! Of the newer kinds, a funnel and a waterfall that PowerPoint saved were
//! seen. The others (treemap, sunburst, histogram, Pareto, box and whisker,
//! map) follow the schema and are unverified; TODO.md.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Read, Seek};
use std::sync::Arc;

use dif_core::package::Relationship;
use dif_core::xml::{Element, Event};

use super::{
    FILLS, Reader, adjustments, collect_text, line, link, paragraph_format, run_format, text_box, theme_overrides,
};
use crate::inherit::inherit;
use crate::model::{Chart, Format, Line, Plot, Series};
use crate::node::{self, Node, Reference, Source, Target, settled};
use crate::{Error, ErrorCode};

/// Records an empty point costs: about what `text` needs to write it as a
/// JSON object, against a record read from the file.
const PADDING_COST: usize = 16;

/// How much text that the file holds once and the model again costs a record.
const TEXT_COST: usize = 16;

/// A chart while it is read.
#[derive(Default)]
struct Draft {
    kinds: Vec<String>,
    /// What each plot says, by path, looks and all.
    plots: Vec<Format>,
    title: Option<String>,
    series: Vec<Drawn>,
    /// What the chart says besides.
    said: Format,
    /// Its dates count from 1904.
    from_1904: bool,
    /// The figures of the newer charts, by the number a series names.
    data: BTreeMap<String, Data>,
}

/// A series while it is read.
struct Drawn {
    series: Series,
    said: Format,
    /// `c:order`, which only ranks the series: hiding one leaves a gap.
    order: Option<usize>,
    /// Its plot, from 0.
    plot: usize,
}

/// A `cx:data`: its dimensions by type (`cat`, `val`, `size`).
#[derive(Default)]
struct Data {
    dimensions: Vec<(String, Cache)>,
    used: bool,
    /// Those of another `cx:data` with its number, which no series can name.
    more: Vec<(String, Cache)>,
}

struct Axis {
    id: String,
    /// `category`, `date`, `value`, or `series`.
    kind: &'static str,
    node: Node,
}

/// What a cache element holds.
#[derive(Default)]
struct Cache {
    /// The texts by point index.
    points: Vec<(usize, String)>,
    /// The point count it declares, which counts trailing empty points too.
    declared: usize,
    numbers: bool,
    /// The number format of every point without its own.
    format_code: Option<String>,
    point_formats: BTreeMap<usize, String>,
    /// What else is in it.
    left: Vec<Node>,
}

impl<R: Read + Seek> Reader<'_, R> {
    /// The chart in the part that `rel` leads to.
    pub(super) fn chart_part(&mut self, rel: &Relationship) -> Result<Chart, Error> {
        let part = rel.target.as_str();
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["chartSpace"])?;
        let mut draft = Draft::default();
        let mut left = self.start(&rels, root)?;
        let mut area = Node::named("chartArea");
        while let Some(e) = xml.child()? {
            if e.name == "chart" {
                self.chart_body(&mut xml, e, &mut draft)?;
                continue;
            }
            if e.name == "chartData" {
                self.chart_data(&mut xml, e, &mut draft, &mut left)?;
                continue;
            }
            let mut node = self.node(&mut xml, e)?;
            match node.name.as_str() {
                "date1904" => {
                    // Without it dates count from 1900.
                    draft.from_1904 = is_on(&node);
                    if draft.from_1904 {
                        left.children.push(node);
                    }
                }
                // PowerPoint writes 102 for itself and, for older versions, 2,
                // which is the same style.
                "style" => {
                    let number = node.number::<u32>("val").map(|n| if n > 100 { n - 100 } else { n });
                    if let Some(number) = number {
                        node.says(&number.to_string());
                    }
                    left.children.push(node);
                }
                "spPr" | "txPr" => area.children.push(node),
                "externalData" => left.children.push(workbook(node)),
                "userShapes" => match node.target("id") {
                    Some((_, Some(Target::Part(part)))) => self.chart_drawing(&part, &mut draft.said)?,
                    _ => left.children.push(node),
                },
                _ => left.children.push(node),
            }
        }
        left.put(area);
        node::rest(&mut draft.said, "", worded(left));
        for (id, data) in std::mem::take(&mut draft.data) {
            // Figures that no series draws.
            for (kind, cache) in data.dimensions.into_iter().filter(|_| !data.used).chain(data.more) {
                cache.file(&mut draft.said, &format!("data[{id}].{kind}"));
            }
        }
        for part in theme_overrides(&rels) {
            // A chart pasted with its colours has a theme of its own, which
            // nothing in it names.
            self.theme_override(part, &mut draft.said)?;
        }
        self.other_parts(&rels, &mut draft.said)?;
        self.finish_chart(draft)
    }

    fn finish_chart(&mut self, draft: Draft) -> Result<Chart, Error> {
        let Draft { kinds, plots: said_of_plots, title, series: mut drawn, said, .. } = draft;
        drawn.sort_by_key(|d| d.order.unwrap_or(usize::MAX));
        let mut series = Vec::with_capacity(drawn.len());
        for Drawn { series: mut one, said, .. } in drawn {
            (one.about, one.look) = self.by_kind(said)?;
            series.push(one);
        }
        let mut plots = Vec::with_capacity(said_of_plots.len());
        for said in said_of_plots {
            let (about, look) = self.by_kind(said)?;
            plots.push(Plot { about, look });
        }
        let (about, look) = self.by_kind(said)?;
        Ok(Chart { kinds, plots, title, series, about, look })
    }

    /// What says something and what is only looks, apart.
    fn by_kind(&mut self, said: Format) -> Result<(Arc<Format>, Arc<Format>), Error> {
        let (look, about) = said.into_iter().partition(|(path, _)| is_look(path));
        Ok((self.budget.share(about)?, self.budget.share(look)?))
    }

    /// `c:chart`: the title, the legend, and the plot area.
    fn chart_body(&mut self, xml: &mut Source<'_>, e: Element, draft: &mut Draft) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        let mut titles = Vec::new();
        while let Some(e) = xml.child()? {
            if e.name == "plotArea" {
                self.plot_area(xml, e, draft)?;
                continue;
            }
            let node = self.node(xml, e)?;
            if node.name == "title" {
                let mut title = worded(node);
                let words = title.attr("val");
                // Without words of its own it says the name of a lone series
                // or a stand-in.
                if words.is_none() && !title.children.iter().any(|c| c.name == "blank") {
                    title.children.push(Node::said("automatic", "1"));
                }
                // Words alone are no more than what is taken out here.
                if words.is_none() || !title.is_bare() {
                    titles.push(title);
                }
                draft.title = draft.title.take().or(words);
            } else {
                left.children.push(node);
            }
        }
        let mut left = worded(left);
        left.children.append(&mut titles);
        node::rest(&mut draft.said, "", left);
        Ok(())
    }

    fn plot_area(&mut self, xml: &mut Source<'_>, e: Element, draft: &mut Draft) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        let (mut whole, mut axes, mut plots) = (Node::default(), Vec::new(), Vec::new());
        // The axes that series of the newer charts name.
        let mut named = Vec::new();
        while let Some(e) = xml.child()? {
            if e.name.ends_with("Chart") {
                plots.push(self.plot(xml, e, draft)?);
                continue;
            }
            if e.name == "plotAreaRegion" {
                self.region(xml, e, draft, &mut left, &mut named)?;
                continue;
            }
            let node = self.node(xml, e)?;
            match node.name.as_str() {
                "catAx" | "dateAx" | "valAx" | "serAx" | "axis" => axes.push(axis(node)),
                "dTable" => whole.children.push(node),
                _ => left.children.push(node),
            }
        }
        // The newer charts have one plot, which has all the axes.
        let newer = plots.is_empty();
        if newer {
            plots.push(axes.iter().map(|a| a.id.clone()).collect());
        }
        let (names, secondary) = axis_names(&axes, &plots);
        for (n, drawn) in draft.series.iter_mut().enumerate() {
            drawn.series.secondary = if newer {
                let own = |id: &String| names.get(id).is_some_and(|name| name.starts_with("secondary"));
                named.get(n).is_some_and(|ids: &Vec<String>| ids.iter().any(own))
            } else {
                secondary.get(drawn.plot) == Some(&true)
            };
        }
        for Axis { id, kind, mut node } in axes {
            let name: &str = names.get(&id).unwrap_or(&"unusedAxis");
            name.clone_into(&mut node.name);
            if node.name.to_lowercase().ends_with("categoryaxis") {
                node.children.push(Node::said("type", kind));
            }
            whole.children.push(node);
        }
        whole.children.push(left);
        node::rest(&mut draft.said, "", worded(whole));
        Ok(())
    }

    /// One plot (`c:barChart`), through its end tag: its series, and the ids
    /// of its axes.
    fn plot(&mut self, xml: &mut Source<'_>, e: Element, draft: &mut Draft) -> Result<Vec<String>, Error> {
        let kind = e.name.clone();
        let first = draft.series.len();
        let mut left = self.start(xml.rels, e)?;
        let mut ids = Vec::new();
        while let Some(e) = xml.child()? {
            if e.name == "ser" {
                self.series(xml, e, draft, &kind, false)?;
                continue;
            }
            // Series that PowerPoint filters out, each in an extension.
            if e.name.starts_with("filtered") && e.name.ends_with("Series") {
                while let Some(e) = xml.child()? {
                    if e.name == "ser" {
                        self.series(xml, e, draft, &kind, true)?;
                    } else {
                        let node = self.node(xml, e)?;
                        left.children.push(node);
                    }
                }
                continue;
            }
            let mut node = self.node(xml, e)?;
            if node.name == "axId" {
                ids.extend(node.attr("val"));
            } else {
                left.children.push(node);
            }
        }
        draft.kinds.push(kind);
        let mut said = Format::new();
        node::rest(&mut said, "", worded(left));
        // PowerPoint writes in every plot that it has no labels. A series
        // that says the same says something only where the others have some.
        if !shows_labels(&said) {
            without_labels(&mut said);
            for drawn in &mut draft.series[first..] {
                if !shows_labels(&drawn.said) {
                    without_labels(&mut drawn.said);
                }
            }
        }
        draft.plots.push(said);
        Ok(ids)
    }

    /// One series (`c:ser`), through its end tag.
    fn series(
        &mut self,
        xml: &mut Source<'_>,
        e: Element,
        draft: &mut Draft,
        kind: &str,
        hidden: bool,
    ) -> Result<(), Error> {
        self.budget.take()?;
        let mut left = self.start(xml.rels, e)?;
        let mut series = Series { kind: kind.to_owned(), hidden, ..Series::default() };
        let (mut order, mut values, mut sizes) = (None, Cache::default(), Cache::default());
        while let Some(e) = xml.child()? {
            match e.name.as_str() {
                "tx" => {
                    let mut name = self.cache(xml, &e.name)?;
                    // A name may be in more than one cell.
                    let words: Vec<String> = name.points.into_iter().map(|(_, text)| text).collect();
                    series.name = (!words.is_empty()).then(|| words.join(" "));
                    left.children.append(&mut name.left);
                }
                "cat" | "xVal" => {
                    let cache = self.cache(xml, &e.name)?;
                    self.categorize(&mut series, cache, draft)?;
                }
                "val" | "yVal" => values = self.cache(xml, &e.name)?,
                "bubbleSize" => sizes = self.cache(xml, &e.name)?,
                _ => {
                    let mut node = self.node(xml, e)?;
                    if node.name == "order" {
                        order = node.number("val");
                    } else {
                        left.children.push(node);
                    }
                }
            }
        }
        let mut said = Format::new();
        node::rest(&mut said, "", worded(left));
        sizes.file(&mut said, "sizes");
        self.measure(&mut series, values, &mut said)?;
        draft.series.push(Drawn { series, said, order, plot: draft.kinds.len() });
        Ok(())
    }

    /// Gives a series its categories, or the one before's where they are the
    /// same.
    fn categorize(&mut self, series: &mut Series, mut cache: Cache, draft: &Draft) -> Result<(), Error> {
        let mut format = Format::new();
        let left = Node { children: std::mem::take(&mut cache.left), ..Node::default() };
        node::rest(&mut format, "", worded(left));
        cache.file_formats(&mut format);
        if cache.numbers {
            for (n, text) in &mut cache.points {
                let code = cache.point_formats.get(n).or(cache.format_code.as_ref());
                match code.and_then(|code| date(text, code, draft.from_1904)) {
                    Some(date) => *text = date,
                    None => settle_number(text),
                }
            }
        }
        series.category_format = self.budget.share(format)?;
        let categories = place(cache.points, cache.declared, &mut self.budget)?;
        let before = draft.series.last().map(|d| &d.series.categories).filter(|before| ***before == categories);
        series.categories = before.map_or_else(|| Arc::new(categories), Arc::clone);
        Ok(())
    }

    /// Gives a series its values.
    fn measure(&mut self, series: &mut Series, mut cache: Cache, said: &mut Format) -> Result<(), Error> {
        let left = Node { name: "values".to_owned(), children: std::mem::take(&mut cache.left), ..Node::default() };
        if !left.is_bare() {
            node::rest(said, "values", worded(left));
        }
        cache.file_formats(said);
        let number = |text: &str| text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        series.no_numbers = cache.points.iter().filter(|(_, text)| number(text).is_none()).cloned().collect();
        let values = cache.points.into_iter().map(|(n, text)| (n, number(&text))).collect();
        series.values = place(values, cache.declared, &mut self.budget)?;
        series.format_code = cache.format_code;
        series.point_formats = cache.point_formats;
        Ok(())
    }

    /// What the element just started caches (`c:cat`, `c:val`, `c:tx`, a
    /// dimension of the newer charts), through its end tag.
    fn cache(&mut self, xml: &mut Source<'_>, name: &str) -> Result<Cache, Error> {
        let mut cache = Cache::default();
        let mut open = vec![name.to_owned()];
        // Where in the points each level of the categories starts.
        let mut levels = Vec::new();
        loop {
            match xml.next()? {
                Event::Start(e) => match e.name.as_str() {
                    "strRef" | "numRef" | "multiLvlStrRef" | "strCache" | "numCache" | "multiLvlStrCache"
                    | "strLit" | "numLit" | "lvl" | "txData" => {
                        levels.extend((e.name == "lvl").then_some(cache.points.len()));
                        cache.numbers |= e.name.starts_with("num");
                        // The newer charts say so on the level.
                        if let Some(count) = e.plain_attr("ptCount") {
                            cache.declared = cache.declared.max(count.parse().unwrap_or(0));
                        }
                        if let Some(code) = e.plain_attr("formatCode") {
                            cache.format_code = Some(code.to_owned());
                        }
                        if let Some(name) = e.plain_attr("name") {
                            cache.left.push(Node::said("levelName", name));
                        }
                        open.push(e.name);
                    }
                    "ptCount" => {
                        let node = self.node(xml, e)?;
                        cache.declared = value(&node).and_then(|n| n.parse().ok()).unwrap_or(0);
                    }
                    "formatCode" => cache.format_code = Some(xml.text()?),
                    "pt" => {
                        self.budget.take()?;
                        let n = e.plain_attr("idx").and_then(|n| n.parse().ok()).unwrap_or(cache.points.len());
                        if let Some(code) = e.plain_attr("formatCode") {
                            cache.point_formats.insert(n, code.to_owned());
                        }
                        cache.points.push((n, point_text(xml)?));
                    }
                    // A name may be written with no cache around it.
                    "v" => {
                        self.budget.take()?;
                        let text = xml.text()?;
                        cache.points.push((cache.points.len(), text));
                    }
                    _ => {
                        let node = self.node(xml, e)?;
                        // Where the figures come from doesn't count.
                        if open.last().is_some_and(|parent| node::counts(parent, &node.name)) {
                            cache.left.push(node);
                        }
                    }
                },
                Event::End(_) => {
                    open.pop();
                    if open.is_empty() {
                        break;
                    }
                }
                Event::Text(_) => {}
                Event::Eof => break,
            }
        }
        if levels.len() > 1 {
            cache.points = join_levels(&cache.points, &levels, &mut self.budget)?;
        }
        Ok(cache)
    }

    // -----------------------------------------------------------------------
    // The newer charts

    /// `cx:chartData`: the workbook, and the figures for the series to take.
    fn chart_data(
        &mut self,
        xml: &mut Source<'_>,
        e: Element,
        draft: &mut Draft,
        around: &mut Node,
    ) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        while let Some(e) = xml.child()? {
            if e.name != "data" {
                let node = self.node(xml, e)?;
                if node.name == "externalData" {
                    around.children.push(workbook(node));
                } else {
                    left.children.push(node);
                }
                continue;
            }
            self.budget.take()?;
            let mut own = self.start(xml.rels, e)?;
            let mut data = Data::default();
            while let Some(e) = xml.child()? {
                if matches!(e.name.as_str(), "strDim" | "numDim") {
                    let numbers = e.name == "numDim";
                    let kind = node::given_name(e.plain_attr("type").unwrap_or("val").to_owned());
                    let cache = self.cache(xml, &e.name)?;
                    data.dimensions.push((kind, Cache { numbers, ..cache }));
                } else {
                    let node = self.node(xml, e)?;
                    own.children.push(node);
                }
            }
            let id = node::given_name(own.attr("id").unwrap_or_default());
            if let Some(first) = draft.data.get_mut(&id) {
                first.more.append(&mut data.dimensions);
            } else {
                draft.data.insert(id, data);
            }
            left.put(own);
        }
        around.put(left);
        Ok(())
    }

    /// `cx:plotAreaRegion`: the series, each of a kind of its own.
    fn region(
        &mut self,
        xml: &mut Source<'_>,
        e: Element,
        draft: &mut Draft,
        around: &mut Node,
        named: &mut Vec<Vec<String>>,
    ) -> Result<(), Error> {
        let mut left = self.start(xml.rels, e)?;
        let mut kinds: HashSet<String> = draft.kinds.iter().cloned().collect();
        while let Some(e) = xml.child()? {
            let mut node = self.node(xml, e)?;
            if node.name != "series" {
                left.children.push(node);
                continue;
            }
            self.budget.take()?;
            let kind = node.attr("layoutId").unwrap_or_default();
            if kinds.insert(kind.clone()) {
                draft.kinds.push(kind.clone());
            }
            let mut series = Series { kind, hidden: node.flag("hidden") == Some(true), ..Series::default() };
            if let Some(tx) = node.child("tx") {
                let mut name = worded(Node { name: "title".to_owned(), children: vec![tx], ..Node::default() });
                series.name = name.attr("val");
                node.children.append(&mut name.children);
            }
            let (axes, children) = node.children.into_iter().partition(|c| c.name == "axisId");
            node.children = children;
            named.push(axes.into_iter().map(|id: Node| value(&id).map_or(id.text.clone(), str::to_owned)).collect());
            let mut said = Format::new();
            let of = node.child("dataId").and_then(|mut id| id.attr("val"));
            node::rest(&mut said, "", worded(node));
            if let Some(id) = of {
                self.take_data(&mut series, &node::given_name(id), draft, &mut said)?;
            }
            draft.series.push(Drawn { series, said, order: None, plot: 0 });
        }
        around.children.append(&mut left.children);
        around.put(left);
        Ok(())
    }

    /// Gives a series the figures it names: its labels, its first numbers,
    /// and what else there is by its type.
    fn take_data(&mut self, series: &mut Series, id: &str, draft: &mut Draft, said: &mut Format) -> Result<(), Error> {
        let Some(data) = draft.data.get_mut(id) else {
            node::file(said, "dataId".to_owned(), id.to_owned());
            return Ok(());
        };
        // Any number of series may name the same figures.
        let points = data.dimensions.iter().flat_map(|(_, cache)| &cache.points);
        self.budget.take_n(points.map(|(_, text)| 1 + text.len() / TEXT_COST).sum())?;
        data.used = true;
        let dimensions: Vec<(String, Cache)> =
            data.dimensions.iter().map(|(kind, cache)| (kind.clone(), cache.copy())).collect();
        let mut measured = false;
        for (kind, cache) in dimensions {
            if kind == "cat" && series.categories.is_empty() {
                self.categorize(series, cache, draft)?;
            } else if cache.numbers && !measured {
                measured = true;
                if kind != "val" {
                    said.insert("values.type".into(), kind);
                }
                self.measure(series, cache, said)?;
            } else {
                cache.file(said, &kind);
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Shapes on a chart

    /// The shapes drawn on a chart, which are a part of their own.
    fn chart_drawing(&mut self, part: &str, said: &mut Format) -> Result<(), Error> {
        let text = self.text(part)?;
        let rels = self.pkg.relationships(part)?;
        let (mut xml, root) = Source::open(&text, part, &rels, &["userShapes"])?;
        let left = self.start(&rels, root)?;
        node::rest(said, "drawing", left);
        let mut n = 0;
        while let Some(e) = xml.child()? {
            self.budget.take()?;
            n += 1;
            let anchor = self.node(&mut xml, e)?;
            node::rest(said, &format!("drawing[{n}]"), drawn(anchor));
        }
        self.other_parts(&rels, said)
    }
}

// ---------------------------------------------------------------------------
// Figures

impl Cache {
    fn copy(&self) -> Self {
        Self {
            points: self.points.clone(),
            declared: self.declared,
            numbers: self.numbers,
            format_code: self.format_code.clone(),
            point_formats: self.point_formats.clone(),
            left: self.left.clone(),
        }
    }

    fn file_formats(&self, into: &mut Format) {
        into.extend(self.format_code.iter().map(|code| ("numberFormat".into(), code.clone())));
        let own = self.point_formats.iter();
        into.extend(own.map(|(n, code)| (format!("{}.numberFormat", point(*n)).into(), code.clone())));
    }

    /// Files all it holds under a path, its figures in one line.
    fn file(mut self, said: &mut Format, path: &str) {
        let figures = self.listed();
        if !figures.is_empty() {
            node::file(said, path.to_owned(), figures);
        }
        let mut more = Format::new();
        self.file_formats(&mut more);
        let left = Node { children: std::mem::take(&mut self.left), ..Node::default() };
        node::rest(&mut more, "", worded(left));
        said.extend(more.into_iter().map(|(name, value)| (format!("{path}.{name}").into(), value)));
    }

    /// All in one line: `1; 2; 3`. A point that doesn't follow the one before
    /// says which it is, and the last whether more are declared.
    fn listed(&self) -> String {
        let mut next = 0;
        let mut out: Vec<String> = Vec::with_capacity(self.points.len());
        for (n, text) in &self.points {
            let mut text = text.trim().to_owned();
            if self.numbers {
                settle_number(&mut text);
            }
            out.push(if *n == next { text } else { format!("({}) {text}", n.saturating_add(1)) });
            next = n.saturating_add(1);
        }
        if self.declared > next {
            out.push(format!("of {}", self.declared));
        }
        out.join("; ")
    }
}

/// The text of the point just started, through its end tag: in a `c:v`, or
/// right in it (`cx:pt`).
fn point_text(xml: &mut Source<'_>) -> Result<String, Error> {
    let (mut own, mut held) = (String::new(), None);
    let mut depth = 0usize;
    loop {
        match xml.next()? {
            Event::Start(e) if e.name == "v" && depth == 0 => held = Some(xml.text()?),
            Event::Start(_) => depth += 1,
            Event::Text(text) if depth == 0 => own.push_str(&text),
            Event::Text(_) => {}
            Event::End(_) if depth > 0 => depth -= 1,
            Event::End(_) | Event::Eof => return Ok(held.unwrap_or(own)),
        }
    }
}

/// Point indices are written by the file: every slot up to the highest is
/// charged to the record budget, so a lone point at a far index costs what
/// its padding does. Padding has no bytes in the file to bound it, so each
/// empty slot costs [`PADDING_COST`] records.
fn place<T: Clone + Default>(
    points: Vec<(usize, T)>,
    declared: usize,
    budget: &mut super::Budget,
) -> Result<Vec<T>, Error> {
    let highest = points.iter().map(|p| p.0.checked_add(1)).try_fold(0usize, |m, n| n.map(|n| m.max(n)));
    let len = highest
        .ok_or_else(|| Error::new(ErrorCode::InvalidArchive, "a chart point index is out of range"))?
        .max(declared);
    budget.take_n(len.saturating_sub(points.len()).saturating_mul(PADDING_COST))?;
    let mut out = vec![T::default(); len];
    for (i, v) in points {
        out[i] = v;
    }
    Ok(out)
}

/// The labels of categories in levels, innermost first: `Q1 / 2026`. An outer
/// level has a label only where it changes, which stands for the points after
/// it too. `starts` has where each level's labels start.
fn join_levels(
    points: &[(usize, String)],
    starts: &[usize],
    budget: &mut super::Budget,
) -> Result<Vec<(usize, String)>, Error> {
    let ends = starts.iter().skip(1).copied().chain([points.len()]);
    let mut levels = starts.iter().zip(ends).map(|(&from, to)| &points[from..to]);
    let mut joined: BTreeMap<usize, String> = levels.next().into_iter().flatten().cloned().collect();
    for level in levels {
        let own: BTreeMap<usize, &str> = level.iter().map(|(n, text)| (*n, text.as_str())).collect();
        for n in own.keys() {
            joined.entry(*n).or_default();
        }
        let mut own = own.into_iter().peekable();
        let mut current = None;
        for (n, text) in &mut joined {
            // Each level stands at every point, which the file doesn't write.
            match own.next_if(|(at, _)| at <= n) {
                Some((_, label)) => current = Some(label),
                None => budget.take_n(1 + current.map_or(0, str::len) / TEXT_COST)?,
            }
            if let Some(label) = current {
                text.push_str(" / ");
                text.push_str(label);
            }
        }
    }
    Ok(joined.into_iter().collect())
}

/// What a number format writes of a number.
#[derive(Default)]
struct Shows {
    date: bool,
    time: bool,
    /// Digits, or time that goes on past a day (`[h]:mm`).
    number: bool,
}

impl Shows {
    fn of(code: &str) -> Self {
        let mut shows = Self::default();
        let mut chars = code.split(';').next().unwrap_or_default().chars();
        let mut seconds = false;
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    chars.by_ref().find(|c| *c == '"');
                }
                '\\' | '_' | '*' => {
                    chars.next();
                }
                '[' => {
                    let inside: String = chars.by_ref().take_while(|c| *c != ']').collect();
                    shows.number |=
                        !inside.is_empty() && inside.chars().all(|c| matches!(c.to_ascii_lowercase(), 'h' | 'm' | 's'));
                }
                'y' | 'Y' | 'd' | 'D' => shows.date = true,
                'h' | 'H' | 's' | 'S' => shows.time = true,
                // Months beside a date or alone, minutes beside a time.
                'm' | 'M' => shows.date |= !shows.time,
                // Fractions of a second are no digits of the number.
                '0' if seconds => {}
                '0' | '#' | '?' => shows.number = true,
                _ => {}
            }
            seconds = matches!(c, 's' | 'S') || (seconds && matches!(c, '.' | '0'));
        }
        // `mm:ss` has minutes.
        if shows.time && !code.contains(['y', 'Y', 'd', 'D']) {
            shows.date = false;
        }
        shows
    }
}

/// The number of a day as its date, `2023-12-31`, with the time of day where
/// it has one, if `code` writes dates. Days count from 1900, with a 29
/// February that year didn't have, or from 1904.
fn date(number: &str, code: &str, from_1904: bool) -> Option<String> {
    let shows = Shows::of(code);
    if shows.number || !(shows.date || shows.time) {
        return None;
    }
    let serial: f64 = number.trim().parse().ok().filter(|n: &f64| (0.0..2_958_466.0).contains(n))?;
    let milliseconds = (serial * 86_400_000.0).round() as i64;
    let (day, rest) = (milliseconds / 86_400_000, milliseconds % 86_400_000);
    let mut out = String::new();
    // A time of day alone is a number below one.
    if day > 0 || shows.date {
        out = match day {
            0 if !from_1904 => return None,
            60 if !from_1904 => "1900-02-29".to_owned(),
            _ => {
                // Days since 1970-01-01.
                let since = if from_1904 { day - 24_107 } else { day - if day < 60 { 25_568 } else { 25_569 } };
                let (year, month, day) = civil(since);
                format!("{year:04}-{month:02}-{day:02}")
            }
        };
        if rest == 0 && !shows.time {
            return Some(out);
        }
        out.push(' ');
    }
    let (seconds, thousandths) = (rest / 1000, rest % 1000);
    let _ = write!(out, "{:02}:{:02}", seconds / 3600, seconds / 60 % 60);
    if seconds % 60 != 0 || thousandths != 0 {
        let _ = write!(out, ":{:02}", seconds % 60);
    }
    if thousandths != 0 {
        let _ = write!(out, ".{thousandths:03}");
    }
    Some(out)
}

/// The date a number of days after 1970-01-01, by eras of 400 years that
/// start in March.
fn civil(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i64::from(month <= 2), month, day)
}

// ---------------------------------------------------------------------------
// Axes

const PRIMARY: [&str; 3] = ["categoryAxis", "valueAxis", "seriesAxis"];
const SECONDARY: [&str; 3] = ["secondaryCategoryAxis", "secondaryValueAxis", "secondarySeriesAxis"];

/// Takes the id of an axis, which only the plots use.
fn axis(mut node: Node) -> Axis {
    let scaled = |name: &str| node.children.iter().any(|c| c.name == name);
    let kind = match node.name.as_str() {
        "catAx" => "category",
        "dateAx" => "date",
        "serAx" => "series",
        "axis" if scaled("catScaling") => "category",
        _ => "value",
    };
    let id = node.child("axId").and_then(|mut id| id.attr("val")).or_else(|| node.attr("id"));
    Axis { id: id.unwrap_or_default(), kind, node }
}

/// What each axis is called, by its id, and which of the plots are on the
/// secondary value axis. `plots` has the ids each one names: first its
/// category or X axis, then its value or Y axis, then the axis along the
/// series that some 3-D charts have. The first plot has the primary ones.
fn axis_names(axes: &[Axis], plots: &[Vec<String>]) -> (HashMap<String, &'static str>, Vec<bool>) {
    let kinds: HashMap<&str, &str> = axes.iter().map(|a| (a.id.as_str(), a.kind)).collect();
    let mut names: HashMap<String, &'static str> = HashMap::new();
    let mut primary: [Option<&str>; 3] = [None; 3];
    let mut secondary = Vec::new();
    for ids in plots {
        // A 3-D bar chart names a third axis that isn't there.
        let known = ids.iter().filter_map(|id| Some((id.as_str(), *kinds.get(id.as_str())?)));
        let with_labels = known.clone().any(|(_, kind)| matches!(kind, "category" | "date"));
        let mut own: [Option<&str>; 3] = [None; 3];
        for (id, kind) in known {
            let role = match kind {
                "series" => 2,
                "value" if with_labels || own[0].is_some() => 1,
                _ => 0,
            };
            own[role] = own[role].or(Some(id));
            let first = *primary[role].get_or_insert(id);
            names.entry(id.to_owned()).or_insert(if first == id { PRIMARY[role] } else { SECONDARY[role] });
        }
        secondary.push(own[1].is_some() && own[1] != primary[1]);
    }
    (names, secondary)
}

// ---------------------------------------------------------------------------
// Settings

/// Parts of a chart that only say how something looks. What is below them in
/// a path is looks too.
const LOOKS: &[&str] = &[
    "adjustments",
    "align",
    "backWall",
    "bandFmts",
    "bubble3D",
    "bubbleScale",
    "clrMapOvr",
    "dropLines",
    "effectDag",
    "effects",
    "explosion",
    "ext",
    "fill",
    "firstSliceAng",
    "floor",
    "fmtOvrs",
    "from",
    "gapDepth",
    "gapWidth",
    "holeSize",
    "invertIfNegative",
    "invertSolidFillFmt",
    "layout",
    "lblAlgn",
    "lblOffset",
    "leaderLines",
    "line",
    "listStyle",
    "majorGridlines",
    "majorTickMark",
    "majorTickMarks",
    "marker",
    "minorGridlines",
    "minorTickMark",
    "minorTickMarks",
    "noMultiLvlLbl",
    "offset",
    "outline",
    "overlap",
    "overlay",
    "parentLabelLayout",
    "pictureOptions",
    "pivotFmts",
    "plotSurface",
    "position",
    "radarStyle",
    "roundedCorners",
    "scatterStyle",
    "scene3d",
    "secondPieSize",
    "serLines",
    "shape",
    "showLeaderLines",
    "sideWall",
    "smooth",
    "sp3d",
    "spPr",
    "style",
    "textBox",
    "themeOverride",
    "tickMarkSkip",
    "to",
    "valueColors",
    "varyColors",
    "view3D",
    "wireframe",
];

/// The path is about looks alone: some part of it is, or it is about the
/// formatting of a text, which is below the text itself.
fn is_look(path: &str) -> bool {
    let mut words = path.split('.').map(|word| word.split('[').next().unwrap_or(word)).peekable();
    while let Some(word) = words.next() {
        if LOOKS.binary_search(&word).is_ok() || (word == "text" && words.peek().is_some()) {
            return true;
        }
    }
    false
}

/// Whether labels show anything, or say something about a point, or leave
/// open whether they show something. The size of a bubble is no such thing:
/// some programs leave it out where there are no bubbles.
fn shows_labels(said: &Format) -> bool {
    let mut own = said.iter().filter(|(path, _)| path.starts_with("labels"));
    if said.get("labels.shows").is_none_or(|shown| shown != NO_LABEL) {
        return own.next().is_some();
    }
    own.any(|(path, value)| path.starts_with("labels.point[") || (&**path == "labels.unset" && value != "bubbleSize"))
}

fn without_labels(said: &mut Format) {
    said.retain(|path, _| path != "labels" && !path.starts_with("labels."));
}

/// Settings that are numbers, and places on a chart, which programs write with
/// more digits or fewer: `3.0`, `8.55E-2`.
const NUMBERS: &[&str] = &[
    "backward",
    "binCount",
    "binSize",
    "crossesAt",
    "custUnit",
    "forward",
    "h",
    "intercept",
    "logBase",
    "majorUnit",
    "max",
    "min",
    "minorUnit",
    "splitPos",
    "val",
    "w",
    "x",
    "y",
];

/// Writes a number the one way it compares.
fn settle_number(text: &mut String) {
    if let Some(number) = text.trim().parse::<f64>().ok().filter(|n| n.is_finite()) {
        // `1e300` in digits would be 300 of them.
        let in_digits = number == 0.0 || (1e-9..1e21).contains(&number.abs());
        *text = if in_digits { number.to_string() } else { format!("{number:e}") };
    }
}

/// What the figures call a point: the k-th of a series.
fn point(n: usize) -> String {
    format!("point[{}]", n.saturating_add(1))
}

fn value(node: &Node) -> Option<&str> {
    node.attrs.iter().find(|a| a.name == "val" && !a.prefixed).map(|a| a.value.as_str())
}

/// An element that says yes or no, which says yes without a value.
fn is_on(node: &Node) -> bool {
    value(node).is_none_or(|v| v == "1")
}

/// The workbook a chart takes its figures from, by what is in it. It may
/// hold more than the chart shows, or figures the chart was never given.
fn workbook(mut node: Node) -> Node {
    "workbook".clone_into(&mut node.name);
    if let Some((rid, target)) = node.target("id") {
        node.says(&target.map_or(rid, |t| t.to_string()));
    }
    node
}

/// What a label can show, as the older charts name it, as the newer ones do,
/// and as the comparison does.
const LABEL_PARTS: [(&str, &str); 7] = [
    ("showLegendKey", "legendKey"),
    ("showSerName", "seriesName"),
    ("showCatName", "categoryName"),
    ("showVal", "value"),
    ("showPercent", "percent"),
    ("showBubbleSize", "bubbleSize"),
    // A range of cells, which is from 2013 and off where nothing is said.
    ("showDataLabelsRange", "cells"),
];

const NO_LABEL: &str = "nothing";

/// Puts what labels show in one value: `value, percent`. One that is not said
/// to be on or off is named apart, since the standard leaves it open.
fn labelled(node: &mut Node) {
    let mut said: Vec<(&str, bool)> = Vec::new();
    if let Some(mut visibility) = node.child("visibility") {
        for (_, name) in LABEL_PARTS {
            said.extend(visibility.flag(name).map(|on| (name, on)));
        }
        node.put(visibility);
    }
    for (element, name) in LABEL_PARTS {
        said.extend(node.child(element).map(|own| (name, is_on(&own))));
    }
    let mut on: Vec<&str> = said.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
    // Labels that are taken away show as little as those with all turned off.
    let hidden = node.name == "dataLabelHidden" || node.children.iter().any(|c| c.name == "delete" && is_on(c));
    if hidden {
        node.children.retain(|c| c.name != "delete");
        on.clear();
    }
    if said.is_empty() && !hidden {
        return;
    }
    let shown = if on.is_empty() { NO_LABEL.to_owned() } else { on.join(", ") };
    node.children.insert(0, Node::said("shows", &shown));
    let parts = if node.name.starts_with("data") { 1..4 } else { 0..6 };
    let open: Vec<&str> = LABEL_PARTS[parts]
        .iter()
        .map(|(_, name)| *name)
        .filter(|name| said.iter().all(|(own, _)| own != name))
        .collect();
    if !open.is_empty() && !hidden {
        node.children.push(Node::said("unset", &open.join(", ")));
    }
}

/// Elements whose being there says something, though nothing they hold may.
const PRESENT: &[&str] = &[
    "categoryAxis",
    "dTable",
    "hiLowLines",
    "legend",
    "secondaryCategoryAxis",
    "secondaryValueAxis",
    "seriesAxis",
    "trendline",
    "upDownBars",
    "valueAxis",
];

/// An element of a chart with its parts under the names they compare by: a
/// shape's fill and line as a shape has them, a text's formatting as a run
/// has it, a point by its place among the figures.
fn worded(node: Node) -> Node {
    let Node { name: parent, attrs, children, text } = node;
    let mut out = Node { attrs, text, ..Node::named(&parent) };
    for attr in out.attrs.iter_mut().filter(|a| a.name == "pos") {
        "position".clone_into(&mut attr.name);
    }
    if PRESENT.contains(&parent.as_str()) {
        out.says(&Reference::There.written());
    }
    for mut child in children {
        if child.children.is_empty()
            && value(&child).is_none()
            && let Some(default) = node::default_value(&parent, &child.name)
        {
            child.says(default);
        }
        if NUMBERS.contains(&child.name.as_str()) {
            child.attrs.iter_mut().filter(|a| a.name == "val").for_each(|a| settle_number(&mut a.value));
        }
        // Theirs are attributes.
        if matches!(child.name.as_str(), "binning" | "catScaling" | "valScaling") {
            child.attrs.iter_mut().for_each(|a| settle_number(&mut a.value));
        }
        match child.name.as_str() {
            "spPr" => painted(child, &mut out),
            "txPr" => dressed(child, &mut out),
            "tx" => said_by(child, &parent, &mut out),
            "strRef" | "numRef" | "strLit" | "numLit" | "dlblRangeCache" | "dlblFieldTableCache" => {
                let (list, code) = listed(&child);
                out.says(&list);
                out.children.extend(code.map(|code| Node::said("numberFormat", &code)));
            }
            // Mostly a space or a line break, which would go for nothing.
            "separator" => out.children.push(Node::said("separator", &child.text)),
            // Only hold others.
            "scaling" | "valScaling" | "catScaling" | "manualLayout" => {
                let mut inside = worded(child);
                out.attrs.append(&mut inside.attrs);
                out.children.append(&mut inside.children);
            }
            "subtotals" => {
                let places = child.children.iter().filter_map(|idx| value(idx)?.parse::<usize>().ok());
                let places: Vec<String> = places.map(|n| n.saturating_add(1).to_string()).collect();
                out.children.extend((!places.is_empty()).then(|| Node::said("subtotals", &places.join(", "))));
            }
            "dPt" | "dLbl" | "dataPt" | "dataLabel" | "dataLabelHidden" | "legendEntry" => {
                let entry = child.name == "legendEntry";
                if child.name.starts_with("dLbl") || child.name.starts_with("dataLabel") {
                    labelled(&mut child);
                }
                let n = match child.child("idx") {
                    Some(mut idx) => idx.number("val"),
                    None => child.number("idx"),
                };
                if let Some(n) = n {
                    child.name = if entry { point(n).replacen("point", "entry", 1) } else { point(n) };
                }
                out.children.push(worded(child));
            }
            "numFmt" => {
                "numberFormat".clone_into(&mut child.name);
                if let Some(code) = child.attr("formatCode") {
                    child.says(&code);
                }
                out.children.push(child);
            }
            "errBars" => {
                let direction = child.child("errDir").and_then(|mut d| d.attr("val"));
                child.name = format!("{}rrorBars", direction.map_or("e".to_owned(), |d| format!("{d}E")));
                out.children.push(worded(child));
            }
            "dLbls" | "dataLabels" => {
                labelled(&mut child);
                if child.name == "dataLabels" {
                    child.says(&Reference::There.written());
                }
                out.children.push(worded(Node { name: "labels".to_owned(), ..child }));
            }
            name => {
                let child = worded(Node { name: renamed(name).to_owned(), ..child });
                // Laid out automatically, which is so without it too, or a
                // list that some labels have with nothing in it.
                let nothing = ["chartArea", "dlblFieldTable", "layout", "layoutPr", "plotArea"];
                if !(child.is_bare() && nothing.contains(&child.name.as_str())) {
                    out.children.push(child);
                }
            }
        }
    }
    out
}

/// Words for what readers of a comparison meet often.
fn renamed(name: &str) -> &str {
    match name {
        "axPos" | "dLblPos" | "legendPos" => "position",
        "barDir" => "direction",
        "delete" => "hidden",
        "tickLblPos" => "tickLabels",
        name => name,
    }
}

/// What a cache in an element that was read whole holds, in one line, and its
/// number format.
fn listed(node: &Node) -> (String, Option<String>) {
    let mut cache = Cache::default();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        match node.name.as_str() {
            "ptCount" => cache.declared = value(node).and_then(|n| n.parse().ok()).unwrap_or(0),
            "formatCode" => cache.format_code = Some(node.text.clone()),
            "pt" => {
                let n = node.attrs.iter().find(|a| a.name == "idx").and_then(|a| a.value.parse().ok());
                let text = node.children.iter().find(|c| c.name == "v").map_or("", |v| &v.text);
                cache.points.push((n.unwrap_or(cache.points.len()), text.to_owned()));
            }
            name => {
                cache.numbers |= name.starts_with("num");
                open.extend(node.children.iter().rev());
            }
        }
    }
    (cache.listed(), cache.format_code)
}

/// A shape's own properties under the names a shape has them by.
pub(super) fn painted(mut own: Node, out: &mut Node) {
    for mut child in std::mem::take(&mut own.children) {
        match child.name.as_str() {
            "ln" => {
                let line = line(&child);
                out.children.extend((line != Line::default()).then(|| Node::said("line", &line.to_string())));
            }
            "prstGeom" => {
                out.children.extend(child.attr("prst").map(|preset| Node::said("outline", &preset)));
                let mut adjusted = Format::new();
                adjustments(&mut child, "adjustments", &mut adjusted);
                out.children.extend(adjusted.iter().map(|(name, value)| Node::said(name, value)));
                own.put(child);
            }
            "effectLst" | "effectDag" | "scene3d" | "sp3d" => out.children.push(child),
            name if FILLS.contains(&name) => out.children.push(Node::said("fill", &settled(child.describe()))),
            _ => own.children.push(child),
        }
    }
    out.put(own);
}

fn with_attributes(name: &str, format: Format) -> Node {
    let attrs = format.into_iter().map(|(name, value)| Node::attribute(&name, value)).collect();
    Node { attrs, ..Node::named(name) }
}

/// What is common to a formatted text and to formatting alone: the box, and a
/// list style.
fn boxed(child: Node, out: &mut Node) {
    if child.name == "bodyPr" {
        let mut format = text_box(child);
        // The one default that the schema gives.
        if format.get("upright").is_some_and(|v| v == "0") {
            format.remove("upright");
        }
        out.children.extend((!format.is_empty()).then(|| with_attributes("textBox", format)));
    } else if !child.is_bare() {
        let name = if child.name == "lstStyle" { "listStyle".to_owned() } else { child.name.clone() };
        out.children.push(Node::said(&name, &settled(child.describe_inside())));
    }
}

/// How the text of an element is formatted that says none itself (`c:txPr`).
fn dressed(body: Node, out: &mut Node) {
    for mut child in body.children {
        if child.name != "p" {
            boxed(child, out);
            continue;
        }
        let style = child.child("pPr").map(paragraph_format).unwrap_or_default();
        let mut format = style.run;
        // The newer charts have the formatting on the paragraph's mark, and
        // the default empty.
        if let Some(mark) = child.child("endParaRPr") {
            inherit(&mut format, &run_format(mark));
        }
        format.extend(style.paragraph);
        out.children.extend((!format.is_empty()).then(|| with_attributes("text", format)));
        out.put(child);
    }
}

/// What a title or a label says itself (`c:tx`), and how: a title has the
/// words for its value, and everything else in a `text` of its own.
fn said_by(tx: Node, parent: &str, out: &mut Node) {
    let mut held = Node::default();
    let mut words = None;
    for mut child in tx.children {
        match child.name.as_str() {
            "rich" => words = Some(written(child, &mut held)),
            // `cx:txData` has its one text right in it.
            "txData" => {
                words = child.child("v").map(|v| v.text);
                held.put(child);
            }
            "strRef" | "strLit" => {
                let mut cells = Vec::new();
                points_of(&child, &mut cells);
                words = Some(cells.join("\n"));
            }
            _ => held.children.push(child),
        }
    }
    let title = parent == "title";
    match words {
        Some(words) if title && words.trim().is_empty() => held.children.push(Node::said("blank", "1")),
        Some(words) if title => out.says(&words),
        Some(words) => match held.children.iter_mut().find(|c| c.name == "text") {
            Some(text) => text.says(&words),
            None => held.children.insert(0, Node::said("text", &words)),
        },
        None => {}
    }
    out.children.append(&mut held.children);
}

fn points_of(node: &Node, out: &mut Vec<String>) {
    if node.name == "v" {
        out.push(node.text.clone());
    }
    for child in node.children.iter().filter(|c| node::counts(&node.name, &c.name)) {
        points_of(child, out);
    }
}

/// The words of a rich text. Its formatting goes to `out` as one `text`, or
/// as one for each stretch that is formatted alike, with the character it
/// starts at.
fn written(body: Node, out: &mut Node) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut stretches: Vec<Format> = Vec::new();
    let mut at = 1;
    for mut child in body.children {
        if child.name != "p" {
            boxed(child, out);
            continue;
        }
        let style = child.child("pPr").map(paragraph_format).unwrap_or_default();
        let mut words = String::new();
        for mut run in std::mem::take(&mut child.children) {
            let piece = match run.name.as_str() {
                "r" => run.child("t").map(|t| t.text).unwrap_or_default(),
                // What a label shows of its point, `[VALUE]`.
                "fld" => {
                    run.child("t");
                    format!("[{}]", run.attr("type").unwrap_or_else(|| "field".to_owned()))
                }
                "br" => {
                    words.push('\n');
                    at += 1;
                    continue;
                }
                "m" => {
                    let mut text = String::new();
                    collect_text(&run, &mut text);
                    text
                }
                _ => {
                    child.children.push(run);
                    continue;
                }
            };
            let mut format = run.child("rPr").map(run_format).unwrap_or_default();
            node::rest(&mut format, "", run);
            inherit(&mut format, &style.run);
            format.extend(style.paragraph.clone());
            let start = at;
            at += piece.chars().count();
            words.push_str(&piece);
            let alike = |last: &Format| last.iter().filter(|(k, _)| k.as_ref() != "from").eq(format.iter());
            if !piece.is_empty() && !stretches.last().is_some_and(alike) {
                if !stretches.is_empty() {
                    format.insert("from".into(), start.to_string());
                }
                stretches.push(format);
            }
        }
        out.put(child);
        lines.push(words);
        at += 1;
    }
    let formatted = stretches.into_iter().filter(|format| !format.is_empty());
    out.children.extend(formatted.map(|format| with_attributes("text", format)));
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// Shapes on a chart

/// A shape and the place that its anchor gives it on the chart.
fn drawn(anchor: Node) -> Node {
    let mut out = Node { attrs: anchor.attrs, ..Node::named("drawing") };
    for mut child in anchor.children {
        if !matches!(child.name.as_str(), "sp" | "grpSp" | "graphicFrame" | "cxnSp" | "pic") {
            // `from` and `to`, in shares of the chart's size.
            child.children.iter_mut().for_each(|share| settle_number(&mut share.text));
            out.children.push(child);
            continue;
        }
        // Its own place says the same as the anchor's, in other units.
        if let Some(mut own) = child.child("spPr").or_else(|| child.child("grpSpPr")) {
            if let Some(mut frame) = own.child("xfrm") {
                frame.children.retain(|c| !matches!(c.name.as_str(), "off" | "ext"));
                own.put(frame);
            }
            child.children.insert(0, own);
        }
        object(child, &mut out);
    }
    out
}

/// What a shape on a chart is and says, under the names a shape on a slide
/// has it by, and the same for the members of a group.
fn object(node: Node, out: &mut Node) {
    out.children.push(Node::said("kind", &node.name));
    out.attrs.extend(node.attrs);
    for mut child in node.children {
        match child.name.as_str() {
            "spPr" | "grpSpPr" => painted(child, out),
            "txBody" => {
                let mut held = Node::default();
                let words = written(child, &mut held);
                match held.children.iter_mut().find(|c| c.name == "text") {
                    Some(text) => text.says(&words),
                    None if words.is_empty() => {}
                    None => held.children.push(Node::said("text", &words)),
                }
                out.children.append(&mut held.children);
            }
            "blipFill" => {
                let mut fill = child;
                if let Some(mut blip) = fill.child("blip") {
                    let image = blip.target("embed").or_else(|| blip.target("link"));
                    out.children
                        .extend(image.map(|(rid, image)| Node::said("image", &image.map_or(rid, |i| i.to_string()))));
                    fill.put(blip);
                }
                out.put(fill);
            }
            "sp" | "grpSp" | "graphicFrame" | "cxnSp" | "pic" => {
                let mut member = Node::named("drawing");
                object(child, &mut member);
                out.children.push(member);
            }
            name if name.starts_with("nv") => {
                if let Some(mut own) = child.child("cNvPr") {
                    own.attrs.retain(|a| a.name != "id");
                    for (name, word) in [("name", "name"), ("descr", "altText"), ("title", "altTitle")] {
                        out.children.extend(own.attr(name).map(|value| Node::said(word, &value)));
                    }
                    let to = own.child("hlinkClick").and_then(link);
                    out.children.extend(to.map(|to| Node::said("link", &to)));
                    out.put(own);
                }
                // The others say which shapes a connector holds on to.
                child.children.retain(|c| !c.is_bare());
                out.put(child);
            }
            _ => out.children.push(child),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LOOKS, date};

    #[test]
    fn looks_are_in_order() {
        assert!(LOOKS.is_sorted());
    }

    #[test]
    fn a_number_reads_as_the_date_its_format_writes() {
        let on = |number: &str, code: &str| date(number, code, false);
        let is = |number: &str, code: &str, shown: &str| assert_eq!(on(number, code).as_deref(), Some(shown), "{code}");
        for code in ["yyyy-mm-dd", "m/d/yyyy", "mmm\\-yy", "[$-409]d\\-mmm\\-yy;@", "yyyy\"년\" m\"월\"", "mmmm"] {
            is("45291", code, "2023-12-31");
        }
        is("45291.5", "m/d/yyyy", "2023-12-31 12:00");
        is("45291", "m/d/yyyy h:mm", "2023-12-31 00:00");
        is("45291.000011574", "yyyy-mm-dd", "2023-12-31 00:00:01");
        is("0.75", "h:mm AM/PM", "18:00");
        is("0.5", "mm:ss.000", "12:00");
        // The leap day of 1900 that Excel has and the calendar doesn't.
        is("1", "yyyy", "1900-01-01");
        is("59", "yyyy", "1900-02-28");
        is("60", "yyyy", "1900-02-29");
        is("61", "yyyy", "1900-03-01");
        is("2958465", "yyyy", "9999-12-31");
        assert_eq!(date("0", "yyyy", true).as_deref(), Some("1904-01-01"));
        assert_eq!(date("43829", "yyyy", true).as_deref(), Some("2023-12-31"));
        for code in ["General", "0", "#,##0", "0.0%", "[h]:mm", "0 \"days\"", "@", "[Red]0", "\"day\""] {
            assert_eq!(on("45291", code), None, "{code}");
        }
        for number in ["-1", "0", "2958466", "soon", "NaN"] {
            assert_eq!(on(number, "yyyy-mm-dd"), None, "{number}");
        }
    }
}
