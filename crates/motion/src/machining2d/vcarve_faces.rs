//! What a V-carve does to a finished face in its region, or over Top beside
//! it (#9229): how deep the cone cuts into it.
//!
//! The cone at a point of the medial axis with the inscribed radius `rho`
//! has its flank in the top plane on that circle. So at a point with the
//! distance `d` from the outline the carve goes `d / tan(angle / 2)` under
//! Top, and never under the maximum depth or the height of the cone. This is
//! the depth on the whole region: the point nearest on the outline, the point
//! itself and the centre of an inscribed circle lie on one line. The path keeps
//! a part of its wall allowance on each move, and that part is taken off `d`. A
//! face that stands above that surface is cut.
//!
//! The greatest cut is searched by halving each facet. The bound of a piece
//! is tight: the distance to ONE edge of the outline is convex, so its
//! greatest value with the height of the facet is at a corner. A piece that
//! has one nearest edge is settled with no split.
//!
//! Provenance: the cone law of `vcarve`, the inscribed circles of `vcarve_axis`
//! (Blum 1967), and branch and bound (Land and Doig, "An automatic method of
//! solving discrete programming problems", Econometrica 28, 1960). No vendor
//! material consulted.

use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::face::GenError;
use super::vcarve_walk::ALLOW;

/// Each cut deeper than this is found, mm: the gouge laws read no less.
const CUT: f64 = 0.01;
/// What each feed move of `v_carve` keeps from the outline, mm: `link_ok` lets
/// a move use three quarters of the allowance, and no more.
const SPARE: f64 = 0.25 * ALLOW;
/// The answer is this near to the greatest cut, mm.
const BAND: f64 = 0.005;
/// The most pieces that one call halves.
const MAX_SPLITS: usize = 200_000;

type Edge = (Point2, Point2);

/// The V-bit and the heights of a carve.
#[derive(Clone, Copy, Debug)]
pub struct CarveCone {
    top: f64,
    /// The most that the carve goes under `top`.
    depth: f64,
    tan_half: f64,
    /// Half the width of the V-bit: the flank ends there.
    radius: f64,
}

impl CarveCone {
    /// The cone of a V-bit with the included angle `angle_deg` and the width
    /// `diameter`, from `top` down to `bottom`. `None` for the numbers that
    /// `v_carve` refuses.
    #[must_use]
    pub fn of(angle_deg: f64, diameter: f64, top: f64, bottom: f64) -> Option<Self> {
        let tan_half = (angle_deg.to_radians() * 0.5).tan();
        let depth = (top - bottom).min(0.5 * diameter / tan_half);
        let numbers = [angle_deg, diameter, top, bottom, tan_half, depth].into_iter().all(f64::is_finite);
        let sound = numbers && angle_deg > 0.0 && angle_deg < 180.0 && tan_half > 0.0 && depth > 0.0;
        sound.then_some(Self { top, depth, tan_half, radius: 0.5 * diameter })
    }
}

/// The deepest cut of a carve of `region` into `faces`, mm, or `None` when no
/// cut is deeper than 0.01 mm. The interior is read as cleared, also with
/// flat clearing off.
///
/// # Errors
/// [`GenError::Invalid`] when the search does not end in 200000 splits.
pub fn cut_into(faces: &[Triangle], region: &Region, cone: &CarveCone) -> Result<Option<f64>, GenError> {
    let edges = edges_of(region);
    let mut best = 0.0_f64;
    let mut left = MAX_SPLITS;
    for t in faces {
        let root = Piece { v: [t.a, t.b, t.c], within: false };
        let (mid, r) = root.disc();
        let Some((_, near)) = nearest(&edges, mid) else { return Ok(None) };
        // Only these edges can be the nearest one of a point of this facet.
        let close: Vec<Edge> = edges.iter().filter(|e| dist(mid, e) <= near + 2.0 * r + 1e-9).copied().collect();
        let mut open = vec![root];
        while let Some(mut piece) = open.pop() {
            let (mid, r) = piece.disc();
            let Some((edge, d)) = nearest(&close, mid) else { continue };
            if !piece.within && d > r {
                // No edge of the outline crosses the piece.
                if !region.contains(mid) {
                    continue;
                }
                piece.within = true;
            }
            for q in &piece.v {
                best = best.max(cone.cut_at(q, &close, region, piece.within));
            }
            if cone.most(&piece.v, &edge) <= enough(best) {
                continue;
            }
            if left == 0 {
                // A cut that is found already is a cut.
                return if best > CUT { Ok(Some(best)) } else { Err(too_many()) };
            }
            left -= 1;
            open.extend(piece.halves());
        }
    }
    Ok((best > CUT).then_some(best))
}

/// The deepest cut of a carve of `region` into `faces` that stand over Top
/// outside the region, mm, or `None` when no cut is deeper than 0.01 mm. The
/// flank goes on over Top: at the distance `e` from the region it is
/// `e / tan(angle / 2)` over Top, out to the radius of the tool.
///
/// The bound of a piece reads the distance to one edge as the distance to the
/// line that parts the edge from the middle of the piece: it is never more
/// than the true one, and it is linear, so a corner has the greatest value.
///
/// # Errors
/// [`GenError::Invalid`] when the search does not end in 200000 splits.
pub fn cut_beside(faces: &[Triangle], region: &Region, cone: &CarveCone) -> Result<Option<f64>, GenError> {
    let edges = edges_of(region);
    let mut best = 0.0_f64;
    let mut left = MAX_SPLITS;
    for t in faces {
        let root = Piece { v: [t.a, t.b, t.c], within: false };
        let (mid, r) = root.disc();
        let Some((_, near)) = nearest(&edges, mid) else { return Ok(None) };
        let close: Vec<Edge> = edges.iter().filter(|e| dist(mid, e) <= near + 2.0 * r + 1e-9).copied().collect();
        let mut open = vec![root];
        while let Some(piece) = open.pop() {
            let (mid, r) = piece.disc();
            let Some((_, d)) = nearest(&close, mid) else { continue };
            // Wholly inside the region, or wholly past the tool.
            if d > r && (d - r >= cone.radius || region.contains(mid)) {
                continue;
            }
            for q in &piece.v {
                let e = nearest(&close, flat(q)).map_or(0.0, |n| n.1);
                if e <= cone.radius + BAND && (e <= BAND || !region.contains(flat(q))) {
                    best = best.max(q.z - cone.top - cone.flank(e));
                }
            }
            let most = close.iter().map(|e| cone.most_beside(&piece.v, mid, e)).fold(f64::NEG_INFINITY, f64::max);
            if most <= enough(best) {
                continue;
            }
            if left == 0 {
                return if best > CUT { Ok(Some(best)) } else { Err(too_many()) };
            }
            left -= 1;
            open.extend(piece.halves());
        }
    }
    Ok((best > CUT).then_some(best))
}

/// A piece that goes no deeper than this needs no split.
fn enough(best: f64) -> f64 {
    if best > CUT { best + BAND } else { CUT }
}

fn too_many() -> GenError {
    GenError::Invalid(
        "the faces at the picked area are too many to judge the cut of the V-bit - use a model of only the letters as the source".into(),
    )
}

impl CarveCone {
    /// How far from the region the flank can cut a face that is `z` high.
    #[must_use]
    pub fn reach(&self, z: f64) -> f64 {
        ((z - self.top) * self.tan_half).clamp(0.0, self.radius)
    }

    /// How far the carve goes under Top at the distance `d` in the region.
    fn under(&self, d: f64) -> f64 {
        (d - SPARE).max(0.0) / self.tan_half
    }

    /// How far over Top the flank is at the distance `e` from the region.
    fn flank(&self, e: f64) -> f64 {
        (e + SPARE) / self.tan_half
    }

    /// No point of the piece about `mid` stands farther over the flank at
    /// `edge` than this.
    fn most_beside(&self, v: &[Point3; 3], mid: Point2, (a, b): &Edge) -> f64 {
        let over = v.iter().map(|q| q.z - self.top).fold(f64::NEG_INFINITY, f64::max);
        let near = foot(mid, &(*a, *b));
        let (ux, uy) = (mid.x - near.x, mid.y - near.y);
        let d = ux.hypot(uy);
        if d <= 0.0 {
            return over;
        }
        let along = |x: f64, y: f64| (x * ux + y * uy) / d;
        let line = along(a.x, a.y).max(along(b.x, b.y));
        let flank = |q: &Point3| q.z - self.top - self.flank(along(q.x, q.y) - line);
        v.iter().map(flank).fold(f64::NEG_INFINITY, f64::max).min(over)
    }

    /// How far `q` stands over the cut surface. A point outside the region
    /// is not cut. Over Top only the part of the cut under Top counts.
    fn cut_at(&self, q: &Point3, edges: &[Edge], region: &Region, within: bool) -> f64 {
        let p = flat(q);
        if !within && !region.contains(p) {
            return 0.0;
        }
        let d = nearest(edges, p).map_or(0.0, |n| n.1);
        (q.z - self.top).min(0.0) + self.under(d).min(self.depth)
    }

    /// No point of the piece stands farther over the cut surface than this.
    /// It holds for each edge of the outline; the nearest one is the tightest.
    fn most(&self, v: &[Point3; 3], edge: &Edge) -> f64 {
        let over = |f: &dyn Fn(&Point3) -> f64| v.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let deep = |q: &Point3| self.under(dist(flat(q), edge));
        let sloped = over(&|q| q.z - self.top + deep(q));
        let floor = over(&|q| (q.z - self.top).min(0.0)) + self.depth;
        sloped.min(floor).min(over(&deep))
    }
}

/// A piece of a facet. `within`: it is wholly inside the region.
struct Piece {
    v: [Point3; 3],
    within: bool,
}

impl Piece {
    /// The middle of the piece in XY, and the distance to its far corner.
    fn disc(&self) -> (Point2, f64) {
        let [a, b, c] = &self.v;
        let mid = Point2::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
        let r = self.v.iter().map(|q| (q.x - mid.x).hypot(q.y - mid.y)).fold(0.0, f64::max);
        (mid, r)
    }

    /// The two halves at the middle of the side that is longest in XY.
    fn halves(&self) -> [Piece; 2] {
        let [a, b, c] = self.v;
        let long = |p: Point3, q: Point3| (p.x - q.x).hypot(p.y - q.y);
        let (ab, bc, ca) = (long(a, b), long(b, c), long(c, a));
        let (p, q, far) = if ab >= bc && ab >= ca {
            (a, b, c)
        } else if bc >= ca {
            (b, c, a)
        } else {
            (c, a, b)
        };
        let m = Point3::new((p.x + q.x) * 0.5, (p.y + q.y) * 0.5, (p.z + q.z) * 0.5);
        [Piece { v: [p, m, far], within: self.within }, Piece { v: [m, q, far], within: self.within }]
    }
}

fn flat(q: &Point3) -> Point2 {
    Point2::new(q.x, q.y)
}

fn edges_of(region: &Region) -> Vec<Edge> {
    let mut edges = Vec::new();
    for l in region.loops() {
        let pts = l.points();
        edges.extend(pts.iter().copied().zip(pts.iter().copied().cycle().skip(1)));
    }
    edges
}

/// The edge nearest to `p`, and its distance.
fn nearest(edges: &[Edge], p: Point2) -> Option<(Edge, f64)> {
    edges.iter().map(|e| (*e, dist(p, e))).min_by(|a, b| a.1.total_cmp(&b.1))
}

fn dist(p: Point2, edge: &Edge) -> f64 {
    let q = foot(p, edge);
    (p.x - q.x).hypot(p.y - q.y)
}

/// The point of the edge that is nearest to `p`.
fn foot(p: Point2, (a, b): &Edge) -> Point2 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let len2 = ex * ex + ey * ey;
    let t = if len2 > 0.0 { (((p.x - a.x) * ex + (p.y - a.y) * ey) / len2).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + t * ex, a.y + t * ey)
}
