//! The winding law of a V-Carve source (#9200). The rules of #9097 and #9170
//! find an engraving by the faces that look up. A floor whose facets are
//! wound inwards looks down, so it is not found, and the carve cuts the
//! finished land. So a body that the carve reaches must tell its outside:
//! closed, and wound outwards. Each other body is refused by name.
//!
//! The law comes after the other rules: where they see the engraving, their
//! words say more.
//!
//! Each solid of a STEP file is read alone, as the section reads it (#917):
//! two solids that meet at one edge are two closed bodies, not one with a
//! fault. The floor of an engraving is in the same solid as its walls, so
//! that reading does not hide it.
//!
//! The shell of a closed hollow space is wound inwards by right. Under Bottom
//! the carve does not reach it, so it is not judged. Over Bottom the carve
//! goes into it, so it is refused as an inward shell.
//!
//! Two things look like a fault and are none:
//!
//! - **A gap that no cutter sees.** The gaps are closed first
//!   (`pick::winding::healed`), and the winding is read again. An inward floor
//!   that is cut loose then reads as wound both ways.
//! - **A loose fragment with no volume** beside a closed body. It has no
//!   outside. It is read as a floor from its two sides: one that the rule of
//!   the flat floor then finds is refused.
//!
//! A body that the carve does not reach can still be the floor of a letter
//! that goes through the part over it. When such a body does not tell its
//! outside, its faces are turned to look up and given to the rules of the flat
//! floor and of the closed hole, together with the faces of the model: two
//! bodies can close one hole. So they find what they find under a body that is
//! wound the right way.
//!
//! Provenance: our own glue over `pick::winding` (its head names its
//! sources). No vendor material consulted.

use std::collections::HashSet;
use std::ops::Range;

use flecs_ecs::prelude::World;

use super::super::material::{material_of, section};
use super::super::{GenError, OpParams, SrcRef, fold_height};
use super::stock::over;
use crate::cl::TiltedFrame;
use crate::geo2d::Region;
use crate::geometry::{Point3, Triangle};
use crate::pick::winding::{BodyWinding, Healed, healed, verdict_for, winding_of};
use crate::{machining2d, mesh_solids};

/// The gaps that are closed before a body is refused, mm: first the seam of
/// an import, then half of the least floor depth that `carving_shape` reads.
/// A wider gap is refused: an accepted limit, #9263.
const GAPS: [f64; 2] = [1e-4, 0.005];

/// The rule for the source itself, a whole model or a stock. The region is
/// built after this, so a source that has no section, or is no carving shape,
/// is refused here with the words of that rule.
///
/// # Errors
/// As [`tells_outside`], and those of `machining2d::carving_shape`.
pub(super) fn source_tells_outside(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
) -> Result<(), GenError> {
    let OpParams::VCarve { bottom_z, .. } = params else { return Ok(()) };
    // The generator refuses a source that it cannot read.
    let Ok(m) = material_of(world, setup, src) else { return Ok(()) };
    let facets = match frame {
        Some(f) => f.local_facets(&m.facets),
        None => m.facets,
    };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let bottom = fold_height(world, setup, Some(src), frame, *bottom_z).map(|b| b - oz);
    let z = top - oz;
    let shape = |read: &[Triangle]| machining2d::carving_shape(read, &section(&facets, &m.bodies, z)?, z);
    let reached = |t: &Triangle| over(t, bottom) && t.a.z.min(t.b.z).min(t.c.z) < z;
    tells_outside(&facets, &m.bodies, reached, |floors| shape(floors).is_err())
        .or_else(|why| shape(&facets).and(Err(why)))
}

/// The rule for a part in the stock with the section `land` at `z`.
///
/// # Errors
/// As [`tells_outside`].
pub(super) fn part_tells_outside(
    facets: &[Triangle],
    bodies: &[Range<usize>],
    bottom: Option<f64>,
    land: &Region,
    z: f64,
) -> Result<(), GenError> {
    let hides = |floors: &[Triangle]| machining2d::carving_shape(floors, land, z).is_err();
    tells_outside(facets, bodies, |t| over(t, bottom), hides)
}

/// Refuses `facets` when a body with a facet that `reached` accepts does not
/// tell its outside. `solids` are the ranges of the facets that are a solid
/// each; ranges that do not tile the facets are not used. `hides` says
/// whether these faces, which look up, show that the carve cuts a finished
/// face.
///
/// # Errors
/// [`GenError::Invalid`] with what is wrong with the body, and the ways out.
fn tells_outside(
    facets: &[Triangle],
    solids: &[Range<usize>],
    reached: impl Fn(&Triangle) -> bool,
    hides: impl Fn(&[Triangle]) -> bool,
) -> Result<(), GenError> {
    let alone: Vec<&[Triangle]> = if mesh_solids::tiles(solids, facets.len()) {
        solids.iter().filter_map(|r| facets.get(r.clone())).collect()
    } else {
        vec![facets]
    };
    let judged = alone.iter().find_map(|solid| fault_of(solid, &reached, &hides));
    let Some(why) = judged.or_else(|| floor_under(&alone, &reached, &hides)) else { return Ok(()) };
    Err(GenError::Invalid(format!(
        "V-Carve finds an engraving in a model by the side of each facet that is outside, and the model has a body {why}, so an engraving in it can be missed and its finished top face cut - repair the mesh or export the model again, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters, with a closed mesh, as the source"
    )))
}

/// What is wrong with the worst reached body of `solid`; None when no body
/// is reached, or each one tells its outside.
fn fault_of(
    solid: &[Triangle],
    reached: impl Fn(&Triangle) -> bool,
    hides: impl Fn(&[Triangle]) -> bool,
) -> Option<&'static str> {
    let which: Vec<u32> = (0u32..).zip(solid).filter(|(_, t)| reached(t)).map(|(i, _)| i).collect();
    if which.is_empty() {
        return None;
    }
    let mut verdict = judge(solid, &which, &hides);
    for gap in GAPS {
        // A closed body tells its fault: no gap hides a side.
        if matches!(verdict, Some(BodyWinding::Outward | BodyWinding::Mixed)) {
            break;
        }
        let whole = healed(solid, gap);
        let which: Vec<u32> =
            (0u32..).zip(&whole.of).filter(|(_, of)| which.binary_search(of).is_ok()).map(|(i, _)| i).collect();
        verdict = judge(&whole.facets, &which, &hides);
    }
    fault(verdict)
}

/// What is wrong with a body that the carve does not reach, and that is the
/// floor of a letter over it. None when no such body is a floor, or when the
/// closed gaps show its outside: then the other rules read it.
fn floor_under(
    solids: &[&[Triangle]],
    reached: impl Fn(&Triangle) -> bool,
    hides: impl Fn(&[Triangle]) -> bool,
) -> Option<&'static str> {
    // The mesh as it is says which bodies are reached: a closed gap can join
    // one of these to a body over it.
    let under: Vec<Vec<bool>> = solids.iter().map(|solid| unreached(solid, &reached)).collect();
    let mut worst = None;
    for gap in [None, Some(GAPS[0]), Some(GAPS[1])] {
        worst = None;
        let mut floors = Vec::new();
        for (solid, under) in solids.iter().zip(&under) {
            if !under.contains(&true) {
                continue;
            }
            let whole = match gap {
                Some(gap) => healed(solid, gap),
                None => Healed { facets: solid.to_vec(), of: (0u32..).zip(*solid).map(|(i, _)| i).collect() },
            };
            let read = winding_of(&whole.facets);
            for ((t, of), b) in whole.facets.iter().zip(&whole.of).zip(&read.facet_body) {
                let v = b.and_then(|b| read.bodies.get(b as usize)).copied();
                if under.get(*of as usize) == Some(&true) && v.is_some_and(|v| v != BodyWinding::Outward) {
                    floors.push(upward(*t));
                    worst = worst.or(v);
                }
            }
        }
        if floors.is_empty() {
            return None;
        }
        // A body that tells its outside can close the other part of the hole.
        floors.extend(solids.iter().flat_map(|solid| solid.iter().copied()));
        if !hides(&floors) {
            return None;
        }
    }
    match worst {
        // The words on a hollow space are for one that the carve goes into.
        Some(BodyWinding::InsideOut) => Some("that is wound inside-out"),
        v => fault(v),
    }
}

/// For each facet: whether its body does not tell its outside, and has no
/// facet that `reached` accepts.
fn unreached(solid: &[Triangle], reached: impl Fn(&Triangle) -> bool) -> Vec<bool> {
    let read = winding_of(solid);
    let mut under: Vec<bool> = read.bodies.iter().map(|v| *v != BodyWinding::Outward).collect();
    for (t, b) in solid.iter().zip(&read.facet_body) {
        if let Some(u) = b.and_then(|b| under.get_mut(b as usize)) {
            *u = *u && !reached(t);
        }
    }
    read.facet_body.iter().map(|b| b.is_some_and(|b| under.get(b as usize) == Some(&true))).collect()
}

/// The worst verdict over the bodies of the facets `which`. A harmless loose
/// fragment reads as [`BodyWinding::Outward`].
fn judge(tris: &[Triangle], which: &[u32], hides: impl Fn(&[Triangle]) -> bool) -> Option<BodyWinding> {
    let read = winding_of(tris);
    let loose = |v: &BodyWinding| matches!(v, BodyWinding::Open | BodyWinding::Flat);
    let worst = verdict_for(&read, which);
    if !worst.as_ref().is_some_and(loose) || !read.bodies.contains(&BodyWinding::Outward) {
        return worst;
    }
    let mut shells: Vec<Vec<Triangle>> = vec![Vec::new(); read.bodies.len()];
    for (t, b) in tris.iter().zip(&read.facet_body) {
        if let Some(shell) = b.and_then(|b| shells.get_mut(b as usize)) {
            shell.push(*t);
        }
    }
    let asked: HashSet<u32> =
        which.iter().filter_map(|i| read.facet_body.get(*i as usize).copied().flatten()).collect();
    let mut floors = Vec::new();
    for ((b, shell), v) in (0u32..).zip(&shells).zip(&read.bodies) {
        if loose(v) && asked.contains(&b) {
            // One that is not in one plane can be a solid with a hole.
            let Some(own) = floors_of(shell) else { return worst };
            floors.extend(own);
        }
    }
    Some(if !floors.is_empty() && hides(&floors) { BodyWinding::Open } else { BodyWinding::Outward })
}

/// The facets of a body in one plane, each laid flat at its lowest corner and
/// turned to look up. None for a body that is not in one plane: it can be a
/// solid with a hole in its shell.
fn floors_of(body: &[Triangle]) -> Option<Vec<Triangle>> {
    let widest = body.iter().max_by(|a, b| normal(a).dot(normal(a)).total_cmp(&normal(b).dot(normal(b))))?;
    let (n, o) = (normal(widest), widest.a);
    let len = n.dot(n).sqrt();
    let flat = |p: Point3| (p - o).dot(n).abs() <= GAPS[1] * len;
    if !body.iter().all(|t| [t.a, t.b, t.c].into_iter().all(flat)) {
        return None;
    }
    let lay = |t: &Triangle| {
        let z = t.a.z.min(t.b.z).min(t.c.z);
        let [a, b, c] = [t.a, t.b, t.c].map(|p| Point3::new(p.x, p.y, z));
        upward(Triangle::new(a, b, c))
    };
    Some(body.iter().map(lay).collect())
}

fn normal(t: &Triangle) -> Point3 {
    (t.b - t.a).cross(t.c - t.a)
}

/// `t`, turned over when it looks down.
fn upward(t: Triangle) -> Triangle {
    if normal(&t).z < 0.0 { Triangle::new(t.a, t.c, t.b) } else { t }
}

/// What is wrong with a body of this winding; None when it tells its outside.
fn fault(v: Option<BodyWinding>) -> Option<&'static str> {
    Some(match v {
        Some(BodyWinding::Outward) => return None,
        Some(BodyWinding::Mixed) => "with facets that are wound both ways",
        Some(BodyWinding::InsideOut) => "that is wound inside-out (a closed hollow space over Bottom of Part Z reads so too: set Bottom above it)",
        Some(BodyWinding::Open) => "with an open shell",
        Some(BodyWinding::NonManifold) => "with an edge that more than two facets share",
        Some(BodyWinding::Flat) => "with no volume",
        None => "with no readable facet",
    })
}
