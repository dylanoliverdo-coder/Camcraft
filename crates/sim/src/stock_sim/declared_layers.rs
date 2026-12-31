//! #9199: the declared material that lies between two layers of the uncut carried stock - our own design notes (the solid layers of a vertical line through a closed mesh), no vendor material consulted.
//!
//! An open channel of a carried model is a hollow after a side-on turn: a leg
//! stands over it and a leg under it. The highest and the lowest surface of
//! such a column are those of the full block, so a rule that reads only these
//! two does not see the declared material in the hollow.
//!
//! - **Each crossing of a column is read.** From the top down, a surface that
//!   faces up opens a layer and one that faces down closes it. A point on a rim
//!   can meet two surfaces of one side: the layer then takes the two in, and
//!   the neighbours of the column answer for the other side of that rim.
//! - **A convex stock has one layer.** Nothing is read for it.
//! - **Each body of the declared stock is read alone** (#9245, #9293). In one list,
//!   the surfaces of bodies that overlap give a hollow that is not there, and the
//!   material in it is missed. The caller gives the bodies, each of them closed, or
//!   the outer box of a stock that is not surely closed. Where the surfaces of a body
//!   do not go in and out in turn, all from its highest to its lowest surface is
//!   material: that is the strict side.
//! - **No column reads less than the one list does.** The surfaces of the whole
//!   declared stock are read as one list also, as those of the carried stock are,
//!   and each column keeps the higher one of the two readings.

use super::declared_gaps::{UNDER, crossings};
use crate::geometry::{Point3, Triangle};

/// The most facets that [`is_convex`] compares, each with all the points.
const CONVEX_FACETS: usize = 1000;

/// The top of the highest declared material that no layer of `carried` holds,
/// for each point (`xs[i]`, `ys[j]`), row by row; `-inf` for none. `bodies` are the
/// closed bodies of `declared`. `None` where `carried` has one layer only: the
/// highest and the lowest surface of `declared` then say all.
pub(super) fn uncovered_tops(
    declared: &[Triangle],
    bodies: &[Vec<Triangle>],
    carried: &[Triangle],
    xs: &[f64],
    ys: &[f64],
) -> Option<Vec<f64>> {
    let mut out = vec![f64::NEG_INFINITY; xs.len() * ys.len()];
    if is_same(declared, carried) {
        return Some(out);
    }
    if is_convex(carried) {
        return None;
    }
    let have = layers(carried, xs, ys);
    let mut cover = |want: &[Layer]| {
        let mut c = 0;
        for column in want.chunk_by(|a, b| a.0 == b.0) {
            let Some(k) = column.first().map(|l| l.0) else { continue };
            c += have[c..].partition_point(|l| l.0 < k);
            let held = &have[c..c + have[c..].partition_point(|l| l.0 == k)];
            if let Some(top) = column.iter().find_map(|l| past(l.1, l.2, held)) {
                out[k] = out[k].max(top);
            }
        }
    };
    for body in bodies {
        cover(&body_layers(body, xs, ys));
    }
    cover(&layers(declared, xs, ys));
    Some(out)
}

/// The surfaces of one column, highest first, with the facets on the two sides
/// of an edge as one surface.
fn turns(column: &[Surface]) -> Vec<Surface> {
    let mut turns = column.to_vec();
    turns.dedup_by(|b, a| a.2 == b.2 && a.1 - b.1 <= UNDER);
    turns
}

/// Are the two the same facets, one by one?
pub(super) fn is_same(a: &[Triangle], b: &[Triangle]) -> bool {
    let near = |p: Point3, q: Point3| sub(p, q).iter().all(|d| d.abs() <= UNDER);
    a.len() == b.len() && a.iter().zip(b).all(|(f, g)| near(f.a, g.a) && near(f.b, g.b) && near(f.c, g.c))
}

/// The solid layers of one closed body of a declared stock, by column, and the
/// highest first. A column that does not go in and out in turn is one layer.
fn body_layers(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    let met = surfaces(facets, xs, ys);
    let mut out: Vec<Layer> = Vec::new();
    for column in met.chunk_by(|a, b| a.0 == b.0) {
        if let Some(layers) = in_turn(column) {
            out.extend(layers);
        } else if let (Some(top), Some(bottom)) = (column.first(), column.last()) {
            out.push((top.0, top.1, bottom.1));
        }
    }
    out
}

/// The layers of one column of a closed body; `None` where its surfaces do not go in and out in turn.
fn in_turn(column: &[Surface]) -> Option<Vec<Layer>> {
    let turns = turns(column);
    let ok = turns.len().is_multiple_of(2) && turns.iter().enumerate().all(|(i, t)| t.2 == (i % 2 == 0));
    ok.then(|| turns.as_chunks::<2>().0.iter().map(|[top, bottom]| (top.0, top.1, bottom.1)).collect())
}

/// The layers that are surely solid, by column and the highest first, for a proof that needs material (#9331): the strict side is
/// here to read less. Each of the closed `bodies` is read with its own winding. A height counts where one body alone has it: a body
/// in another one can be the skin of a cavity, and its winding does not tell. A column that a body does not go in and out of in turn
/// has no layer.
pub(super) fn sure_layers(bodies: &[Vec<Triangle>], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    let mut unknown = vec![false; xs.len() * ys.len()];
    // A column, a height, and if a layer opens there, seen from the top down.
    let mut ends: Vec<Surface> = Vec::new();
    for body in bodies {
        for column in surfaces(body, xs, ys).chunk_by(|a, b| a.0 == b.0) {
            match in_turn(column) {
                Some(layers) => ends.extend(layers.iter().flat_map(|l| [(l.0, l.1, true), (l.0, l.2, false)])),
                None => column.iter().for_each(|s| unknown[s.0] = true),
            }
        }
    }
    ends.retain(|e| !unknown[e.0]);
    // At one height, a layer closes before the next one opens.
    ends.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let mut out: Vec<Layer> = Vec::new();
    for column in ends.chunk_by(|a, b| a.0 == b.0) {
        let mut deep = 0_usize;
        for pair in column.windows(2) {
            deep = if pair[0].2 { deep + 1 } else { deep.saturating_sub(1) };
            let (k, top, bottom) = (pair[0].0, pair[0].1, pair[1].1);
            if deep != 1 || top <= bottom {
                continue;
            }
            match out.last_mut().filter(|l| l.0 == k && l.2 - top <= UNDER) {
                // Two bodies that stand on each other.
                Some(over) => over.2 = bottom,
                None => out.push((k, top, bottom)),
            }
        }
    }
    out
}

/// The top of the highest part of the layer from `top` down to `bottom` that is
/// in no layer of `held`, highest first.
fn past(mut top: f64, bottom: f64, held: &[Layer]) -> Option<f64> {
    for (_, t, b) in held {
        if top - t.max(bottom) > UNDER {
            return Some(top);
        }
        top = top.min(*b);
    }
    (top - bottom > UNDER).then_some(top)
}

/// A column, and the top and the bottom of one solid layer in it.
pub(super) type Layer = (usize, f64, f64);

/// A column, the Z of one surface in it, and if that surface faces up.
type Surface = (usize, f64, bool);

/// The surfaces of the closed mesh `facets` in each column, the highest first.
fn surfaces(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Surface> {
    // The facets of a mesh that is inside out face the other way.
    let origin = Point3::new(0.0, 0.0, 0.0);
    let volume: f64 = facets.iter().map(|f| dot(cross(sub(f.a, origin), sub(f.b, origin)), sub(f.c, origin))).sum();
    let outward = volume >= 0.0;
    let mut met: Vec<Surface> = Vec::new();
    crossings(facets, xs, ys, |k, z, up| met.push((k, z, up == outward)));
    // At one height, a layer closes before the next one opens.
    met.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    met
}

/// The solid layers of `facets` with all their surfaces in one list, by column,
/// and the highest first.
pub(super) fn layers(facets: &[Triangle], xs: &[f64], ys: &[f64]) -> Vec<Layer> {
    let mut out: Vec<Layer> = Vec::new();
    let mut open: Option<(usize, f64)> = None;
    for (k, z, up) in surfaces(facets, xs, ys) {
        match open {
            // A layer without an underside is no layer.
            _ if up && open.is_none_or(|(at, _)| at != k) => open = Some((k, z)),
            Some((at, top)) if !up && at == k => {
                out.push((k, top, z));
                open = None;
            }
            // A second surface that faces down: the layer goes on to it.
            None if !up => {
                if let Some(last) = out.last_mut().filter(|l| l.0 == k) {
                    last.2 = z;
                }
            }
            _ => {}
        }
    }
    out
}

/// Is no point of `facets` over the plane of one of them? A mesh with many
/// facets reads `false`: its layers are then read, and that is right too.
fn is_convex(facets: &[Triangle]) -> bool {
    if facets.len() > CONVEX_FACETS {
        return false;
    }
    facets.iter().all(|f| {
        let n = cross(sub(f.b, f.a), sub(f.c, f.a));
        let slack = UNDER * dot(n, n).sqrt();
        let (mut over, mut under) = (false, false);
        for p in facets.iter().flat_map(|g| [g.a, g.b, g.c]) {
            let d = dot(n, sub(p, f.a));
            over |= d > slack;
            under |= d < -slack;
        }
        !(over && under)
    })
}

fn sub(p: Point3, q: Point3) -> [f64; 3] {
    [p.x - q.x, p.y - q.y, p.z - q.z]
}

fn dot(u: [f64; 3], v: [f64; 3]) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

#[cfg(test)]
#[path = "declared_layers_tests.rs"]
mod tests;
