//! What a laid round bar leaves of a body that is stated in its place (#9264).
//!
//! The clip to a laid bar (`clip_columns_under`) lowers the stock to the round
//! top of that bar, and only inside its outline seen from +Z. The space under
//! that round top is convex, and so is the space over the round underside. So a
//! body stands out of one of them exactly where a corner of its facets does,
//! after the facets are cut at the outline.
//!
//! The distance from the axis is the measure. A difference in Z is not: at the
//! side of the bar the round is vertical, so a thin strip has a large one.
//!
//! Provenance: our own design; plain circle geometry and the published
//! Sutherland-Hodgman polygon clip (1974). No vendor material consulted.

use crate::geometry::{Point3, Triangle};

/// What is nearer to the edge of the outline than this is not inside it, mm. A
/// block that only touches the side of the bar lost nothing.
const EDGE: f64 = 1e-3;

/// A round bar that lies on its side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidBar {
    start: Point3,
    /// The direction of the axis, seen from +Z.
    along: [f64; 2],
    length: f64,
    radius: f64,
    /// The height of the axis. The two are equal but for the noise of a turn.
    low: f64,
    high: f64,
}

impl LaidBar {
    /// The bar with its axis from `a` to `b`; `None` for one that stands.
    #[must_use]
    pub fn between(a: Point3, b: Point3, radius: f64) -> Option<Self> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if !(a.is_finite() && b.is_finite() && radius.is_finite()) || length <= (b.z - a.z).abs() {
            return None;
        }
        let along = [dx / length, dy / length];
        Some(Self { start: a, along, length, radius, low: a.z.min(b.z), high: a.z.max(b.z) })
    }

    /// The place of `p` across the axis, seen from +Z.
    fn across(&self, p: Point3) -> f64 {
        (p.y - self.start.y) * self.along[0] - (p.x - self.start.x) * self.along[1]
    }

    /// The part of a facet inside the outline of the bar.
    fn inside(&self, f: &Triangle) -> Vec<Point3> {
        let long = |p: Point3| (p.x - self.start.x) * self.along[0] + (p.y - self.start.y) * self.along[1];
        let side = self.radius - EDGE;
        let cut = clip(&[f.a, f.b, f.c], |p| side - self.across(p));
        let cut = clip(&cut, |p| side + self.across(p));
        let cut = clip(&cut, |p| long(p) - EDGE);
        clip(&cut, |p| self.length - EDGE - long(p))
    }

    /// How far the body stands out over the round top, from the round side; 0
    /// where the clip to this bar takes nothing of it.
    #[must_use]
    pub fn out_over(&self, body: &[Triangle]) -> f64 {
        let corners = body.iter().flat_map(|f| self.inside(f)).filter(|p| p.z > self.low);
        corners.map(|p| self.across(p).hypot(p.z - self.low) - self.radius).fold(0.0, f64::max)
    }

    /// A height that no part of the body over the round top is under; `None`
    /// where the body is outside the outline.
    #[must_use]
    pub fn lost_from(&self, body: &[Triangle]) -> Option<f64> {
        let corners = body.iter().flat_map(|f| self.inside(f));
        let (far, bottom) =
            corners.fold((0.0_f64, f64::INFINITY), |(far, z), p| (far.max(self.across(p).abs()), z.min(p.z)));
        let half = (self.radius * self.radius - far * far).max(0.0).sqrt();
        bottom.is_finite().then(|| bottom.max(self.low + half))
    }

    /// How far the part of the body over `from` stands out under the round
    /// underside, from the round side. A column of the body that goes through
    /// `from` starts there, so a facet under `from` is read at `from`.
    #[must_use]
    pub fn out_under(&self, body: &[Triangle], from: f64) -> f64 {
        let mut out = 0.0_f64;
        for f in body {
            let cut = self.inside(f);
            for p in clip(&cut, |p| p.z - from).into_iter().chain(clip(&cut, |p| from - p.z)) {
                let down = self.high - p.z.max(from);
                if down > 0.0 {
                    out = out.max(self.across(p).hypot(down) - self.radius);
                }
            }
        }
        out
    }
}

/// The part of a convex polygon where `keep` is not negative. `keep` is linear.
fn clip(poly: &[Point3], keep: impl Fn(Point3) -> f64) -> Vec<Point3> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (a, b) = (keep(*p), keep(*q));
        if a >= 0.0 {
            out.push(*p);
        }
        if (a >= 0.0) != (b >= 0.0) {
            let t = a / (a - b);
            out.push(Point3::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t, p.z + (q.z - p.z) * t));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cube;

    /// A bar of 20 mm, 80 mm long, with its axis at Z10, in the direction `turn`
    /// (degrees from +X).
    fn bar(turn: f64) -> LaidBar {
        let (s, c) = turn.to_radians().sin_cos();
        let end = |t: f64| Point3::new(c * t, s * t, 10.0);
        LaidBar::between(end(-40.0), end(40.0), 10.0).expect("it lies")
    }

    /// A block across the axis from `y.0` to `y.1`, turned as the bar.
    fn block(turn: f64, x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Vec<Triangle> {
        let (s, c) = turn.to_radians().sin_cos();
        let p = |q: Point3| Point3::new(q.x * c - q.y * s, q.x * s + q.y * c, q.z);
        let facets = cube(Point3::new(x.0, y.0, z.0), Point3::new(x.1, y.1, z.1)).facets.to_vec();
        facets.iter().map(|f| Triangle::new(p(f.a), p(f.b), p(f.c))).collect()
    }

    const TURNS: [f64; 5] = [0.0, 90.0, 180.0, 270.0, 33.0];
    const LONG: (f64, f64) = (-40.0, 40.0);

    #[test]
    fn a_block_is_out_over_the_round_top_where_a_corner_is() {
        for turn in TURNS {
            for (what, x, y, z, out) in [
                ("as wide as the bar", LONG, (-10.0, 10.0), (0.0, 20.0), 4.141),
                ("up to the axis", LONG, (-10.0, 10.0), (0.0, 10.0), 0.0),
                ("wider and longer", (-60.0, 60.0), (-30.0, 30.0), (0.0, 20.0), 4.141),
                ("narrow, in the round", LONG, (-4.0, 4.0), (0.0, 19.0), 0.0),
                ("narrow, out of the round", LONG, (-4.0, 4.0), (0.0, 19.5), 0.308),
                ("beside the bar", LONG, (10.0, 20.0), (0.0, 30.0), 0.0),
                ("past its end", (40.0, 60.0), (-10.0, 10.0), (0.0, 30.0), 0.0),
                ("a small one over the apex", (-1.0, 1.0), (-1.0, 1.0), (0.0, 21.0), 1.045),
            ] {
                let got = bar(turn).out_over(&block(turn, x, y, z));
                assert!((got - out).abs() < 1e-3, "{what}, turned {turn}: {got}");
            }
        }
    }

    #[test]
    fn the_lost_part_starts_on_the_round_top_or_at_the_bottom_of_the_block() {
        for turn in TURNS {
            for (y, z, from) in [
                ((-9.0, 9.0), (0.0, 30.0), Some(14.359)),
                ((-6.0, 3.0), (0.0, 30.0), Some(18.0)),
                ((-6.0, 6.0), (25.0, 30.0), Some(25.0)),
                ((12.0, 20.0), (0.0, 30.0), None),
            ] {
                let got = bar(turn).lost_from(&block(turn, LONG, y, z));
                let same = got.zip(from).is_some_and(|(a, b)| (a - b).abs() < 1e-3) || (got.is_none() && from.is_none());
                assert!(same, "{y:?} {z:?}, turned {turn}: {got:?}");
            }
        }
    }

    /// The last row has no facet between `from` and the axis in the outline: the
    /// block goes past the bar on each side.
    #[test]
    fn a_block_is_out_under_the_round_underside_over_a_height() {
        for turn in TURNS {
            for (what, x, y, z, from, out) in [
                ("from the bottom", LONG, (-10.0, 10.0), (0.0, 30.0), 0.0, 4.141),
                ("from the axis", LONG, (-10.0, 10.0), (0.0, 30.0), 10.0, 0.0),
                ("narrow, from 1 mm", LONG, (-4.0, 4.0), (0.0, 30.0), 1.0, 0.0),
                ("narrow, from 0.5 mm", LONG, (-4.0, 4.0), (0.0, 30.0), 0.5, 0.308),
                ("a large block, from 5 mm", (-60.0, 60.0), (-30.0, 30.0), (-5.0, 30.0), 5.0, 1.179),
            ] {
                let got = bar(turn).out_under(&block(turn, x, y, z), from);
                assert!((got - out).abs() < 1e-3, "{what}, turned {turn}: {got}");
            }
        }
    }

    #[test]
    fn a_standing_bar_and_a_point_that_is_no_number_are_no_laid_bar() {
        let up = Point3::new(0.0, 0.0, 80.0);
        assert_eq!(LaidBar::between(Point3::ZERO, up, 10.0), None);
        assert_eq!(LaidBar::between(Point3::ZERO, Point3::ZERO, 10.0), None);
        assert_eq!(LaidBar::between(Point3::new(f64::NAN, 0.0, 0.0), up, 10.0), None);
        assert_eq!(LaidBar::between(Point3::ZERO, Point3::new(80.0, 0.0, 0.0), f64::INFINITY), None);
    }
}
