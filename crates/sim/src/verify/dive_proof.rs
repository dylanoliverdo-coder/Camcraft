//! Issue #9581: a rapid down is cleared by the cuts before it only where those cuts are proved to have taken all the metal under the tool. Provenance: a quadtree over the footprint of the tool, our own derivation; the shop rule "never rapid into uncut stock"; no vendor material consulted.
//!
//! The grid of the cuts ahead has one height for each cell. A read of the cells
//! whose centre is under the tool does not see a contact thinner than half a
//! cell: at the uncut side of a block, or at the wall of a channel that a cut
//! ahead opened. Such a read cleared a rapid that goes 0.45 mm into a wall with a
//! mill of 20 mm. A wider read holds rapids that are clear.
//!
//! So the footprint, less the tolerance of the law, is divided into squares. A
//! square is proved when one of these is true:
//!
//! - it is out of the footprint;
//! - no metal of the raw stock is over the tip in it ([`RawMetal`]). The facets
//!   themselves say so, not a cell centre;
//! - it is a cell of the sure grid that a cut lowered to the tip. This keeps the
//!   credit of a faced top, and of a cut that ends at the edge of a cell (#6260);
//! - one move cuts all of it at or under the tip ([`SureCuts`]), or all the metal
//!   in it: a cut can end at the side of the stock.
//!
//! Each other square is divided into four, down to some thousandths of a
//! millimetre. One that is then not proved keeps the finding, and so does a
//! footprint that needs too many squares. An error of this read is thus a rapid
//! that is held, not a rapid into metal.

use std::collections::HashMap;

use super::prior::acquit_dives_under;
use super::round_stock::RoundStock;
use super::sliced_stock::SlicedStock;
use super::traverse_solids::clip;
use super::types::{VerifyContext, Warning};
use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{Columns, SimOp, SureCuts};
use crate::tools::{Tool, ToolKind};

/// The most squares for one rapid. Past it the finding stays.
const MOST_SQUARES: usize = 1 << 19;
/// The stop flag is read once for this many squares.
const STOP_EVERY: usize = 256;
/// The largest and the least half side of the smallest square (mm).
const SMALLEST: (f64, f64) = (0.0025, 0.0005);
/// The most cells along one side of the footprint.
const MOST_CELLS: f64 = 65536.0;
/// Two squares that only touch do not share metal (mm).
const TOUCH: f64 = 1e-9;
/// How far round a cell's centre the raw metal is asked for (mm): more than the
/// offset at which its line is read.
const ROUND_CENTRE: f64 = 1e-4;

/// The metal of the raw stock, in the frame of the path.
pub struct RawMetal<'a> {
    facets: &'a [Triangle],
    /// The same surface with its small gaps closed ([`RawMetal::bounded_by`]).
    healed: &'a [Triangle],
    /// The solid that holds the true circle of a round ([`RoundStock::around`]), or a bar's.
    round: &'a [Triangle],
    circle: Option<RoundStock<'a>>,
    /// A stock with more than one section: the top at a cell's centre can be the raw one.
    sliced: Option<SlicedStock<'a>>,
    /// The facets bound the metal. If not, metal is everywhere.
    closed: bool,
}

impl<'a> RawMetal<'a> {
    /// The stock of `cx`, with the solid `round` beside it where it is a round.
    #[must_use]
    pub fn of(cx: &VerifyContext<'a>, round: Option<&'a [Triangle]>) -> Self {
        let facets = cx.stock_facets.unwrap_or_default();
        Self { facets, healed: &[], round: round.unwrap_or_default(), circle: RoundStock::of(cx), sliced: SlicedStock::of(cx), closed: bounds_metal(facets) }
    }

    /// Whether the facets bound the metal: if not, metal is everywhere.
    #[must_use]
    pub fn is_bounded(&self) -> bool {
        self.closed
    }

    /// The same stock, where its facets do not meet bit for bit: `healed` is
    /// their surface with the small gaps closed, and the caller has proved that it
    /// is closed. Each line through it goes in and out the same number of times, so
    /// a square with no facet of it over the tip has no metal over the tip. The
    /// facets of the stock are read beside it: a contact with one of them stays.
    #[must_use]
    pub fn bounded_by(self, healed: &'a [Triangle]) -> Self {
        let closed = !healed.is_empty() && self.facets.iter().chain(healed).all(|t| [t.a, t.b, t.c].iter().all(|p| p.is_finite()));
        Self { healed, closed, ..self }
    }

    /// The facets over the height `tip` that come near the disc (`c`, `r`), cut at that height.
    fn over(&self, c: Point2, r: f64, tip: f64) -> Vec<Sheet> {
        let sheet = |t: &Triangle, round: bool| {
            let corners = clip(&[t.a, t.b, t.c], |p| p.z - tip);
            Some(Sheet { corners, round }).filter(|s| s.meets(c, r))
        };
        self.facets.iter().chain(self.healed).filter_map(|t| sheet(t, false)).chain(self.round.iter().filter_map(|t| sheet(t, true))).collect()
    }

    /// Whether a cut, and not the raw stock, has the top of the cell about `c` at or under `tip`.
    fn was_cut(&self, c: Point2, tip: f64) -> bool {
        let e = ROUND_CENTRE;
        self.sliced.as_ref().is_none_or(|s| [(e, e), (-e, e), (e, -e), (-e, -e)].iter().all(|(x, y)| s.metal(Point2::new(c.x + x, c.y + y), tip, f64::MAX)))
    }
}

/// A part of a facet that is over the tip.
struct Sheet {
    corners: Vec<Point3>,
    round: bool,
}

impl Sheet {
    /// Whether it comes into the square of half side `h` about `c`, seen from +Z.
    fn meets(&self, c: Point2, h: f64) -> bool {
        !self.within(c, h - TOUCH).is_empty()
    }

    /// Its part in that square. The metal over the tip is under these parts of all the facets.
    fn within(&self, c: Point2, h: f64) -> Vec<Point3> {
        let sides: [&dyn Fn(&Point3) -> f64; 4] = [&|p| p.x - c.x + h, &|p| c.x + h - p.x, &|p| p.y - c.y + h, &|p| c.y + h - p.y];
        if sides.iter().any(|side| self.corners.iter().all(|p| side(p) < 0.0)) {
            return Vec::new();
        }
        sides.iter().fold(self.corners.clone(), |poly, side| clip(&poly, side))
    }
}

/// Whether each edge of `facets` is used as often one way as the other: then a
/// region that no facet crosses, and that is open to the top, is air. Some closed
/// shells together pass, also where they touch.
fn bounds_metal(facets: &[Triangle]) -> bool {
    // `+ 0.0` makes one key of the two zeros.
    let key = |p: Point3| [p.x + 0.0, p.y + 0.0, p.z + 0.0].map(f64::to_bits);
    let mut edges: HashMap<_, i64> = HashMap::with_capacity(facets.len() * 2);
    for t in facets {
        if ![t.a, t.b, t.c].iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return false;
        }
        for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (a, b) = (key(a), key(b));
            let (edge, way) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
            *edges.entry(edge).or_default() += way;
        }
    }
    !facets.is_empty() && edges.values().all(|n| *n == 0)
}

/// What was cut before the path, as one place of it sees it.
#[derive(Default)]
pub struct Place<'a> {
    pub cuts: Vec<SimOp<'a>>,
    /// Where stock can stand (x0, x1, y0, y1). Empty: everywhere.
    pub parts: Vec<[f64; 4]>,
    /// The height that the whole stock is proved to be cut to.
    pub top: Option<f64>,
}

/// What a rapid down is read against.
pub struct DiveProof<'a> {
    pub raw: &'a RawMetal<'a>,
    /// The sure grid of the cuts ahead (`simulate_sure`).
    pub prior: &'a Columns<'a>,
    /// Each place of the path. None: only the grid speaks for the cuts ahead.
    pub places: &'a [Place<'a>],
    /// The cuts of the path itself: those before the rapid count too.
    pub own: Option<SimOp<'a>>,
    /// The radius of the tool, and that of the footprint that the law reads.
    pub radii: (f64, f64),
    pub z_tol: f64,
}

/// `moves` of the path itself as a cut. Only a flat, a bull nose and a ball mill
/// and a flat drill take all the metal over their profile. The kind decides, not the
/// cutter of the verifier: that one reads a thread mill, a reamer with a lead or a
/// center drill as a plain cylinder, which is more than they cut.
#[must_use]
pub fn own_cut<'a>(tool: &Tool, moves: &'a [Move]) -> Option<SimOp<'a>> {
    let radius = tool.diameter * 0.5;
    let corner = match tool.kind {
        ToolKind::EndMill | ToolKind::BullNose => tool.corner_r,
        ToolKind::BallNose => radius,
        ToolKind::Drill if tool.is_flat_drill() => 0.0,
        _ => return None,
    };
    let ball = corner >= radius;
    (corner >= 0.0).then_some(SimOp { moves, radius, ball, cone: None, corner: (corner > 0.0 && !ball).then_some(corner) })
}

/// `warns` without each rapid down whose footprint is proved to be clear at
/// each place. Each other finding stays.
pub fn acquit_dives_by_proof(path: &Toolpath, proof: &DiveProof<'_>, warns: &mut Vec<Warning>) {
    let alone = [Place::default()];
    let places = if proof.places.is_empty() { &alone[..] } else { proof.places };
    let own = SureCuts::of(proof.own.as_slice());
    let read: Vec<_> = places.iter().map(|p| (p, SureCuts::of(&p.cuts))).collect();
    acquit_dives_under(path, proof.z_tol, warns, |at, q, z| {
        let tip = z + proof.z_tol;
        read.iter().all(|(place, cuts)| place.top.is_some_and(|top| top <= tip) || proof.clear(place, [(cuts, usize::MAX), (&own, at)], q, tip))
    });
}

/// Whether no metal is proved to stand over a height in the disc (centre, radius).
pub type CutAhead<'a> = dyn Fn(Point2, f64, f64) -> bool + 'a;

/// A square of the footprint, with the numbers of the ways and the facets that come into it.
struct Square {
    c: Point2,
    half: f64,
    /// Its first cell of the grid, and how many it is wide. None inside a cell.
    cells: Option<(i64, i64, i64)>,
    ways: Vec<usize>,
    sheets: Vec<usize>,
}

impl DiveProof<'_> {
    /// The same proof for a disc of any size, for a law that reads a tool that leans
    /// (#9395). The cuts of the path itself are not in it.
    pub fn cut_ahead(&self) -> impl Fn(Point2, f64, f64) -> bool + '_ {
        let read: Vec<_> = self.places.iter().map(|p| (p, SureCuts::of(&p.cuts))).collect();
        move |q, r, over| {
            // The smallest square is the largest that the proof permits.
            let disc = DiveProof { radii: (r + 4.0 * SMALLEST.0, r), ..*self };
            !read.is_empty() && read.iter().all(|(place, cuts)| place.top.is_some_and(|top| top <= over) || disc.clear(place, [(cuts, usize::MAX), (&SureCuts::of(&[]), 0)], q, over))
        }
    }

    /// Whether no metal is over `tip` in the footprint about `q`.
    fn clear(&self, place: &Place<'_>, cuts: [(&SureCuts<'_>, usize); 2], q: Point2, tip: f64) -> bool {
        let (radius, d) = self.radii;
        let (cell, o) = (self.prior.cell(), self.prior.origin());
        let known = [q.x, q.y, tip, radius, o.x, o.y].iter().all(|v| v.is_finite());
        if !(known && d > 0.0 && d <= radius && cell > 0.0 && 2.0 * d / cell < MOST_CELLS) {
            return false;
        }
        let ways: Vec<_> = cuts.iter().flat_map(|(cuts, count)| cuts.near(q, d, tip, *count)).collect();
        let sheets = if self.raw.closed { self.raw.over(q, d, tip) } else { Vec::new() };
        let smallest = ((radius - d) * 0.25).clamp(SMALLEST.1, SMALLEST.0);
        // The casts saturate.
        let first = |v: f64, o: f64| ((v - d - o) / cell).floor() as i64;
        let (ix, iy) = (first(q.x, o.x), first(q.y, o.y));
        let wide = ((2.0 * d / cell).ceil() as i64 + 1).max(1) as u64;
        let whole = |(ix, iy, n): (i64, i64, i64)| {
            let half = n as f64 * cell * 0.5;
            (Point2::new(o.x + ix as f64 * cell + half, o.y + iy as f64 * cell + half), half)
        };
        let root = (ix, iy, wide.next_power_of_two() as i64);
        let (c, half) = whole(root);
        let mut open = vec![Square { c, half, cells: Some(root), ways: (0..ways.len()).collect(), sheets: (0..sheets.len()).collect() }];
        let mut seen = 0_usize;
        while let Some(s) = open.pop() {
            if seen == MOST_SQUARES || (seen.is_multiple_of(STOP_EVERY) && crate::stop::requested()) {
                return false;
            }
            seen += 1;
            let Square { c, half, cells, .. } = s;
            if near(c, half, q) >= d || !in_a_part(&place.parts, c, half) || cells.is_some_and(|(ix, iy, n)| n == 1 && self.cut_cell(ix, iy, tip)) {
                continue;
            }
            let metal: Vec<usize> = s.sheets.into_iter().filter(|k| sheets.get(*k).is_some_and(|f| f.meets(c, half) && self.in_round(f, c, half))).collect();
            if self.raw.closed && metal.is_empty() {
                continue;
            }
            let corner = half * std::f64::consts::SQRT_2;
            let reach: Vec<usize> = s.ways.into_iter().filter(|k| ways.get(*k).is_some_and(|w| w.meets(c, corner))).collect();
            if reach.iter().any(|k| ways.get(*k).is_some_and(|w| w.covers(c, corner))) {
                continue;
            }
            if self.raw.closed && !reach.is_empty() {
                let parts = metal.iter().filter_map(|k| sheets.get(*k)).flat_map(|f| f.within(c, half));
                let corners: Vec<Point2> = parts.map(|p| Point2::new(p.x, p.y)).collect();
                if reach.iter().any(|k| ways.get(*k).is_some_and(|w| w.covers_hull(&corners))) {
                    continue;
                }
            }
            if half <= smallest {
                return false;
            }
            let quarter = half * 0.5;
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let part = cells.filter(|(_, _, n)| *n > 1).map(|(ix, iy, n)| (ix + x * n / 2, iy + y * n / 2, n / 2));
                let side = |k: i64| if k == 0 { -quarter } else { quarter };
                let (c, half) = part.map_or((Point2::new(c.x + side(x), c.y + side(y)), quarter), whole);
                open.push(Square { c, half, cells: part, ways: reach.clone(), sheets: metal.clone() });
            }
        }
        true
    }

    /// Whether a cut ahead lowered the whole cell to `tip`.
    fn cut_cell(&self, ix: i64, iy: i64, tip: f64) -> bool {
        let (Ok(ix), Ok(iy)) = (usize::try_from(ix), usize::try_from(iy)) else { return false };
        if ix >= self.prior.nx() || iy >= self.prior.ny() {
            return false;
        }
        let top = self.prior.top_at(ix, iy);
        top.is_finite() && top <= tip && self.raw.was_cut(self.prior.center(ix, iy), tip)
    }

    /// A facet of the solid round a true circle is metal only in that circle.
    fn in_round(&self, sheet: &Sheet, c: Point2, half: f64) -> bool {
        !sheet.round || self.raw.circle.is_none_or(|r| r.reaches(|axis| near(c, half, axis)))
    }
}

/// How far `q` is from the square of half side `half` about `c`.
fn near(c: Point2, half: f64, q: Point2) -> f64 {
    ((q.x - c.x).abs() - half).max(0.0).hypot(((q.y - c.y).abs() - half).max(0.0))
}

fn in_a_part(parts: &[[f64; 4]], c: Point2, half: f64) -> bool {
    parts.is_empty() || parts.iter().any(|[x0, x1, y0, y1]| c.x + half > *x0 && c.x - half < *x1 && c.y + half > *y0 && c.y - half < *y1)
}

#[cfg(test)]
#[path = "dive_proof_tests.rs"]
mod tests;
