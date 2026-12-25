//! Which masters and layouts of two decks are the same, and what they are
//! called.
//!
//! PowerPoint gives both an id that it keeps. Where there is none, or two have
//! the same, their names tell them, then what they hold, and then the slides
//! that are on them.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Debug, Write as _};
use std::hash::Hash;

use serde_json::{Value, json};

use super::values::Names;
use super::{Pairs, Property, hash};
use crate::model::{LayoutDef, MasterDef, Presentation, Shape};
use crate::node::Hash as Hash64;

/// The pairs so far, and what is left on each side.
pub(super) struct Matching {
    pub pairs: Pairs,
    pub paired: [Vec<bool>; 2],
}

impl Matching {
    pub(super) fn new(len: [usize; 2]) -> Self {
        Self { pairs: Vec::new(), paired: len.map(|len| vec![false; len]) }
    }

    pub(super) fn free(&self, side: usize) -> Vec<usize> {
        (0..self.paired[side].len()).filter(|&i| !self.paired[side][i]).collect()
    }

    pub(super) fn take(&mut self, pairs: impl IntoIterator<Item = (usize, usize)>) {
        for (i, j) in pairs {
            if !self.paired[0][i] && !self.paired[1][j] {
                (self.paired[0][i], self.paired[1][j]) = (true, true);
                self.pairs.push((i, j));
            }
        }
    }

    /// Pairs what is left by a key: the k-th that has it with the k-th, or
    /// only where one on each side has it.
    fn take_by<K: Eq + Hash>(&mut self, only_one: bool, key: impl Fn(usize, usize) -> Option<K>) {
        let at = [0, 1].map(|side| {
            let mut at: HashMap<K, Vec<usize>> = HashMap::new();
            for i in self.free(side) {
                if let Some(key) = key(side, i) {
                    at.entry(key).or_default().push(i);
                }
            }
            at
        });
        for (key, here) in &at[0] {
            if let Some(there) = at[1].get(key)
                && !(only_one && here.len().max(there.len()) > 1)
            {
                self.take(here.iter().copied().zip(there.iter().copied()));
            }
        }
    }
}

/// Of pairs met so many times over, those that met the most, each the one
/// first choice of the other, with how often.
pub(super) fn first_choices(met: impl Iterator<Item = (usize, usize)>) -> Vec<((usize, usize), usize)> {
    let mut times: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    met.for_each(|pair| *times.entry(pair).or_default() += 1);
    // The most often each met one, and how many it met as often.
    let mut best: [HashMap<usize, (usize, usize)>; 2] = [HashMap::new(), HashMap::new()];
    for (&(i, j), &n) in &times {
        for (best, k) in best.iter_mut().zip([i, j]) {
            let best = best.entry(k).or_default();
            match n.cmp(&best.0) {
                Ordering::Greater => *best = (n, 1),
                Ordering::Equal => best.1 += 1,
                Ordering::Less => {}
            }
        }
    }
    times.into_iter().filter(|((i, j), n)| best[0][i] == (*n, 1) && best[1][j] == (*n, 1)).collect()
}

/// What to call each of these: its name, and which of that name it is where a
/// deck has more than one.
fn called(names: &[&str]) -> Vec<String> {
    let mut of_name: HashMap<&str, (usize, usize)> = HashMap::new();
    for &name in names {
        of_name.entry(name).or_default().1 += 1;
    }
    let mut out = Vec::with_capacity(names.len());
    for &name in names {
        let (k, all) = of_name.entry(name).or_default();
        *k += 1;
        out.push(if *all == 1 && !name.is_empty() { name.to_owned() } else { format!("{name}#{k}") });
    }
    out
}

/// A master's name is its theme's, as in PowerPoint.
fn master_name(master: &MasterDef) -> &str {
    let theme = master.theme.as_ref().and_then(|theme| theme.name.as_deref());
    theme.or(master.name.as_deref()).unwrap_or_default()
}

/// A hash of all that this holds.
fn print(what: &impl Debug) -> u64 {
    let mut hash = Hash64::new();
    let _ = write!(hash, "{what:?}");
    hash.finish()
}

/// The placeholders of a layout, sorted.
fn placeholders(layout: &LayoutDef) -> Vec<Option<String>> {
    let shapes = layout.shapes.iter().flat_map(Shape::walk);
    let mut out: Vec<_> = shapes.filter(|s| s.placeholder.is_some()).map(super::placeholder_key).collect();
    out.sort_unstable();
    out
}

pub(super) struct Templates {
    /// Indices into [`crate::model::Template::masters`], in base order.
    pub masters: Pairs,
    /// Into [`crate::model::Template::layouts`]. Only those of paired masters
    /// pair, and those of none.
    pub layouts: Pairs,
    /// What each is called, by side. A layout's name is one of its master's.
    pub master_names: [Vec<String>; 2],
    pub layout_names: [Vec<String>; 2],
    /// The layout that each slide is on, by side.
    on: [Vec<Option<usize>>; 2],
}

impl Templates {
    /// Pairs by what each has, and with the pairs of slides by those too.
    pub(super) fn new(decks: [&Presentation; 2], slides: &[(usize, usize)]) -> Self {
        let on = decks.map(|deck| {
            let layouts = &deck.template.layouts;
            let at: HashMap<&str, usize> = layouts.iter().enumerate().map(|(l, x)| (&*x.part, l)).collect();
            deck.slides.iter().map(|s| at.get(s.layout_part.as_deref()?).copied()).collect::<Vec<_>>()
        });
        let layouts = decks.map(|deck| &deck.template.layouts);
        let masters = decks.map(|deck| &deck.template.masters);
        let met = || slides.iter().filter_map(|&(i, j)| Some((on[0][i]?, on[1][j]?)));

        let mut m = Matching::new(masters.map(Vec::len));
        let name = |side: usize, i: usize| Some(master_name(&masters[side][i])).filter(|name| !name.is_empty());
        let own = decks.map(|deck| {
            let mut own: Vec<Vec<&str>> = vec![Vec::new(); deck.template.masters.len()];
            for layout in &deck.template.layouts {
                if let Some(master) = layout.master {
                    own[master].push(layout.name.as_deref().unwrap_or_default());
                }
            }
            own
        });
        m.take_by(true, |side, i| masters[side][i].creation_id.as_deref());
        m.take_by(true, name);
        m.take_by(true, |side, i| Some(&own[side][i]).filter(|own| !own.is_empty()));
        // A slide can have gone from one of two of a name to the other. So what
        // these hold comes before what is on them.
        let holds = |side: usize, i: usize| {
            let master = &masters[side][i];
            print(&(&master.shapes, &master.title_style, &master.body_style, &master.other_style, &master.theme))
        };
        m.take_by(true, |side, i| Some((name(side, i)?, holds(side, i))));
        let of = |(x, y): (usize, usize)| Some((layouts[0][x].master?, layouts[1][y].master?));
        let used = first_choices(met().filter_map(of).filter(|&(i, j)| !m.paired[0][i] && !m.paired[1][j]));
        m.take(used.into_iter().map(|(pair, _)| pair));
        m.take_by(false, |side, i| Some((name(side, i), &own[side][i])));
        m.take_by(false, |side, i| Some(master_name(&masters[side][i])));
        let mut master_pairs = m.pairs;
        master_pairs.sort_unstable();

        let to: [HashMap<usize, usize>; 2] =
            [master_pairs.iter().map(|&(i, _)| (i, i)).collect(), master_pairs.iter().map(|&(i, j)| (j, i)).collect()];
        // The master of a layout, by its index in the base. One that no master
        // lists is among its like.
        let under = |side: usize, l: usize| match layouts[side][l].master {
            Some(master) => to[side].get(&master).map(|&i| Some(i)),
            None => Some(None),
        };
        let mut m = Matching::new(layouts.map(Vec::len));
        m.take_by(true, |side, l| Some((under(side, l)?, layouts[side][l].creation_id.as_deref()?)));
        m.take_by(true, |side, l| Some((under(side, l)?, layouts[side][l].name.as_deref()?)));
        // Renamed, or one of two of a name.
        let holds = |side: usize, l: usize| {
            let layout = &layouts[side][l];
            (!layout.shapes.is_empty()).then(|| print(&layout.shapes))
        };
        m.take_by(true, |side, l| Some((under(side, l)?, layouts[side][l].name.as_deref()?, holds(side, l)?)));
        m.take_by(true, |side, l| Some((under(side, l)?, holds(side, l)?)));
        // A slide can also have gone from one layout to another, so these have
        // to be alike.
        let alike = |&(x, y): &(usize, usize)| {
            !m.paired[0][x]
                && !m.paired[1][y]
                && under(0, x).is_some_and(|master| under(1, y) == Some(master))
                && placeholders(&layouts[0][x]) == placeholders(&layouts[1][y])
        };
        let used = first_choices(met().filter(alike));
        m.take(used.into_iter().map(|(pair, _)| pair));
        m.take_by(false, |side, l| Some((under(side, l)?, layouts[side][l].name.as_deref())));
        let mut layout_pairs = m.pairs;
        layout_pairs.sort_unstable();

        let master_names = masters.map(|masters| called(&masters.iter().map(master_name).collect::<Vec<_>>()));
        let layout_names = layouts.map(|layouts| {
            let mut names = vec![String::new(); layouts.len()];
            let mut of: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
            layouts.iter().enumerate().for_each(|(l, x)| of.entry(x.master).or_default().push(l));
            for of in of.into_values() {
                let own: Vec<&str> = of.iter().map(|&l| layouts[l].name.as_deref().unwrap_or_default()).collect();
                of.into_iter().zip(called(&own)).for_each(|(l, name)| names[l] = name);
            }
            names
        });
        Self { masters: master_pairs, layouts: layout_pairs, master_names, layout_names, on }
    }

    /// A number for the layout of each slide, by side, the same for layouts
    /// that are one or have one name.
    pub(super) fn of_slides(&self, decks: [&Presentation; 2]) -> [Vec<u64>; 2] {
        let mut names = decks.map(|deck| {
            let names = deck.template.layouts.iter().map(|layout| layout.name.as_deref().unwrap_or_default());
            names.collect::<Vec<_>>()
        });
        for &(x, y) in &self.layouts {
            let name = names[0][x].min(names[1][y]);
            (names[0][x], names[1][y]) = (name, name);
        }
        [0, 1].map(|side| self.on[side].iter().map(|l| l.map_or(0, |l| hash(names[side][l]))).collect())
    }

    /// Whether two slides are on one layout.
    pub(super) fn same_layout(&self, i: usize, j: usize) -> bool {
        match (self.on[0][i], self.on[1][j]) {
            (Some(x), Some(y)) => self.layouts.binary_search(&(x, y)).is_ok(),
            (x, y) => x == y,
        }
    }

    /// The layouts of two slides that are not on one: their names, or else
    /// their masters' too, or else which of the master's layouts they are.
    pub(super) fn layout_property(&self, decks: [&Presentation; 2], i: usize, j: usize) -> Option<Property> {
        let at = [self.on[0][i], self.on[1][j]];
        Names::told_apart("layout".into(), |side, detail| {
            let Some(l) = at[side] else { return Value::Null };
            let layouts = &decks[side].template.layouts;
            let layout = &layouts[l];
            let master = layout.master.map_or("-", |master| &self.master_names[side][master]);
            match detail {
                0 => json!(layout.name),
                1 => json!(format!("{master} / {}", self.layout_names[side][l])),
                _ => {
                    let place = layouts[..=l].iter().filter(|other| other.master == layout.master).count();
                    let id = layout.creation_id.as_ref().map_or_else(String::new, |id| format!(", id {id}"));
                    json!(format!("{master} / {} (layout {place}{id})", self.layout_names[side][l]))
                }
            }
        })
    }
}

/// Both lists, where what is in both stands in another order. The pairs are in
/// the order of the first.
pub(super) fn order_property(
    name: &'static str,
    pairs: &[(usize, usize)],
    shown: &[Vec<(&str, Option<&str>)>; 2],
) -> Option<Property> {
    if pairs.is_sorted_by_key(|pair| pair.1) {
        return None;
    }
    Names::told_apart(name.into(), |side, detail| {
        let one = |(name, id): &(&str, Option<&str>)| match id {
            Some(id) if detail > 0 => format!("{name} (id {id})"),
            _ => (*name).to_owned(),
        };
        json!(shown[side].iter().map(one).collect::<Vec<_>>())
    })
}
