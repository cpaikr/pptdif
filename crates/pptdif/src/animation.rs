//! A slide's animations (`p:timing`): each effect by what it does and which
//! shape it is on, and everything the timeline holds by its path.
//!
//! PowerPoint nests an effect in four levels of containers and gives every
//! node a number. The effects are lifted out, so that they can be listed and
//! compared one by one, and the numbers don't count.

use crate::model::{Animation, Page};
use crate::node::{Node, Reference, rest};

/// Reads the timeline into `page`. One in which nothing moves, appears, or
/// plays is what PowerPoint leaves behind when the last effect is deleted,
/// and says nothing.
pub(crate) fn read(mut timing: Node, page: &mut Page) {
    if !timing.has(&["cBhvr", "cMediaNode"]) {
        return;
    }
    refer(&mut timing);
    let mut effects = Vec::new();
    lift(&mut timing, &mut effects);
    for (n, effect) in effects.into_iter().enumerate() {
        page.animations.push(describe(&effect));
        rest(&mut page.timeline, &format!("animations[{}]", n + 1), effect);
    }
    rest(&mut page.timeline, "timeline", timing);
}

/// Makes every shape id a reference, which compares by the shape it names.
fn refer(node: &mut Node) {
    for attr in node.attrs.iter_mut().filter(|a| a.name == "spid") {
        if let Ok(id) = attr.value.parse() {
            attr.value = Reference::Shape(id).written();
        }
    }
    node.children.iter_mut().for_each(refer);
}

/// The attribute `name` of a node's own `p:cTn`.
fn timing_of<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    let own = node.children.iter().find(|c| c.name == "cTn")?;
    own.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
}

/// Moves each effect out of the tree, leaving a mark where it was.
fn lift(node: &mut Node, effects: &mut Vec<Node>) {
    for child in &mut node.children {
        if timing_of(child, "presetClass").is_some() {
            let mark = Node { name: "effect".to_owned(), ..Node::default() };
            effects.push(std::mem::replace(child, mark));
        } else {
            lift(child, effects);
        }
    }
}

/// The first value of the attribute `name` on an element called `element`
/// (any, when it is empty) in the tree.
fn find<'a>(node: &'a Node, element: &str, name: &str) -> Option<&'a str> {
    let own = node.attrs.iter().find(|a| a.name == name && (element.is_empty() || node.name == element));
    own.map(|a| a.value.as_str()).or_else(|| node.children.iter().find_map(|c| find(c, element, name)))
}

fn describe(effect: &Node) -> Animation {
    let class = match timing_of(effect, "presetClass").unwrap_or_default() {
        "entr" => "entrance",
        "emph" => "emphasis",
        "path" => "motion path",
        "verb" => "action",
        "mediacall" => "media",
        class => class,
    };
    // `fade`, `wipe(left)`; an effect without a filter goes by its number.
    let what = find(effect, "animEffect", "filter")
        .map(str::to_owned)
        .or_else(|| timing_of(effect, "presetID").map(|id| format!("effect {id}")))
        .unwrap_or_default();
    let start = match timing_of(effect, "nodeType").unwrap_or_default() {
        "clickEffect" => "on click",
        "withEffect" => "with the one before",
        "afterEffect" => "after the one before",
        start => start,
    };
    let shape = find(effect, "", "spid").and_then(|id| id.trim_matches('\0').strip_prefix("shape:")?.parse().ok());
    Animation { effect: format!("{class}: {what}"), shape, start: start.to_owned() }
}
