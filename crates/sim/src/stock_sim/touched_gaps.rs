//! #9331: the declared material that any part of a column touches, and that the carried stock does not have - our own design notes (polygon clipping to a half plane, and the winding of a closed shell about a point), no vendor material consulted.
//!
//! [`DeclaredGaps::of`] reads a column at its centre. A rib that is thinner
//! than a column, or the last tenth of a block past the first one, holds no
//! centre, and a rapid through it was not found. This reading takes the whole
//! square of the column:
//!
//! - **Each facet of the declared block is clipped to the square**, and split
//!   along the facets of the carried stock that it can meet. A piece that is not
//!   in the carried stock is the skin of material that this stock does not have.
//! - **Each facet of the carried stock is clipped in the same way.** A piece
//!   inside the declared block has such material beside it.
//! - **The column gets the height of the highest such piece.** The highest point
//!   of that material in the square is on one of these pieces, so the height is
//!   exact and not a bound of the whole column: a slope and an edge that the two
//!   stocks have in common give nothing.
//!
//! The two are closed shells with their facets outward. A declared block that is
//! not surely closed is its solid outer box, as [`DeclaredGaps::of`] reads it
//! (#9293). A carried stock that is no closed shell is given as no facet: then
//! all of the declared block counts. A column with more facets than can be
//! compared has the height of all that is declared in it.

use super::declared_gaps::{DeclaredGaps, bounds};
use super::declared_layers::is_same;
use super::dexel::Dexel;
use crate::geometry::{Point3, Triangle, cube};

/// Two surfaces nearer than this (mm) are one: over the noise of a moved block.
const TOUCH: f64 = 1e-5;
/// The square ends this much (mm) before the next column, so a wall on the line
/// between two columns is in the one that has the material.
const RIM: f64 = 1e-6;
/// The most pairs of facets, and the most pieces of one facet, in one column.
const MOST_PAIRS: usize = 250_000;
const MOST_PIECES: usize = 512;

/// A flat piece of a facet.
type Piece = Vec<Point3>;

/// A square: x0, y0, x1, y1.
type Square = [f64; 4];

impl DeclaredGaps {
    /// The columns of `dex` whose square holds a part of `declared` that
    /// `carried` does not have, each with the top of the highest such part.
    /// `None` without one. `closed`: `declared` is surely closed. Else it reads as
    /// its solid outer box, and the same mesh as `carried` has no such part, as in
    /// [`Self::of`]. `go` is asked before each row, and its error ends the reading.
    ///
    /// # Errors
    /// A point that is not a finite number, a lattice with no columns, or the
    /// error of `go`.
    pub fn touched(dex: &Dexel, declared: &[Triangle], closed: bool, carried: &[Triangle], go: impl Fn() -> Result<(), String>) -> Result<Option<Self>, String> {
        let Some((lo, hi)) = bounds(declared)? else { return Ok(None) };
        bounds(carried)?;
        if !closed && is_same(declared, carried) {
            return Ok(None);
        }
        let outer = cube(lo, hi);
        let declared = if closed { declared } else { &outer.facets[..] };
        let half = dex.cell * 0.5 - RIM;
        if dex.nx == 0 || dex.ny == 0 || !(half.is_finite() && half > 0.0) {
            return Err("the stock grid has no columns".into());
        }
        let (own, other) = (Facet::all(declared), Facet::all(carried));
        let mut tops = vec![f64::NEG_INFINITY; dex.nx * dex.ny];
        let mut any = false;
        for j in 0..dex.ny {
            go()?;
            let y = dex.center(0, j).y;
            let row = |of: &[Facet]| -> Vec<Facet> { of.iter().filter(|f| f.lo.y <= y + half && f.hi.y >= y - half).copied().collect() };
            let (own, other) = (row(&own), row(&other));
            if own.is_empty() {
                continue;
            }
            for i in 0..dex.nx {
                let x = dex.center(i, j).x;
                let at = [x - half, y - half, x + half, y + half];
                let here = |of: &[Facet]| -> Vec<Facet> { of.iter().filter(|f| f.lo.x <= at[2] && f.hi.x >= at[0]).copied().collect() };
                let mine = here(&own);
                if mine.is_empty() {
                    continue;
                }
                if let Some(top) = highest(&mine, &here(&other), at) {
                    tops[i + j * dex.nx] = top;
                    any = true;
                }
            }
        }
        Ok(any.then(|| Self::from_tops(tops)))
    }
}

/// The top of the highest material of `own` in the square `at` that `other` does not have.
fn highest(own: &[Facet], other: &[Facet], at: Square) -> Option<f64> {
    // A level facet over the whole square on each side: the centre of the column has the answer.
    if own.iter().chain(other).all(|f| f.is_level_over(at)) {
        return None;
    }
    let top_of = |p: &Piece| p.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    let too_many = own.len().saturating_mul(other.len()) > MOST_PAIRS;
    let mut top = f64::NEG_INFINITY;
    let mut read = |facets: &[Facet], against: &[Facet], gap: &dyn Fn(Side) -> bool| {
        for f in facets {
            let Some(whole) = clipped(f, at) else { continue };
            if top_of(&whole) <= top {
                continue;
            }
            let Some(pieces) = (if too_many { None } else { split(whole.clone(), against) }) else {
                top = top.max(top_of(&whole));
                continue;
            };
            for p in &pieces {
                if top_of(p) > top && gap(side(p, f, against)) {
                    top = top_of(p);
                }
            }
        }
    };
    read(own, other, &|s| matches!(s, Side::Out | Side::Against));
    // Too many to compare: all that is declared here counts already.
    if !too_many {
        read(other, own, &|s| s == Side::In);
    }
    top.is_finite().then_some(top)
}

/// Where a piece is in a closed stock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    In,
    Out,
    /// On its skin, with the two materials on one side, or as a sliver.
    With,
    /// On its skin, with the two materials on the two sides.
    Against,
}

#[derive(Clone, Copy)]
struct Facet {
    t: Triangle,
    /// Its unit normal.
    n: [f64; 3],
    lo: Point3,
    hi: Point3,
}

impl Facet {
    /// The facets that have an area.
    fn all(of: &[Triangle]) -> Vec<Self> {
        of.iter()
            .filter_map(|t| {
                let (u, v) = (sub(t.b, t.a), sub(t.c, t.a));
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let len = dot(n, n).sqrt();
                let ends = |pick: fn(f64, f64) -> f64| {
                    let of = |k: fn(&Point3) -> f64| pick(pick(k(&t.a), k(&t.b)), k(&t.c));
                    Point3::new(of(|p| p.x), of(|p| p.y), of(|p| p.z))
                };
                (len > 0.0 && len.is_finite()).then(|| Self { t: *t, n: n.map(|c| c / len), lo: ends(f64::min), hi: ends(f64::max) })
            })
            .collect()
    }

    /// How far `p` is over the plane, on the side of the normal.
    fn over(&self, p: Point3) -> f64 {
        dot(self.n, sub(p, self.t.a))
    }

    fn is_level_over(&self, [x0, y0, x1, y1]: Square) -> bool {
        self.lo.z == self.hi.z && [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].iter().all(|&(x, y)| self.crosses(x, y))
    }

    /// Does the vertical line at (`x`, `y`) go through the facet? A line through
    /// an edge goes through one of the two facets of that edge.
    fn crosses(&self, x: f64, y: f64) -> bool {
        let left = |a: Point3, b: Point3| {
            // One edge gives one answer, whichever facet asks.
            let turned = (b.x, b.y) < (a.x, a.y);
            let (p, q) = if turned { (b, a) } else { (a, b) };
            ((q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x) >= 0.0) != turned
        };
        let (u, v, w) = (left(self.t.a, self.t.b), left(self.t.b, self.t.c), left(self.t.c, self.t.a));
        u == v && v == w && self.n[2] != 0.0
    }

    /// Is `p` on the facet?
    fn holds(&self, p: Point3) -> bool {
        self.over(p).abs() <= TOUCH
            && [(self.t.a, self.t.b), (self.t.b, self.t.c), (self.t.c, self.t.a)].iter().all(|&(a, b)| {
                let e = sub(b, a);
                // The normal of the edge in the plane of the facet, inward.
                let inward = [self.n[1] * e[2] - self.n[2] * e[1], self.n[2] * e[0] - self.n[0] * e[2], self.n[0] * e[1] - self.n[1] * e[0]];
                dot(inward, sub(p, a)) >= -TOUCH * dot(e, e).sqrt()
            })
    }
}

/// The part of `f` in the square.
fn clipped(f: &Facet, [x0, y0, x1, y1]: Square) -> Option<Piece> {
    let mut p = vec![f.t.a, f.t.b, f.t.c];
    let sides: [&dyn Fn(Point3) -> f64; 4] = [&|p| p.x - x0, &|p| x1 - p.x, &|p| p.y - y0, &|p| y1 - p.y];
    for side in sides {
        p = kept(&p, side);
    }
    (!p.is_empty()).then_some(p)
}

/// The part of the convex `p` where `side` is not negative.
fn kept(p: &[Point3], side: &dyn Fn(Point3) -> f64) -> Piece {
    let mut out = Vec::with_capacity(p.len() + 1);
    for (k, a) in p.iter().enumerate() {
        let b = p[(k + 1) % p.len()];
        let (u, v) = (side(*a), side(b));
        if u >= 0.0 {
            out.push(*a);
        }
        if (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0) {
            let s = u / (u - v);
            out.push(Point3::new(a.x + s * (b.x - a.x), a.y + s * (b.y - a.y), a.z + s * (b.z - a.z)));
        }
    }
    out
}

/// `whole` in pieces that no facet of `by` goes through. `None` for too many.
fn split(whole: Piece, by: &[Facet]) -> Option<Vec<Piece>> {
    let mut pieces = vec![whole];
    for f in by {
        let mut next = Vec::with_capacity(pieces.len() + 1);
        for p in pieces {
            let (low, high) = p.iter().map(|p| f.over(*p)).fold((0.0_f64, 0.0_f64), |(l, h), d| (l.min(d), h.max(d)));
            if low >= -TOUCH || high <= TOUCH || !near(&p, f) {
                next.push(p);
                continue;
            }
            next.push(kept(&p, &|p| f.over(p)));
            next.push(kept(&p, &|p| -f.over(p)));
        }
        if next.len() > MOST_PIECES {
            return None;
        }
        pieces = next;
    }
    Some(pieces)
}

/// Do the bounds of the piece and of the facet meet?
fn near(p: &[Point3], f: &Facet) -> bool {
    let meet = |of: fn(&Point3) -> f64| {
        let (lo, hi) = p.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
        lo <= of(&f.hi) + TOUCH && hi >= of(&f.lo) - TOUCH
    };
    meet(|p| p.x) && meet(|p| p.y) && meet(|p| p.z)
}

/// Where the piece `p` of the facet `of` is in the closed stock with the facets `stock` in this square.
fn side(p: &Piece, of: &Facet, stock: &[Facet]) -> Side {
    let n = p.len().max(1) as f64;
    let c = p.iter().fold(Point3::new(0.0, 0.0, 0.0), |s, p| Point3::new(s.x + p.x / n, s.y + p.y / n, s.z + p.z / n));
    let on: Vec<f64> = stock.iter().filter(|f| f.holds(c)).map(|f| dot(f.n, of.n)).collect();
    if !on.is_empty() {
        // Two facets of the stock at one place: one with its material on the same side is enough.
        let against = on.iter().any(|d| *d < -0.5) && !on.iter().any(|d| *d > 0.5);
        return if against { Side::Against } else { Side::With };
    }
    // The skin over the point, counted up where it faces up and down where it faces down.
    let winding: i64 = stock
        .iter()
        .filter(|f| f.crosses(c.x, c.y) && (f.over(c) < 0.0) == (f.n[2] > 0.0))
        .map(|f| if f.n[2] > 0.0 { 1 } else { -1 })
        .sum();
    if winding == 0 { Side::Out } else { Side::In }
}

fn sub(p: Point3, q: Point3) -> [f64; 3] {
    [p.x - q.x, p.y - q.y, p.z - q.z]
}

fn dot(u: [f64; 3], v: [f64; 3]) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

#[cfg(test)]
#[path = "touched_gaps_tests.rs"]
mod tests;
