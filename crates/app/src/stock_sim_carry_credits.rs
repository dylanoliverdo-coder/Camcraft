//! Declared-cut credits carried across setup transforms (`Entry::Carry`).
//!
//! When a program spans setups on one carried body, an earlier setup's
//! declared marks (Engrave / Trace / VCarve), edge breaks (Chamfer2D /
//! Deburr), and corner reliefs remain physically cut into that body:
//! - An upright carry (`+Z -> +Z`) keeps those cuts on the final top face.
//! - A flipped carry (`+Z -> -Z`, e.g. 180° X/Y flip) places those cuts on
//!   the final underside (`Body.floor`), which `Body::deviate_with_credits`
//!   judges in its `mirror_z` frame (`z' = -z`, restoring `+Z` as the cut
//!   direction).
//!
//! Crediting each face before merging keeps top and underside verdicts
//! independent while preserving every mark/break/relief bound.
//!
//! Provenance: our own design notes over this codebase's carried-body verdict
//! (`Body::deviate_with_credits`) and declared-cut credit rules (#303, #1595,
//! #2400). No vendor material consulted.

use super::{
    InsertBore, Overcut, Planned, TapBore, credit_breaks, credit_corner_reliefs, credit_insert_bores, credit_marks, credit_tap_bores,
    overcut,
};
use crate::cl::{ArcMove, ArcPlane, BreakFrame, EdgeBreak, EdgeBreakVolume, Move};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle, transform_point};
use crate::schema::Location;
use crate::stock_sim::{Deviation, Dexel, Mark, SimOp};
use crate::verify::CornerReliefZone;
use flecs_ecs::prelude::World;

#[derive(Clone, Copy)]
enum Mapping {
    Identity,
    Transform { loc: Location, mirror_z: bool },
}

impl Mapping {
    fn point(self, p: Point3) -> Point3 {
        match self {
            Self::Identity => p,
            Self::Transform { loc, mirror_z } => {
                let q = transform_point(p, loc.pos, loc.rot);
                if mirror_z { Point3::new(q.x, q.y, -q.z) } else { q }
            }
        }
    }

    fn dir(self, v: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Identity => v,
            Self::Transform { loc, mirror_z } => {
                let q = transform_point(Point3::new(v[0], v[1], v[2]), Point3::new(0.0, 0.0, 0.0), loc.rot);
                if mirror_z { [q.x, q.y, -q.z] } else { [q.x, q.y, q.z] }
            }
        }
    }

    fn is_mirrored(self) -> bool {
        matches!(self, Self::Transform { mirror_z: true, .. })
    }
}

fn classify(world: &World, op_setup: Option<&str>, spanned: bool, frame: &Option<String>, want_bot: bool) -> Option<Mapping> {
    let eff = crate::setup::effective(world, op_setup);
    if !spanned || eff == *frame {
        return (!want_bot).then_some(Mapping::Identity);
    }
    let (Some(from), Some(to)) = (eff.as_deref(), frame.as_deref()) else {
        return None;
    };
    let loc = crate::setup_relative::transform_between(world, from, to).ok()?;
    let z_axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, 0.0), loc.rot);
    if !want_bot && z_axis.z > 0.999 {
        Some(Mapping::Transform { loc, mirror_z: false })
    } else if want_bot && z_axis.z < -0.999 {
        Some(Mapping::Transform { loc, mirror_z: true })
    } else {
        None
    }
}

fn map_move(m: Move, map: Mapping) -> Move {
    let from = map.point(m.from);
    let to = map.point(m.to);
    let arc = m.arc.and_then(|a| {
        // Each ArcPlane's stored (u, v) center uses right-handed normal u x v:
        // Xy: +X x +Y = +Z, Xz: +X x +Z = -Y, Yz: +Y x +Z = +X.
        let (c3, orig_n) = match a.plane {
            ArcPlane::Xy => (Point3::new(a.center.x, a.center.y, m.from.z), [0.0, 0.0, 1.0]),
            ArcPlane::Xz => (Point3::new(a.center.x, m.from.y, a.center.y), [0.0, -1.0, 0.0]),
            ArcPlane::Yz => (Point3::new(m.from.x, a.center.x, a.center.y), [1.0, 0.0, 0.0]),
        };
        let c = map.point(c3);
        let n = map.dir(orig_n);
        let (plane, center, flip_n) = if n[2].abs() > 0.999 {
            (ArcPlane::Xy, Point2::new(c.x, c.y), n[2] < 0.0)
        } else if n[1].abs() > 0.999 {
            (ArcPlane::Xz, Point2::new(c.x, c.z), n[1] > 0.0)
        } else if n[0].abs() > 0.999 {
            (ArcPlane::Yz, Point2::new(c.y, c.z), n[0] < 0.0)
        } else {
            return None;
        };
        let flip_ccw = flip_n ^ map.is_mirrored();
        Some(ArcMove { center, ccw: if flip_ccw { !a.ccw } else { a.ccw }, plane })
    });
    Move { from, to, arc, ..m }
}

fn map_triangle(t: &Triangle, map: Mapping) -> Triangle {
    let (a, b, c) = (map.point(t.a), map.point(t.b), map.point(t.c));
    if map.is_mirrored() { Triangle::new(a, c, b) } else { Triangle::new(a, b, c) }
}

fn map_break(b: &EdgeBreak, map: Mapping) -> EdgeBreak {
    let edge = b.edge.iter().map(|&p| map.point(p)).collect();
    let volume = b.volume.as_ref().map(|v| EdgeBreakVolume {
        width: v.width,
        frames: v
            .frames
            .iter()
            .map(|f| BreakFrame { outward: map.dir(f.outward), across: map.dir(f.across) })
            .collect(),
        profile: v.profile,
    });
    EdgeBreak { edge, depth: b.depth, slope: b.slope, volume }
}

fn map_relief(r: CornerReliefZone, map: Mapping) -> CornerReliefZone {
    let c0 = map.point(Point3::new(r.corner.x, r.corner.y, r.z_bottom));
    let c1 = map.point(Point3::new(r.corner.x, r.corner.y, r.z_top));
    let s = map.point(Point3::new(r.start.x, r.start.y, r.z_bottom));
    let e = map.point(Point3::new(r.end.x, r.end.y, r.z_bottom));
    CornerReliefZone {
        corner: Point2::new(c0.x, c0.y),
        start: Point2::new(s.x, s.y),
        end: Point2::new(e.x, e.y),
        radius: r.radius,
        z_bottom: c0.z.min(c1.z),
        z_top: c0.z.max(c1.z),
    }
}

#[path = "stock_sim_insert_reach.rs"]
mod insert_reach;
pub(super) use insert_reach::{planned_inserts, reach_through_bores};

/// A declared wire-insert bore as the judged face reads it, or `None`: the
/// top as it stands, the underside mirrored (`z' = -z`). A bore cut in an
/// earlier setup is carried through `transform_between`; a bore rotated
/// across the judged frame's Z keeps the model verdict.
///
/// A through bore opens in both faces, so each face reads it from its own
/// side. A blind bore credits its entry face only, never the opposite face (#9908).
fn insert_on_face(
    scope: &CreditScope<'_>,
    setup: Option<&str>,
    want_bot: bool,
    b: &InsertBore,
    through: bool,
) -> Option<InsertBore> {
    if !b.is_sane() {
        return None;
    }
    let eff = crate::setup::effective(scope.world, setup);
    let loc = if !scope.spanned || eff == *scope.frame {
        if want_bot && !scope.spanned {
            return None;
        }
        None
    } else {
        let (from, to) = (eff.as_deref()?, scope.frame.as_deref()?);
        Some(crate::setup_relative::transform_between(scope.world, from, to).ok()?)
    };
    let read = |z: f64| {
        let q = Point3::new(b.x, b.y, z);
        loc.map_or(q, |l| transform_point(q, l.pos, l.rot))
    };
    let (mouth, deep) = (read(b.top), read(b.floor));
    let length = (b.top - b.floor).abs();
    if !(length.is_finite() && length > 0.0)
        || ![mouth.x, mouth.y, mouth.z, deep.x, deep.y, deep.z].iter().all(|v| v.is_finite())
        || (mouth.x - deep.x).hypot(mouth.y - deep.y) > 1e-6 * length.max(1.0)
    {
        return None;
    }
    let enters_this_face = if want_bot { mouth.z < deep.z } else { mouth.z > deep.z };
    if !enters_this_face && !through {
        return None;
    }
    let (high, low) = (mouth.z.max(deep.z), mouth.z.min(deep.z));
    let (top, floor) = if want_bot { (-low, -high) } else { (high, low) };
    Some(InsertBore { x: mouth.x, y: mouth.y, top, floor, ..*b })
}

/// #9909: the bore's axis and tip in the face's frame. The mirror of the
/// underside gives the cut direction back, so the tip stays the lowest end.
fn map_tap(b: TapBore, map: Mapping) -> TapBore {
    let tip = map.point(Point3::new(b.x, b.y, b.tip));
    TapBore { x: tip.x, y: tip.y, tip: tip.z, wall: b.wall.raised(tip.z - b.tip), ..b }
}

struct OwnedMark {
    moves: Vec<Move>,
    radius: f64,
    ball: bool,
    cone: Option<f64>,
    corner: Option<f64>,
    budget: f64,
    target: Option<Vec<Triangle>>,
}

/// Shared context for crediting declared cuts on one carried block's faces.
pub(super) struct CreditScope<'a> {
    pub world: &'a World,
    pub ops: &'a [Planned],
    pub spanned: bool,
    pub frame: &'a Option<String>,
    pub tol: f64,
}

/// Apply all declared breaks, marks, and corner reliefs that belong on the
/// top (`want_bot = false`) or mirrored underside (`want_bot = true`) face
/// of the current carried block.
pub(super) fn credit_face(
    scope: &CreditScope<'_>,
    want_bot: bool,
    dev: &mut Deviation,
    dex: &Dexel,
    facets: &[Triangle],
    credited: &mut super::bores::Credits,
) {
    let (world, ops, spanned, frame, tol) = (scope.world, scope.ops, scope.spanned, scope.frame, scope.tol);
    let mut breaks = Vec::new();
    let mut owned_marks = Vec::new();
    let mut reliefs = Vec::new();
    let mut inserts: Vec<InsertBore> = Vec::new();
    let mut taps: Vec<TapBore> = Vec::new();

    for p in ops {
        // #7297, #9908: a declared wire-insert prep bore, on each face it opens in.
        inserts.extend(
            p.insert_bores
                .iter()
                .filter_map(|(b, exit_z)| insert_on_face(scope, p.setup.as_deref(), want_bot, b, exit_z.is_some())),
        );
        let Some(map) = classify(world, p.setup.as_deref(), spanned, frame, want_bot) else {
            continue;
        };

        if !p.breaks.is_empty() {
            let mapped: Vec<EdgeBreak> = match map {
                Mapping::Identity => p.breaks.clone(),
                _ => p.breaks.iter().map(|b| map_break(b, map)).collect(),
            };
            if !p.walled {
                breaks.extend(mapped);
            } else if p.auto_edges && camcraft_sim::stock_sim::models_a_bevel(facets, tol, &mapped) {
                tracing::warn!(
                    op = %p.name,
                    dropped = mapped.len(),
                    "2D Chamfer with no picks on a model with modelled chamfers - credit dropped, the ride is judged against the model (#2596)"
                );
            } else {
                let before = mapped.len();
                let kept = camcraft_sim::stock_sim::on_walls(facets, tol, mapped);
                if kept.len() < before {
                    tracing::warn!(
                        op = %p.name,
                        dropped = before - kept.len(),
                        "2D Chamfer break lies inside the part, not on a wall - credit dropped, judged against the model (#2435)"
                    );
                }
                breaks.extend(kept);
            }
        }

        if let Some(mark) = &p.mark {
            let moves = match map {
                Mapping::Identity => p.moves.clone(),
                _ => p.moves.iter().map(|&m| map_move(m, map)).collect(),
            };
            let target = mark.target.as_ref().map(|tris| match map {
                Mapping::Identity => tris.clone(),
                _ => tris.iter().map(|t| map_triangle(t, map)).collect(),
            });
            owned_marks.push(OwnedMark {
                moves,
                radius: p.radius,
                ball: p.ball,
                cone: p.cone,
                corner: p.corner,
                budget: mark.budget,
                target,
            });
        }

        if !p.corner_reliefs.is_empty() {
            match map {
                Mapping::Identity => reliefs.extend(p.corner_reliefs.iter().copied()),
                _ => reliefs.extend(p.corner_reliefs.iter().map(|&r| map_relief(r, map))),
            }
        }

        taps.extend(p.tap_bores.iter().map(|&b| map_tap(b, map)));
    }

    if !breaks.is_empty() {
        credit_breaks(dev, dex, facets, &breaks);
    }
    if !owned_marks.is_empty() {
        let marks: Vec<Mark<'_>> = owned_marks
            .iter()
            .map(|m| Mark {
                op: SimOp { moves: &m.moves, radius: m.radius, ball: m.ball, cone: m.cone, corner: m.corner },
                budget: m.budget,
                target: m.target.as_deref(),
            })
            .collect();
        credit_marks(dev, dex, facets, &marks);
    }
    if !reliefs.is_empty() {
        credit_corner_reliefs(dev, dex, facets, &reliefs);
    }
    // #9909: before the insert bores. Each credit answers only a column that
    // still has the model's own verdict, and a tap drill goes deeper than the
    // thread whose floor an insert bore states.
    if !taps.is_empty() {
        credit_tap_bores(dev, dex, facets, &taps);
    }
    if !inserts.is_empty() {
        credit_insert_bores(dev, dex, facets, &inserts);
    }
    if scope.spanned {
        super::bores::credit_face(dev, dex, facets, credited);
    }
}

/// Judge departing stock while it still has the lattice and setup frame
/// that the cuts used. Both faces use the same path as the final verdict.
pub(super) fn snapshot(
    scope: &CreditScope<'_>,
    held: &super::held::Held,
    credited: &mut super::bores::Credits,
    measure: bool,
) -> Result<(Deviation, Overcut), String> {
    let facets = crate::setup_align::parts_facets_in(scope.world, scope.frame.as_deref());
    let mut bottom = Vec::new();
    let mut top_reach = Overcut { depth: 0.0, at: None };
    let mut bottom_reach = top_reach;
    let dev = held.verdict_snapshot(
        &facets,
        scope.tol,
        |d, dex| {
            credit_face(scope, false, d, dex, &facets, credited);
            if measure {
                top_reach = overcut(d, dex.x0, dex.y0, &facets);
            }
        },
        |d, dex, flipped| {
            credit_face(scope, true, d, dex, flipped, &mut bottom);
            if measure {
                bottom_reach = overcut(d, dex.x0, dex.y0, flipped);
                bottom_reach.at = bottom_reach.at.map(|p| Point3::new(p.x, p.y, -p.z));
            }
        },
    )?;
    credited.extend(bottom);
    let reach = if bottom_reach.depth > top_reach.depth { bottom_reach } else { top_reach };
    Ok((dev, reach))
}

#[cfg(test)]
#[path = "stock_sim_carry_credits_tests.rs"]
mod tests;
