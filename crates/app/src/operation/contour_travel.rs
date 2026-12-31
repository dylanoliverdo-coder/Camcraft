//! #7346: where a 2D Contour's tool really goes in its plan - the band
//! beside the wall joined with the sweep of the tool's disc along each
//! cutting move (leads, links at depth, a wide stock to leave), for the
//! stock reads of the entry and of the first level.
//! Provenance: the swept disc of a straight move is its segment grown by
//! the radius (standard computational geometry; here each segment's
//! bounding rectangle, a superset); an arc is cut into chords grown by
//! their sagitta. No vendor material.

use super::{Loop, Point2, Region};
use crate::cl::{ArcPlane, Move, MoveKind, Toolpath};

/// The largest angle one chord of an arc spans (5 degrees).
const CHORD_STEP: f64 = std::f64::consts::PI / 36.0;
/// The most chords one arc is cut into.
const MAX_CHORDS: usize = 72;

/// [`super::top_stock::contour_reach`] joined with the sweep of the tool's
/// disc along each cutting move of `path`, less the part's own footprint
/// beside a wall. A larger read only raises the material top; the plain
/// entries are still judged one by one (`top_stock::dives_into`). Inside a
/// bore, or on any failure, the band stands (the reading the generator had
/// before).
pub(super) fn reach(region: &Region, inside: bool, tool_d: f64, path: &Toolpath) -> Region {
    let band = super::top_stock::contour_reach(region, inside, tool_d);
    if inside || !(tool_d.is_finite() && tool_d > 0.0) {
        return band;
    }
    let r = tool_d * 0.5;
    let mut quads = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        sweep(m, r, &mut quads);
    }
    if quads.is_empty() {
        return band;
    }
    Region::union_all(quads)
        .and_then(|swept| swept.difference(region))
        .and_then(|swept| if band.is_empty() { Ok(swept) } else { swept.union(&band) })
        .ok()
        .filter(|reach| !reach.is_empty())
        .unwrap_or(band)
}

/// Push the rectangles that cover the disc of radius `r` swept along `m`
/// in XY. A non-finite move pushes nothing.
fn sweep(m: &Move, r: f64, out: &mut Vec<Loop>) {
    let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    let Some(arc) = m.arc.as_ref() else {
        out.extend(segment(a, b, r));
        return;
    };
    let c = arc.center;
    match arc.plane {
        ArcPlane::Xy => {
            let rad = (a.x - c.x).hypot(a.y - c.y);
            let t0 = (a.y - c.y).atan2(a.x - c.x);
            let t1 = (b.y - c.y).atan2(b.x - c.x);
            let tau = std::f64::consts::TAU;
            let mut span = if arc.ccw { (t1 - t0).rem_euclid(tau) } else { (t0 - t1).rem_euclid(tau) };
            if span <= 1e-12 {
                span = tau; // the same point: a whole circle
            }
            let n = ((span / CHORD_STEP).ceil() as usize).clamp(1, MAX_CHORDS);
            let step = span / n as f64 * if arc.ccw { 1.0 } else { -1.0 };
            let grow = r + rad * (1.0 - (step.abs() * 0.5).cos());
            let at = |k: usize| {
                let t = t0 + step * k as f64;
                Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin())
            };
            for k in 0..n {
                out.extend(segment(at(k), at(k + 1), grow));
            }
        }
        // A vertical-plane arc: its ends, grown by its radius (a superset).
        ArcPlane::Xz => out.extend(segment(a, b, r + (m.from.x - c.x).hypot(m.from.z - c.y))),
        ArcPlane::Yz => out.extend(segment(a, b, r + (m.from.y - c.x).hypot(m.from.z - c.y))),
    }
}

/// The rectangle that covers a disc of radius `r` swept from `a` to `b`:
/// the segment grown by `r` along it and across it.
fn segment(a: Point2, b: Point2, r: f64) -> Option<Loop> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if !(len.is_finite() && r.is_finite() && r > 0.0) {
        return None;
    }
    let (ux, uy) = if len > 1e-9 { (dx / len, dy / len) } else { (1.0, 0.0) };
    let (nx, ny) = (-uy, ux);
    let p = |q: Point2, s: f64, t: f64| Point2::new(q.x + (ux * s + nx * t) * r, q.y + (uy * s + ny * t) * r);
    Loop::new(vec![p(a, -1.0, -1.0), p(b, 1.0, -1.0), p(b, 1.0, 1.0), p(a, -1.0, 1.0)]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::Move;
    use crate::geometry::Point3;

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
        let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
        Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
    }

    fn covers(reach: &Region, x: f64, y: f64) -> bool {
        !reach.intersect(&square(x - 0.01, y - 0.01, x + 0.01, y + 0.01)).expect("clip").is_empty()
    }

    #[test]
    fn a_lead_off_the_band_is_read_and_a_diagonal_move_reads_no_far_corner() {
        let part = square(-10.0, -10.0, 10.0, 10.0);
        let feed = |a: (f64, f64), b: (f64, f64)| Move::new(MoveKind::Feed, Point3::new(a.0, a.1, 0.0), Point3::new(b.0, b.1, 0.0), Some(100.0));
        let mut path = Toolpath::new(vec![feed((30.0, -13.0), (10.0, -13.0)), feed((10.0, -13.0), (-10.0, -13.0))]);
        let reach = reach(&part, false, 6.0, &path);
        assert!(covers(&reach, 28.0, -13.0), "the lead's start is read");
        assert!(!covers(&reach, 0.0, 0.0), "the part's own footprint is not");
        path.moves = vec![feed((13.0, -10.0), (-10.0, 13.0))];
        let reach = super::reach(&part, false, 6.0, &path);
        assert!(covers(&reach, 12.0, -8.0), "the diagonal's own sweep off the part is read");
        // Off the band (7.8 mm from the part's corner), inside the move's
        // bounding box, 22 mm from the move itself.
        assert!(!covers(&reach, 15.5, 15.5), "the far corner of its bounding box is not");
    }

    #[test]
    fn inside_a_bore_the_region_stands() {
        let bore = square(-10.0, -10.0, 10.0, 10.0);
        let path = Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(50.0, 0.0, 0.0), Point3::new(60.0, 0.0, 0.0), Some(100.0))]);
        let reach = reach(&bore, true, 6.0, &path);
        assert!(!covers(&reach, 55.0, 0.0) && covers(&reach, 0.0, 0.0));
    }
}
