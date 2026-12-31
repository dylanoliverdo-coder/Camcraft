//! The pilots and turned passes ahead of a turned-family op (#103, #159),
//! read in the meridian rather than through the column grid.
//!
//! Provenance: our own design, split out of `rest.rs` for AGENTS.md's
//! 400-line limit (#318); twist drill point geometry from machine-tool
//! handbooks. No vendor implementation inspected.

use std::collections::HashMap;

use super::ahead::{Ahead, ahead_of};
use super::copies::{MOST_MOVES, Placing, ROUNDING, V, moved, sub};
use super::credit;
use crate::cl::{Move, MoveKind};
use flecs_ecs::prelude::World;

/// A drill ahead in the setup, as the turned family's rapid law and
/// pre-drilled entry credit it (#103, #3902): its cut moves, the drill's
/// radius and the cot of its point's half-angle. A drill that states no
/// point (tip angle 0) is read as the standard 118-degree point: an
/// unstated point must not credit full radius down to the tip (review S3).
/// With explicit flat credit, `cone` is `None`. The full radius ends at
/// the bottom of the credited moves: the tip for a 180-degree drill, the
/// raised face for a piloted counterbore or a reamer with a lead.
#[derive(Debug, Clone)]
pub struct DrillAhead {
    pub radius: f64,
    pub cone: Option<f64>,
    pub moves: Vec<Move>,
}

/// A flat end mill ahead in the setup: its radius and its cut moves (#9907).
#[derive(Debug, Clone)]
pub struct MillAhead {
    pub radius: f64,
    pub moves: Vec<Move>,
}

/// The flat end mills ahead of an operation, and what each copy of a pattern folder sees of them (#9907, #9212).
pub struct MillsAhead {
    common: Vec<MillAhead>,
    copies: Vec<Vec<MillAhead>>,
}

impl MillsAhead {
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let ahead = flat_mills_in(world, name, setup);
        let copies = Placing::of(world, name).map_or_else(Vec::new, |p| mills_at_places(&p, &ahead));
        let common = if copies.is_empty() {
            ahead.into_iter().map(|a| MillAhead { radius: a.radius, moves: a.moves }).collect()
        } else {
            Vec::new()
        };
        Self { common, copies }
    }

    pub(crate) fn none() -> Self {
        Self { common: Vec::new(), copies: Vec::new() }
    }

    /// Drop all mill credits (used under a WCS yaw where moves are not transformed into `W_gen`).
    pub(crate) fn clear(&mut self) {
        self.common.clear();
        self.copies.clear();
    }

    /// The flat end mills seen at place `index` (`patterned` matches [`DrillsAhead::is_patterned`]).
    pub(crate) fn for_place(&self, index: usize, patterned: bool) -> &[MillAhead] {
        if patterned {
            self.copies.get(index).map_or(&[], Vec::as_slice)
        } else if index == 0 {
            &self.common
        } else {
            &[]
        }
    }
}

/// Every milling operation ahead of `name` in its setup that has cut with
/// a flat end mill: no ball, no corner, no cone, no form (#9907). The hole
/// cycles belong to [`drills_ahead`].
pub fn mills_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<MillAhead> {
    flat_mills_in(world, name, setup)
        .into_iter()
        .map(|a| MillAhead { radius: a.radius, moves: a.moves })
        .collect()
}

fn flat_mills_in(world: &World, name: &str, setup: Option<&str>) -> Vec<Ahead> {
    ahead_of(world, name, setup, true)
        .into_iter()
        .filter(|a| {
            a.cut
                && a.flat_mill
                && a.kind != crate::operation::OpType::Drill
                && a.kind.info().family() == crate::operation::Family::Mill
                && a.radius > 0.0
                && !a.ball
                && a.cone.is_none()
                && a.corner.is_none_or(|c| c == 0.0)
                && a.tip.is_none()
                && a.nose.is_none()
        })
        .collect()
}

/// Flat end mills as each copy of a pattern folder sees them (#9907, #9212).
/// Keeps each mill's exact radius (never widened by rounding) and drops copies
/// past [`MOST_MOVES`] so the bore check stays conservative.
fn mills_at_places(p: &Placing, mills: &[Ahead]) -> Vec<Vec<MillAhead>> {
    let work: usize = mills.iter().map(|a| a.moves.len() * p.places(a).len()).sum();
    let read = work.saturating_mul(p.own.len()) <= MOST_MOVES;
    p.own
        .iter()
        .map(|(_, c)| {
            if !read && *c != [0.0; 3] {
                return Vec::new();
            }
            let first = *c == [0.0; 3];
            mills
                .iter()
                .flat_map(|a| {
                    let places = if first || p.with(a) { vec![*c] } else { p.places(a) };
                    places
                        .into_iter()
                        .filter_map(|s| moved(a, sub(s, *c)).map(|m| MillAhead { radius: a.radius, moves: m.moves }))
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .collect()
}

/// A turning op ahead in the setup, as the turned family's rapid law
/// credits it (#159): its moves (nose centres) and its insert's nose
/// radius - a blade or gauge states none and credits its centre line
/// alone (less removed, never more).
pub struct TurnedAhead {
    pub nose: f64,
    /// Half-width of a grooving blade (#2878); 0 for non-blade tools.
    pub band: f64,
    pub moves: Vec<Move>,
}

/// Every turning-family op ahead of `name` in its setup that has cut.
/// Read in the meridian, so a kerf to the axis credits exactly its
/// swept nose - the column grid's undercut objection (#89 review) does
/// not arise.
pub fn turned_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<TurnedAhead> {
    turned_ahead_named(world, name, setup).into_iter().map(|(_, t)| t).collect()
}

/// [`turned_ahead`], each with its operation's name (#8351: main's walk
/// of a ride ahead is read in its place).
pub fn turned_ahead_named(world: &World, name: &str, setup: Option<&str>) -> Vec<(String, TurnedAhead)> {
    ahead_of(world, name, setup, true)
        .into_iter()
        .filter(|a| a.cut && a.kind.info().family() == crate::operation::Family::Turn)
        .map(|a| (a.name, TurnedAhead { nose: a.nose.unwrap_or(0.0), band: a.band, moves: a.moves }))
        .collect()
}

/// cot(59 deg): the 118-degree twist drill point (machine-tool handbooks).
pub(crate) const STANDARD_POINT_COT: f64 = 0.600_860_619_027_560_4;

/// Every Drill operation ahead of `name` in its setup that has cut. Read
/// on a lathe too - the axial hole is a cylinder about the spindle, so
/// the meridian law reads it without the column grid (the prior plan's
/// facing-only rule is unchanged).
pub fn drills_ahead(world: &World, name: &str, setup: Option<&str>) -> Vec<DrillAhead> {
    // #9212: a hole counts when each copy of a pattern folder has it.
    at_each_copy(world, name, ahead_in(world, name, setup))
}

/// One drill as its readers credit it.
fn credited(a: Ahead) -> DrillAhead {
    // The meridian reader takes a cylinder or cone. An oversize nose reaches full width at its rim;
    // a corner steeper than the standard drill point uses the convex nose secant `corner / radius` (#7659).
    // A tapered tip (#3371) states its face or ball in `corner`, which is no nose: it keeps its pointed
    // cone here, which lies inside the tool.
    let nose = a.corner.filter(|_| a.tip.is_none());
    let oversize = nose.filter(|&c| c > a.radius);
    let cone = if oversize.is_some() {
        None
    } else if let Some(c) = nose {
        let base = if a.flat_bottom { 0.0 } else { a.cone.unwrap_or(STANDARD_POINT_COT) };
        Some(base.max(c / a.radius))
    } else if a.flat_bottom {
        None
    } else {
        a.cone.or(Some(STANDARD_POINT_COT))
    };
    DrillAhead {
        radius: a.radius,
        cone,
        moves: match oversize {
            Some(c) => credit::raised(&a.moves, c).into_owned(),
            None => a.moves,
        },
    }
}

/// Two hole centres nearer than this (mm) are one hole, as for the readers of a drilled hole.
const SAME_HOLE: f64 = 1e-3;

/// The straight way down of a drill: x, y, z.
fn descent(m: &Move) -> Option<V> {
    let down = m.kind != MoveKind::Rapid && m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9 && m.to.z < m.from.z;
    (down && m.to.x.is_finite() && m.to.y.is_finite() && m.to.z.is_finite()).then_some([m.to.x, m.to.y, m.to.z])
}

/// Ways down by the cell of their place: the lowest point, the radius and the cot of the point.
type Holes = HashMap<(i64, i64), Vec<(V, f64, f64)>>;

/// The drills ahead of an operation, and what each copy of a pattern folder has of them (#9212).
pub struct DrillsAhead {
    /// The holes that each place has: all the drills for an operation in no folder.
    pub(crate) common: Vec<DrillAhead>,
    /// The drills as each copy sees them, the first place first: that one has the list of an operation in no folder.
    copies: Vec<Vec<DrillAhead>>,
}

impl std::ops::Deref for DrillsAhead {
    type Target = [DrillAhead];
    fn deref(&self) -> &[DrillAhead] {
        &self.common
    }
}

impl DrillsAhead {
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        Self { common: drills_ahead(world, name, setup), copies: Placing::of(world, name).map_or_else(Vec::new, |p| at_places(&p, &ahead_in(world, name, setup), true)) }
    }

    pub(crate) fn none() -> Self {
        Self { common: Vec::new(), copies: Vec::new() }
    }

    /// Whether `each` iterates per-copy lists of a pattern folder (#9212).
    pub(crate) fn is_patterned(&self) -> bool {
        !self.copies.is_empty()
    }

    /// One list for each place that a hole must be right at.
    pub(crate) fn each(&self) -> impl Iterator<Item = &[DrillAhead]> {
        let one = self.copies.is_empty().then_some(&self.common[..]);
        one.into_iter().chain(self.copies.iter().map(|c| &c[..]))
    }
}

/// The drills of `ahead`, one list for each place of `placing`, the first place first (#4889). A moved one keeps the width of its
/// tool: its reader has no slack.
pub(super) fn drills_at_each_place(placing: Option<&Placing>, ahead: Vec<Ahead>) -> Vec<Vec<DrillAhead>> {
    let drills = drills_of(ahead);
    match placing {
        Some(p) => at_places(p, &drills, false),
        None => vec![drills.into_iter().map(credited).collect()],
    }
}

/// The drills of the setup ahead of `name`.
fn ahead_in(world: &World, name: &str, setup: Option<&str>) -> Vec<Ahead> {
    drills_of(ahead_of(world, name, setup, true))
}

fn drills_of(ahead: Vec<Ahead>) -> Vec<Ahead> {
    ahead.into_iter().filter(|a| a.cut && a.kind == crate::operation::OpType::Drill && a.radius > 0.0).collect()
}

/// The drills as the place at `c` sees them. The first place has them as an operation in no folder: what another copy of a drill makes
/// there does not count. `wider`: a moved one has the width that the rounding of its places needs.
fn seen_from(p: &Placing, drills: &[Ahead], c: V, wider: bool) -> Vec<DrillAhead> {
    let first = c == [0.0; 3];
    let places = |a: &Ahead| if first || p.with(a) { vec![c] } else { p.places(a) };
    drills.iter().flat_map(|a| places(a).into_iter().filter_map(|s| moved(a, sub(s, c))).map(|m| Ahead { radius: if wider { m.radius } else { a.radius }, ..m }).collect::<Vec<_>>()).map(credited).collect()
}

/// One list for each place. With too much to read, the copies have no hole.
fn at_places(p: &Placing, drills: &[Ahead], wider: bool) -> Vec<Vec<DrillAhead>> {
    let work: usize = drills.iter().map(|a| a.moves.len() * p.places(a).len()).sum();
    let read = work.saturating_mul(p.own.len()) <= MOST_MOVES;
    p.own.iter().map(|(_, c)| if read || *c == [0.0; 3] { seen_from(p, drills, *c, wider) } else { Vec::new() }).collect()
}

/// The holes that each copy of `name` has (#9212): each drill whole that cuts each copy in the same way, and of the others each way
/// down that every copy has as wide and as deep, from these drills or others.
fn at_each_copy(world: &World, name: &str, ahead: Vec<Ahead>) -> Vec<DrillAhead> {
    let Some(p) = Placing::of(world, name) else { return ahead.into_iter().map(credited).collect() };
    let mut out: Vec<DrillAhead> = ahead.iter().filter(|a| p.covers(a)).cloned().map(credited).collect();
    if out.len() == ahead.len() {
        return out;
    }
    // Also a drill that cuts them all in one way: another of its holes can be the one that a copy needs.
    let others: Vec<Ahead> = ahead.into_iter().filter(|a| !p.with(a)).collect();
    let work: usize = others.iter().map(|a| a.moves.len() * p.places(a).len()).sum();
    if work.saturating_mul(p.own.len()) > MOST_MOVES {
        return out;
    }
    let cell = |v: f64| (v / 0.01).floor() as i64;
    let cot = |d: &DrillAhead| d.cone.unwrap_or(0.0);
    let seen: Vec<Vec<DrillAhead>> = p.own.iter().map(|(_, c)| seen_from(&p, &others, *c, true)).collect();
    let maps: Vec<Holes> = seen.iter()
        .map(|drills| {
            let mut map = Holes::new();
            for d in drills {
                for q in d.moves.iter().filter_map(descent) {
                    map.entry((cell(q[0]), cell(q[1]))).or_default().push((q, d.radius, cot(d)));
                }
            }
            map
        })
        .collect();
    let has = |map: &Holes, q: V, r: f64, k: f64| {
        let (i, j) = (cell(q[0]), cell(q[1]));
        (i - 1..=i + 1).flat_map(|i| (j - 1..=j + 1).map(move |j| (i, j))).filter_map(|key| map.get(&key)).flatten().any(|(o, or, ok)| {
            (o[0] - q[0]).hypot(o[1] - q[1]) <= SAME_HOLE && o[2] <= q[2] + ROUNDING && *or >= r - 2.0 * ROUNDING && *ok <= k + 1e-9
        })
    };
    for mut d in seen.into_iter().flatten() {
        let (r, k) = (d.radius, cot(&d));
        d.moves.retain(|m| descent(m).is_some_and(|q| maps.iter().all(|map| has(map, q, r, k))));
        if !d.moves.is_empty() {
            out.push(d);
        }
    }
    out
}

/// The first copy with a hole of `name` that no drill of the setup makes there, where another copy has it.
pub(super) fn copy_without_hole(world: &World, name: &str, setup: Option<&str>, p: &Placing) -> Option<u32> {
    use crate::operation::OpParams;
    let op = crate::model::operation_of(world, &crate::model::find_by_name(world, name)?)?;
    let (OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. }) = &op.params else { return None };
    let drills: Vec<Ahead> = ahead_of(world, name, setup, true).into_iter().filter(|a| a.cut && a.drill && !p.with(a)).collect();
    let made = |c: V, x: f64, y: f64| {
        drills.iter().any(|a| {
            let places: Vec<V> = p.places(a).into_iter().map(|s| sub(s, c)).collect();
            a.moves.iter().filter_map(descent).any(|q| places.iter().any(|s| (q[0] + s[0] - x).hypot(q[1] + s[1] - y) <= SAME_HOLE))
        })
    };
    holes.iter().find_map(|hole| {
        let (has, not): (Vec<_>, Vec<_>) = p.own.iter().partition(|(_, c)| made(*c, hole.xy.x, hole.xy.y));
        not.first().filter(|_| !has.is_empty()).map(|(n, _)| *n)
    })
}
