//! #8946: is each way straight down of a path open for the whole end of the tool?
//!
//! The rapid law reads the disc of the tool at points, so a sliver of stock between two of them has no finding. This reads the
//! whole disc: a square under the tool is clear where one cut before the way down took all of it, down to the end of the tool there,
//! or where the program ahead surely did ([`super::drill_prior::PriorCell::sure`]). Else the square is split. One that is still not
//! clear at [`LEAF`] closes the way. So a hair of stock at the rim closes it too, where the stock is a box. The stock of a model is
//! read at the centres of the cells, so a rib between two centres is not seen here; the rapid law reads the faces of the model.
//!
//! Provenance: plane geometry of a flat end mill and a bull-nose; no vendor material consulted.

use super::fixture_route::rapid_runs;
use super::lifted_links::Lifts;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// The smallest half side of a square (mm).
const LEAF: f64 = 0.002;
/// How far a chord can stand off its arc (mm).
const SAG: f64 = 0.001;
/// The same place, the same height (mm).
const SAME: f64 = 1e-6;

/// A straight cut: its two ends, the height of the higher one, and how far the true move can stand off it.
struct Cut {
    of: usize,
    a: Point2,
    b: Point2,
    z: f64,
    off: f64,
}

/// One way down to `at`, and what can have opened it.
struct Way<'a> {
    at: Point3,
    near: Vec<&'a Cut>,
    ahead: Option<&'a Dexel>,
    tool: &'a Lifts,
}

/// Whether each rapid of `path` that ends under the top of the stock comes down an open column. `ahead`: what the program ahead
/// surely left.
pub(super) fn all_open(path: &Toolpath, tool: &Lifts, ahead: Option<&Dexel>) -> bool {
    let cuts = cuts(path);
    rapid_runs(path).into_iter().all(|(i, j)| {
        let Some(at) = path.moves.get(j).map(|m| m.to) else { return false };
        let near = |k: &&Cut| k.z <= at.z + tool.corner + SAME && point_segment_distance(xy(at), k.a, k.b) < 2.0 * tool.radius;
        at.z >= tool.stock_top || Way { at, near: cuts.iter().take_while(|k| k.of < i).filter(near).collect(), ahead, tool }.open()
    })
}

fn cuts(path: &Toolpath) -> Vec<Cut> {
    let mut cuts = Vec::new();
    for (of, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
        let mut cut = |a: Point3, b: Point3, off| cuts.push(Cut { of, a: xy(a), b: xy(b), z: a.z.max(b.z), off });
        let mut off = 0.0;
        if m.arc.is_some() {
            cut(m.from, m.from, 0.0);
            cut(m.to, m.to, 0.0);
            off = SAG;
        }
        m.segments3(SAG).into_iter().for_each(|(a, b)| cut(a, b, off));
    }
    cuts
}

impl Way<'_> {
    fn open(&self) -> bool {
        let stood = |k: &&Cut| k.z <= self.at.z + SAME && point_segment_distance(xy(self.at), k.a, k.b) + k.off <= SAME;
        self.near.iter().any(stood) || self.clear(xy(self.at), self.tool.radius)
    }

    /// The square of half side `h` about `q`.
    fn clear(&self, q: Point2, h: f64) -> bool {
        let half = h * std::f64::consts::SQRT_2;
        let rho = (q.x - self.at.x).hypot(q.y - self.at.y) - half;
        let end = self.at.z + self.rise(rho) + SAME;
        let taken = |k: &&Cut| {
            let far = point_segment_distance(q, k.a, k.b) + half + k.off;
            far <= self.tool.radius && k.z + self.rise(far) <= end
        };
        if rho >= self.tool.radius || self.ahead.is_some_and(|d| top(d, q, h) <= end) || self.near.iter().any(taken) {
            return true;
        }
        let h = h / 2.0;
        h >= LEAF && [(-h, -h), (h, -h), (-h, h), (h, h)].iter().all(|(x, y)| self.clear(Point2::new(q.x + x, q.y + y), h))
    }

    /// How far the end of the tool stands over its tip at `rho` from the axis.
    fn rise(&self, rho: f64) -> f64 {
        let c = self.tool.corner;
        let t = (rho - (self.tool.radius - c)).clamp(0.0, c);
        c - (c * c - t * t).sqrt()
    }
}

/// The highest column of `d` that a square meets. No stock stands outside the grid; a cast stops at 0.
fn top(d: &Dexel, q: Point2, h: f64) -> f64 {
    let cells = |v: f64, o: f64| (((v - h - o) / d.cell).floor() as usize, ((v + h - o) / d.cell).floor() + 1.0);
    let ((x0, x1), (y0, y1)) = (cells(q.x, d.x0), cells(q.y, d.y0));
    let (z, unread) = d.rect_top(x0, x1 as usize, y0, y1 as usize);
    if unread { f64::INFINITY } else { z }
}

fn xy(p: Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

#[cfg(test)]
#[path = "way_down_tests.rs"]
mod tests;
