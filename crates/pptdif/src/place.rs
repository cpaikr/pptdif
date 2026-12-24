//! Where shapes land on a slide, through the groups around them.

use crate::model::{Geometry, Shape, ShapeKind};

/// A shape as drawn: its rectangle on the slide (EMU) and rotation, once
/// every group around it has mapped its child frame onto the slide.
#[derive(Clone, Copy)]
pub(crate) struct Placed {
    pub x: f64,
    pub y: f64,
    pub cx: f64,
    pub cy: f64,
    pub degrees: f64,
}

/// A point in EMU: lengths closer than this are the same to the eye.
pub(crate) const NEAR: f64 = 12_700.0;

impl Placed {
    /// How much of the place of either is the other's too, 0 to 1. A line has
    /// no height, so each side counts as somewhat longer than it is.
    pub(crate) fn overlap(&self, other: &Self) -> f64 {
        let shared = |a: f64, la: f64, b: f64, lb: f64| ((a + la).min(b + lb) - a.max(b) + NEAR).max(0.0);
        let both = shared(self.x, self.cx, other.x, other.cx) * shared(self.y, self.cy, other.y, other.cy);
        let area = |p: &Self| (p.cx + NEAR) * (p.cy + NEAR);
        both / (area(self) + area(other) - both)
    }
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
pub(crate) fn placed(shapes: &[Shape]) -> Vec<(&Shape, Option<Placed>)> {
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
    walk(shapes, IDENTITY, &mut out);
    out
}
