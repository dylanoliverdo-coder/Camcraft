//! Issue #9373: the metal of a stock from a model that no grid column shows.
//!
//! A column has the stock at its centre. A rib that stands between two centres is
//! in no column, so the box over the carried body ended under it, by the full
//! height of the rib. A low rapid went through the rib and the job posted.
//!
//! The body keeps an exact record: the closed mesh and each cut. So each facet of
//! the uncut stock that stands out of the box is asked there. What still stands there
//! is in the box; what a cut took away is not. The question is asked at the place of
//! the facet: a wide boss of the same height that a cut took away says nothing about
//! the rib beside it.
//!
//! A point that is air says nothing about the metal beside it: a cut can take the
//! middle of a cell and leave a strip (#9406), and a sloped facet is higher in the
//! cell than its column is (#9415). So a facet is halved until each part is proved
//! empty by the record, or has a point that stands, or is as small as [`LEAST`].
//!
//! A turn that is no quarter turn drops the record. Then the body before that turn
//! is asked. The cuts after it count as not made: all metal that they took off, a
//! wide boss too, still counts as stock in a later setup. A body with no record (a
//! mesh that is not closed) keeps the facet. Both are the safe side.
//!
//! Provenance: our own design notes (a cell-centre sample is no proof of air,
//! #6260); the clip of a polygon by a half plane is Sutherland and Hodgman (1974);
//! no vendor material consulted.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::hash::Hasher;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::super::super::copies::Seen;
use super::super::super::plate::Plate;
use super::super::{Bounds, Chain, Segment, carried_body};
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarryTurn, RegionStock, TiltRead};

/// Two heights are one within this (mm).
const SAME: f64 = 1e-6;
/// How far a corner is asked inside its piece of a facet (part of the way to the
/// middle): on the edge itself a line can miss the stock.
const INSIDE: f64 = 0.02;
/// The smallest part of a facet that is asked, as a part of a grid cell.
const LEAST: f64 = 1.0 / 16.0;
/// How many parts smaller than a cell one read asks. Where no proof is possible (a
/// cutter that is not flat, two cuts that end on one line) the read stays short.
const FINE: usize = 20_000;
/// The work of one read on the lines that the exact read refuses, as pieces of rays (#9392).
/// [`FINE`] limits the parts and not their work: each part can ask five such lines. After
/// this, a refused line counts as metal.
const REFUSED: usize = 4_000_000;
/// The facets of the stock that one proof can read.
const FACETS: u64 = 1_000_000;

/// A rectangle in XY: x0, x1, y0, y1.
type Rect = [f64; 4];

/// The bodies that keep the record of the cuts, and the turns from there to the
/// setup that asks.
struct Record {
    common: Arc<Body>,
    /// What each copy of a pattern folder has of the stock, and its plate.
    copies: Vec<(Arc<Body>, Option<Plate>)>,
    to_here: Vec<CarryTurn>,
}

impl Record {
    fn of(world: &World, chain: &Chain, seen: &[Seen], min_r: f64) -> Result<Self, String> {
        let tilt = chain.segments.iter().position(|s| matches!(s.turn, Some(CarryTurn::Tilted(_))));
        // No tilted turn is in these chains, so the two reads of #9351 are one here.
        let body = |c: &Chain| match tilt {
            None => carried_body(world, c, min_r, false, TiltRead::Exact),
            Some(n) => {
                let segments = c.segments.iter().take(n).map(|s| Segment { setup: s.setup.clone(), turn: s.turn, ops: s.ops.clone() }).collect();
                carried_body(world, &Chain { segments }, min_r, true, TiltRead::Exact)
            }
        };
        let to_here: Vec<CarryTurn> = tilt.map_or_else(Vec::new, |n| chain.segments.iter().skip(n).filter_map(|s| s.turn).collect());
        // A plate has its edges in the setup that asks: before a tilt no edge is read.
        let copies = seen.iter().map(|(c, p)| Ok((body(c)?, p.clone().filter(|_| tilt.is_none())))).collect::<Result<_, String>>()?;
        Ok(Self { common: body(chain)?, copies, to_here })
    }

    fn here(&self, p: Point3) -> Point3 {
        self.to_here.iter().fold(p, |p, t| t.apply(p))
    }

    /// Is it proved that no metal over `rect` is out of `now`?
    fn is_air(&self, [x0, x1, y0, y1]: Rect, now: Bounds) -> bool {
        // A part that ends on the edge of a cut is not in the cut by the rounding only.
        let within = |a: f64, b: f64| if b - a > 4.0 * SAME { (a + SAME, b - SAME) } else { (a, b) };
        let (x, y) = (within(x0, x1), within(y0, y1));
        let Some((low, high)) = self.common.continuous_bounds() else { return false };
        // The heights where a point over the whole rectangle is in the box.
        let (from, to) = self.heights_in([x.0, x.1, y.0, y.1], now).unwrap_or((high.z, high.z));
        [(low.z, from), (to, high.z)].into_iter().filter(|(a, b)| b - a > SAME).all(|z| {
            let empty = |body: &Body| body.has_continuous_history() && body.classify_region(x, y, z, 0.0, SAME, &mut { FACETS }) == RegionStock::Empty;
            let has = |plate: &Option<Plate>| plate.as_ref().is_none_or(|q| q.parts().iter().any(|p| x.1 > p[0] - SAME && x.0 < p[1] + SAME && y.1 > p[2] - SAME && y.0 < p[3] + SAME));
            empty(&self.common) || (!self.copies.is_empty() && self.copies.iter().all(|(body, plate)| !has(plate) || empty(body)))
        })
    }

    /// The heights at which each corner of a rectangle is in `now`; `None` for no height.
    fn heights_in(&self, [x0, x1, y0, y1]: Rect, (lo, hi): Bounds) -> Option<(f64, f64)> {
        let mut all = (f64::NEG_INFINITY, f64::INFINITY);
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            let (p, q) = (self.here(Point3::new(x, y, 0.0)), self.here(Point3::new(x, y, 1.0)));
            for (at, d, a, b) in [(p.x, q.x - p.x, lo.x, hi.x), (p.y, q.y - p.y, lo.y, hi.y), (p.z, q.z - p.z, f64::NEG_INFINITY, hi.z)] {
                let (a, b) = (a - SAME, b + SAME);
                if d.abs() < 1e-12 {
                    if at < a || at > b {
                        return None;
                    }
                    continue;
                }
                let (s, t) = ((a - at) / d, (b - at) / d);
                all = (all.0.max(s.min(t)), all.1.min(s.max(t)));
            }
        }
        (all.0 <= all.1).then_some(all)
    }

    /// The lowest and the highest metal on the line at (`p.x`, `p.y`); `p` itself
    /// where the line cannot be read, and `None` for air. `left`: see [`REFUSED`].
    fn standing(&self, p: Point3, left: &Cell<usize>) -> Option<(f64, f64)> {
        let read = |body: &Body| {
            if !body.has_continuous_history() {
                return Some((p.z, p.z));
            }
            // An exact ray along a groove that it comes near to can spend its budget in the air
            // beside it. The coarse read settles that ray while there is work left. It holds all
            // the metal, and what it leaves open is metal too (#9392).
            let Ok(spans) = body.settled_spans_at(p.x, p.y, left) else { return Some((p.z, p.z)) };
            let mut thick = spans.into_iter().filter(|(lo, hi)| hi - lo > SAME);
            let first = thick.next()?;
            Some((first.0, thick.next_back().unwrap_or(first).1))
        };
        let (lo, hi) = read(&self.common)?;
        if self.copies.is_empty() {
            return Some((lo, hi));
        }
        let on = |plate: &Option<Plate>| {
            // Its part of the first plate, and the blocks beside it (#9270).
            plate.as_ref().is_none_or(|q| q.parts().iter().any(|&[x0, x1, y0, y1]| p.x > x0 - SAME && p.x < x1 + SAME && p.y > y0 - SAME && p.y < y1 + SAME))
        };
        let tops = self.copies.iter().filter(|(_, plate)| on(plate)).filter_map(|(body, _)| read(body)).map(|s| s.1);
        let hi = hi.min(tops.fold(f64::NEG_INFINITY, f64::max));
        (hi.is_finite()).then_some((lo.min(hi), hi))
    }

    /// `body`, out to each piece of `facets` that still stands; `None` for a cancelled read.
    /// `left`: see [`REFUSED`].
    fn grown(&self, facets: &[[Point3; 3]], body: Bounds, block: Bounds, left: &Cell<usize>) -> Option<Bounds> {
        let back = |p: Point3| self.to_here.iter().rev().fold(p, |p, t| unapply(t, p));
        let grown = |(lo, hi): Bounds, p: Point3| {
            let lo = Point3::new(lo.x.min(p.x.max(block.0.x)), lo.y.min(p.y.max(block.0.y)), lo.z);
            (lo, Point3::new(hi.x.max(p.x.min(block.1.x)), hi.y.max(p.y.min(block.1.y)), hi.z.max(p.z.min(block.1.z))))
        };
        let cell = self.common.dex.cell;
        let (mut now, mut fine) = (body, FINE);
        // The highest first: what stands there puts the lower ones in the box.
        let top = |f: &[Point3; 3]| f.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
        let mut order: Vec<&[Point3; 3]> = facets.iter().collect();
        order.sort_by(|a, b| top(b).total_cmp(&top(a)));
        // A part over a cell is halved at once, and a smaller one waits for its turn at the back:
        // all facets come to one size before any goes on, so one top with no proof (a cutter that
        // is not flat) does not use up the small parts of the others.
        let mut todo: VecDeque<Vec<Point3>> = order.into_iter().filter(|f| f.iter().any(|p| out(now, *p))).map(|f| f.map(back).to_vec()).collect();
        while let Some(part) = todo.pop_front() {
            // A long read can be cancelled, also in one large facet.
            if camcraft_motion::cancel::check_inner().is_err() {
                return None;
            }
            let rect = rect(&part);
            let stays = |now: Bounds| part.iter().any(|p| out(now, self.here(*p)));
            if is_edge_on(&part, rect) || !stays(now) || self.is_air(rect, now) {
                continue;
            }
            let long = (rect[1] - rect[0]).max(rect[3] - rect[2]);
            let middle = middle(&part);
            for corner in part.iter().chain([&middle]) {
                if !out(now, self.here(*corner)) {
                    continue;
                }
                let p = mix(*corner, middle, INSIDE);
                let Some((under, over)) = self.standing(p, left) else { continue };
                now = [over, under].iter().fold(now, |now, z| grown(now, self.here(Point3::new(p.x, p.y, *z))));
                // The facet itself is not cut there: its corner stands too. Not in a large part:
                // `p` is far from its corner, and a cut can end between the two.
                if long <= cell && ((over - p.z).abs() < SAME || (under - p.z).abs() < SAME) {
                    now = grown(now, self.here(*corner));
                }
            }
            if !stays(now) || long <= cell * LEAST {
                continue;
            }
            let two = halves(&part, rect);
            if long > cell {
                two.into_iter().for_each(|half| todo.push_front(half));
            } else if fine > 0 {
                fine -= 1;
                todo.extend(two);
            }
        }
        Some(now)
    }
}

thread_local! {
    /// The last answers, by all that they read: Generate and the post gate ask for one box again and again.
    static KEPT: RefCell<Vec<(u64, Bounds)>> = const { RefCell::new(Vec::new()) };
}
/// How many answers are kept.
const MOST: usize = 8;

/// All that [`reach`] reads; `None` for a stock that has no key.
fn key(world: &World, chain: &Chain, seen: &[Seen], min_r: f64, bounds: [Bounds; 2]) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    // The whole chain, with the cuts of the consumer's setup: more than is read. The
    // read of a tilted turn (#9351) comes in with `bounds`.
    for (c, plate) in seen.iter().map(|(c, p)| (c, p.as_ref())).chain([(chain, None)]) {
        h.write_u64(super::super::super::carried_cache::key(world, c, min_r, (true, TiltRead::Exact))?);
        h.write_u8(u8::from(plate.is_some()));
        plate.into_iter().flat_map(Plate::numbers).for_each(|v| h.write_u64(v.to_bits()));
    }
    bounds.iter().flat_map(|b| [b.0, b.1]).flat_map(|p| [p.x, p.y, p.z]).for_each(|v| h.write_u64(v.to_bits()));
    Some(h.finish())
}

/// `body`, out to each piece of `facets` that still stands and that no column shows.
/// `facets`: the uncut stock from a model, in the setup that asks; `block` holds them.
pub(super) fn reach(world: &World, chain: &Chain, seen: &[Seen], min_r: f64, facets: &[[Point3; 3]], body: Bounds, block: Bounds) -> Bounds {
    if !facets.iter().flatten().any(|p| out(body, *p)) {
        return body;
    }
    let key = key(world, chain, seen, min_r, [body, block]);
    if let Some(kept) = key.and_then(|k| KEPT.with_borrow(|all| all.iter().find(|(at, _)| *at == k).map(|(_, b)| *b))) {
        return kept;
    }
    let Ok(record) = Record::of(world, chain, seen, min_r) else { return block };
    // A cancelled read gives the uncut block, and that is not kept.
    let Some(now) = record.grown(facets, body, block, &Cell::new(REFUSED)) else { return block };
    if let Some(k) = key {
        KEPT.with_borrow_mut(|all| {
            all.truncate(MOST - 1);
            all.insert(0, (k, now));
        });
    }
    now
}

/// The point that `turn` takes to `p`.
fn unapply(turn: &CarryTurn, p: Point3) -> Point3 {
    let o = turn.apply(Point3::new(0.0, 0.0, 0.0));
    let axis = |e: Point3| {
        let a = turn.apply(e);
        (a.x - o.x) * (p.x - o.x) + (a.y - o.y) * (p.y - o.y) + (a.z - o.z) * (p.z - o.z)
    };
    Point3::new(axis(Point3::new(1.0, 0.0, 0.0)), axis(Point3::new(0.0, 1.0, 0.0)), axis(Point3::new(0.0, 0.0, 1.0)))
}

/// Is `p` out of the box, at a side or over the top?
fn out((lo, hi): Bounds, p: Point3) -> bool {
    p.x < lo.x - SAME || p.y < lo.y - SAME || p.x > hi.x + SAME || p.y > hi.y + SAME || p.z > hi.z + SAME
}

fn mix(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

fn middle(piece: &[Point3]) -> Point3 {
    let n = piece.len().max(1) as f64;
    let (x, y, z) = piece.iter().fold((0.0, 0.0, 0.0), |s, p| (s.0 + p.x, s.1 + p.y, s.2 + p.z));
    Point3::new(x / n, y / n, z / n)
}

fn rect(poly: &[Point3]) -> Rect {
    let none = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    poly.iter().fold(none, |r, p| [r[0].min(p.x), r[1].max(p.x), r[2].min(p.y), r[3].max(p.y)])
}

/// A facet that stands on its edge is not asked: each of its edges is an edge of a
/// facet that does not. A part with no width is not asked either.
fn is_edge_on(poly: &[Point3], [x0, x1, y0, y1]: Rect) -> bool {
    let area = extent(poly);
    !area.is_finite() || area <= SAME * (x1 - x0).hypot(y1 - y0)
}

/// The two parts of a convex polygon on each side of the middle of its longer side.
fn halves(poly: &[Point3], [x0, x1, y0, y1]: Rect) -> [Vec<Point3>; 2] {
    if x1 - x0 > y1 - y0 {
        let at = (x0 + x1) / 2.0;
        [clip(poly, |p| at - p.x), clip(poly, |p| p.x - at)]
    } else {
        let at = (y0 + y1) / 2.0;
        [clip(poly, |p| at - p.y), clip(poly, |p| p.y - at)]
    }
}

/// The area of a convex polygon in XY.
fn extent(poly: &[Point3]) -> f64 {
    let Some(o) = poly.first() else { return 0.0 };
    poly.windows(2).map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y)).sum::<f64>().abs() / 2.0
}

/// The part of a convex polygon where `inside` is not negative.
fn clip(poly: &[Point3], inside: impl Fn(&Point3) -> f64) -> Vec<Point3> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (a, b) = (inside(p), inside(q));
        if a >= 0.0 {
            out.push(*p);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            out.push(mix(*p, *q, a / (a - b)));
        }
    }
    out
}

#[cfg(test)]
#[path = "unseen_tests.rs"]
mod tests;
