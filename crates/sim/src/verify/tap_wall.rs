//! The walls that a tap's thread does not own (#10189): on the axis of a tapped hole, the facets that stand nearer than the wall of that hole - a smaller lower (or upper) bore of a stepped hole. Our own geometry (plan distance and chord sagitta about the axis) on the common tapping practice that a tap cuts its thread into the one hole drilled for it; no vendor source.
//!
//! A tap is judged at its thread's core, because the ring from the core to
//! the major diameter is the thread that it cuts. That reading is right on
//! the wall of the tapped hole only. In a smaller hole on the same axis the
//! same ring is part metal, also where the core fits the smaller hole.
//!
//! The one rule: metal inside the wall of the tapped hole never supplies its
//! own excuse. Only what is proven round by itself says how deep a side of the
//! wall may stand, and what is not proven holds the post.
//!
//! The wall of the hole is one circle, read from the MODEL
//! ([`super::tap_ring`]): the round wall on the declared radius, else the
//! widest one between the entry and the floor of the hole that the thread can
//! meet. A point nearer to the axis than that circle is of the wall in one case
//! only: it stands behind a PROVEN side ([`proven`]), at the height of that side.
//! A wall with a different radius, a flat, a slot, a polygon and a hole beside
//! the axis have no such side.
//!
//! A record as wide as the narrowest place that the tap passes names that
//! place as the tapped hole ([`narrowest`]). So each hold has a way out: the
//! user says that the narrow place is the one to tap.

use super::hole_wall::{WALL_SAG, nearest};
use super::swept::seg_dist;
use super::tap_ring::{AXIS_OFF, FIT_TOL, Ring, Side, cover, median, rings};
use crate::geometry::Triangle;

/// How much nearer than the hole's own wall a facet may stand and still be
/// that wall, mm: the gouge tolerance's size, far over the rounding of an
/// STL vertex.
pub(super) const WALL_TOL: f64 = 0.01;

/// How far a facet's normal may lean out of the plane square to the axis
/// and still be a wall (sine of the lean).
pub(super) const WALL_NZ: f64 = 0.1;

/// The sagitta of a side of a 12-gon, as a share of its radius. A coarser
/// polygon is not read as a round hole.
const COARSEST: f64 = 0.0341;

/// The sagitta of a side of an 18-gon, as a share of its radius: the coarsest
/// mesh of a circle that is fine by itself. A hexagon, a 12-gon or a 16-gon is
/// not.
const FINE: f64 = 0.0153;

/// The part of the circle that the sides of the wall at one height cover, so
/// that they are a round wall there, degrees. A pocket or a slot can take the
/// rest. A short slot has a few sides near the circle, and covers less.
const LEAST_ROUND: usize = 90;

/// The same for a mesh that is coarser than the finest one on the circle.
const LEAST_OTHER: usize = 180;

/// Two sides that turn less than this against each other are parallel (sine).
const SAME_WAY: f64 = 0.005;

/// Two radii nearer than this are one, mm.
const SAME_R: f64 = 1e-3;

/// One tapped hole, in the frame of the facets with its axis along Z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TappedHole {
    pub xy: [f64; 2],
    /// Declared radius, mm.
    pub radius: f64,
    /// Major radius of the tap, mm: a wider wall is not threaded.
    pub thread_radius: f64,
    pub entry_z: f64,
    pub floor_z: f64,
    /// The lowest Z that the tap reaches in the hole, mm.
    pub bottom_z: f64,
}

/// The wall that the thread owns: a circle, and the proven sides of its mesh.
struct Own {
    c: [f64; 2],
    r: f64,
    sides: Vec<Proven>,
}

/// A side that is proven to be of the mesh of the circle: the metal behind its
/// line, at its height, is the hole's own wall.
struct Proven {
    n: [f64; 2],
    /// How far its line stands from the axis, mm.
    d: f64,
    z: [f64; 2],
    /// How deep the sides at this height stand in the circle, mm.
    deep: f64,
}

fn corners(f: &Triangle) -> [[f64; 3]; 3] {
    [[f.a.x, f.a.y, f.a.z], [f.b.x, f.b.y, f.b.z], [f.c.x, f.c.y, f.c.z]]
}

/// The lowest and the highest corner.
fn span(t: &[[f64; 3]; 3]) -> [f64; 2] {
    [t[0][2].min(t[1][2]).min(t[2][2]), t[0][2].max(t[1][2]).max(t[2][2])]
}

/// Whether the facet stands parallel to the axis: it leans in or out by the
/// tolerance or less over its own height.
fn is_upright(t: &[[f64; 3]; 3]) -> bool {
    let p = |k: usize| crate::geometry::Point3::new(t[k][0], t[k][1], t[k][2]);
    let n = (p(1) - p(0)).cross(p(2) - p(0));
    let [lo, hi] = span(t);
    hi > lo && (hi - lo) * n.z.abs() <= WALL_TOL * n.x.hypot(n.y)
}

fn is_wall(f: &Triangle) -> bool {
    let n = (f.b - f.a).cross(f.c - f.a);
    let len = n.dot(n).sqrt();
    len > 1e-12 && n.z.abs() <= WALL_NZ * len
}

impl TappedHole {
    fn readable(&self) -> bool {
        let read = [self.xy[0], self.xy[1], self.radius, self.thread_radius, self.entry_z, self.floor_z, self.bottom_z];
        read.iter().all(|v| v.is_finite()) && self.radius > 0.0
    }

    /// The hole's own wall on the facets near it (module doc). `None` where the
    /// record names the narrowest place that the tap passes: nothing is inside.
    fn own_wall(&self, near: &[&Triangle]) -> Option<Own> {
        if (narrowest(self.xy, self.bottom_z, near) - self.radius).abs() <= WALL_TOL {
            return None;
        }
        // A wall under the end of the tap is not cut: it names nothing.
        let top = |f: &Triangle| f.a.z.max(f.b.z).max(f.c.z);
        let every: Vec<&Triangle> = near.iter().copied().filter(|f| is_wall(f) && top(f) > self.bottom_z + WALL_TOL).collect();
        let end = self.floor_z.max(self.bottom_z);
        let walls = every.iter().copied().filter(|f| top(f) > end + WALL_TOL && f.a.z.min(f.b.z).min(f.c.z) < self.entry_z - WALL_TOL);
        // The widest wall that the thread can meet, never the narrowest: of
        // two holes the narrow one is the metal that must hold the post.
        let reach = self.reach();
        let on = |r: f64| (r - self.radius).abs() <= WALL_TOL;
        let read = rings(walls, self.xy, reach);
        let named = read.iter().filter(|w| w.r <= reach && is_round(w)).reduce(|a, b| {
            let first = match (on(a.r), on(b.r)) {
                (true, false) => true,
                (false, true) => false,
                _ if (a.r - b.r).abs() > SAME_R => a.r > b.r,
                _ => a.cover >= b.cover,
            };
            if first { a } else { b }
        });
        let all = rings(every.iter().copied(), self.xy, reach);
        // Where no round wall stands in the span (the plate over the floor is
        // away, or it has a wide counterbore only), the declared radius is the
        // wall, on the axis of the hole under the floor.
        let (c, r) = named.map(|w| (w.c, w.r)).unwrap_or_else(|| {
            let under = all.iter().filter(|o| o.r >= self.radius - WALL_TOL).reduce(|a, b| if a.r <= b.r { a } else { b });
            under.map_or((self.xy, self.radius), |o| (o.c, self.radius.min(o.r)))
        });
        Some(Own { c, r, sides: proven(c, r, &all) })
    }

    /// The widest radius that the thread can meet, mm.
    fn reach(&self) -> f64 {
        self.radius.max(self.thread_radius) + WALL_TOL
    }

    /// The facets of `model` whose box in plan comes near the hole.
    fn near<'a>(&self, model: impl Iterator<Item = &'a Triangle>) -> Vec<&'a Triangle> {
        let far = self.reach() + WALL_SAG + 2.0 * AXIS_OFF;
        let [x, y] = self.xy;
        let meets = |a: f64, b: f64, c: f64, at: f64| a.min(b).min(c) <= at + far && a.max(b).max(c) >= at - far;
        model.filter(|f| meets(f.a.x, f.b.x, f.c.x, x) && meets(f.a.y, f.b.y, f.c.y, y)).collect()
    }
}

/// Whether a wall can be a round hole by itself: its sides are those of a 12-gon
/// or finer.
fn is_round(w: &Ring) -> bool {
    median(w.chords.iter().map(|s| s.sag(w.c)).collect()) <= COARSEST * w.r
}

/// The nearest distance from the axis `xy` to the metal over `bottom_z`, mm:
/// how wide a pin on that axis can go down to there. Infinite with no metal.
fn narrowest(xy: [f64; 2], bottom_z: f64, near: &[&Triangle]) -> f64 {
    let floor = bottom_z + WALL_TOL;
    let read = near.iter().map(|f| corners(f)).filter(|t| t.iter().flatten().all(|v| v.is_finite()));
    read.map(|t| {
        // The part of the facet over the floor: three corners, or four.
        let mut over: Vec<[f64; 3]> = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a[2] >= floor {
                over.push(a);
            }
            if (a[2] >= floor) != (b[2] >= floor) {
                let u = (floor - a[2]) / (b[2] - a[2]);
                over.push([a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1]), floor]);
            }
        }
        (2..over.len()).map(|k| nearest(&[over[0], over[k - 1], over[k]], xy)).fold(f64::INFINITY, f64::min)
    })
    .fold(f64::INFINITY, f64::min)
}

/// The sides of the walls `all` that are proven to be the mesh of the circle
/// `c`, `r`. Each of these is true for such a side:
///
/// 1. Its corners stand on that circle, and not outside it. A polygon that is
///    drawn by its flats has its corners farther out.
/// 2. It is as deep as most sides at its height. One flat among finer sides (a
///    D) is not.
/// 3. The sides at its height are a mesh of the circle: they are fine by
///    themselves ([`FINE`]), or they go on in the planes of the wall at its
///    fullest height. No shape says if 16 sides are a coarse mesh or a polygon,
///    so they are the wall only where the whole hole is that one prism.
/// 4. The sides at its height go round the axis ([`LEAST_ROUND`]).
///
/// A wider round wall on the axis has its corners outside the circle, and its
/// sides can stand inside it. They are proven in one case: the wall has the mesh
/// of the tapped hole, side for side (each side parallel to one of the tapped
/// hole, with the same turn from corner to corner, and farther out).
fn proven(c: [f64; 2], r: f64, all: &[Ring]) -> Vec<Proven> {
    struct On<'a> {
        s: &'a Side,
        sag: f64,
        whole: bool,
    }
    let on: Vec<On> = all
        .iter()
        .map(|o| (o, (o.c[0] - c[0]).hypot(o.c[1] - c[1])))
        .flat_map(|(o, off)| {
            let near = o.chords.iter().filter(move |s| off + (s.r - r).abs() <= WALL_TOL);
            near.map(|s| On { s, sag: s.sag(o.c), whole: s.is_whole(o.c) })
        })
        .collect();
    let beside = |s: &Side, o: &Side| s.z[1].min(o.z[1]) - s.z[0].max(o.z[0]) > 1e-6;
    let deep: Vec<f64> = on.iter().map(|s| median(on.iter().filter(|o| o.whole && beside(s.s, o.s)).map(|o| o.sag).collect())).collect();
    let round: Vec<usize> = on.iter().map(|s| cover(&on.iter().map(|o| o.s).filter(|o| beside(s.s, o)).collect::<Vec<_>>(), c)).collect();
    let finest = on.iter().zip(&deep).filter(|(o, _)| o.whole).map(|(_, d)| *d).fold(f64::INFINITY, f64::min);
    // The fullest height, and the highest one of two.
    let full = (0..on.len()).filter(|&k| on[k].whole).max_by(|&a, &b| (round[a].cmp(&round[b])).then(on[a].s.z[1].total_cmp(&on[b].s.z[1])));
    let planes: Vec<([f64; 2], f64)> = full.map_or_else(Vec::new, |k| on.iter().filter(|o| beside(on[k].s, o.s)).map(|o| o.s.line(c)).collect());
    let goes_on = |s: &Side| {
        let off = |q: [f64; 2], (n, d): &([f64; 2], f64)| (n[0] * (q[0] - c[0]) + n[1] * (q[1] - c[1]) - d).abs();
        planes.iter().any(|l| off(s.a, l) <= FIT_TOL && off(s.b, l) <= FIT_TOL)
    };
    let mut out = Vec::new();
    for (k, o) in on.iter().enumerate() {
        let (deep, around) = (deep[k], round[k]);
        let as_fine = deep <= finest + FIT_TOL;
        let fine = deep <= WALL_SAG.min(FINE * r) && (as_fine || ((o.s.r - r).abs() <= FIT_TOL && around >= LEAST_OTHER));
        let mesh = fine || (as_fine && deep <= COARSEST * r && goes_on(o.s));
        if o.sag <= deep + FIT_TOL && mesh && around >= LEAST_ROUND {
            let (n, d) = o.s.line(c);
            out.push(Proven { n, d, z: o.s.z, deep });
        }
    }
    let Some(full) = full else { return out };
    let share = deep[full] / r;
    if share > COARSEST {
        return out;
    }
    for o in all.iter().filter(|o| o.r > r && (o.c[0] - c[0]).hypot(o.c[1] - c[1]) <= WALL_TOL) {
        for s in o.chords.iter().filter(|s| s.r > r + WALL_TOL) {
            let (n, d) = s.line(c);
            let twin = |(m, at): &([f64; 2], f64)| (n[0] * m[1] - n[1] * m[0]).abs() <= SAME_WAY && n[0] * m[0] + n[1] * m[1] > 0.0 && d >= *at - FIT_TOL;
            let sag = s.sag(o.c);
            if (sag / s.r - share).abs() * r <= FIT_TOL && planes.iter().any(twin) {
                let with: Vec<&Side> = o.chords.iter().filter(|q| beside(s, q)).collect();
                if cover(&with, c) >= LEAST_OTHER {
                    out.push(Proven { n, d, z: s.z, deep: (r - d).max(0.0) });
                }
            }
        }
    }
    out
}

impl Own {
    /// Whether the facet `t` stands inside this wall: a point of it is nearer
    /// than the circle, and not behind a proven side at its height. So the mesh
    /// of the hole, and what cuts into it (a pocket, a cross bore), is not inside.
    fn has_inside(&self, t: &[[f64; 3]; 3]) -> bool {
        let near = nearest(t, self.c);
        let limit = self.r - WALL_TOL;
        if near >= limit {
            return false;
        }
        let p = t.map(|p| [p[0] - self.c[0], p[1] - self.c[1]]);
        let edges = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])].map(|(a, b)| (a, b, seg_dist([0.0, 0.0], a, b)));
        if edges.iter().all(|e| near < e.2 - 1e-9) {
            return true; // a lid over the axis
        }
        // A side is the wall at its own height only: a coarse side over or under
        // a smaller hole does not speak for it. A cone or a floor starts at the
        // end of a side, so it only has to touch it.
        let [lo, hi] = span(t);
        let shared = if is_upright(t) { 1e-6 } else { -1e-6 };
        let here: Vec<&Proven> = self.sides.iter().filter(|s| s.z[1].min(hi) - s.z[0].max(lo) > shared).collect();
        let deepest = here.iter().map(|s| s.deep).fold(0.0, f64::max) + FIT_TOL;
        let on_circle = |q: [f64; 2]| (q[0].hypot(q[1]) - self.r).abs() <= WALL_TOL;
        edges.iter().any(|&(a, b, low)| {
            if low >= limit {
                return false;
            }
            // A chord between two corners of the wall, no deeper than its sides:
            // the diagonal of a leaning pair of triangles.
            if on_circle(a) && on_circle(b) && self.r - low <= deepest {
                return false;
            }
            // The part of the edge in the circle is one piece, and the metal
            // behind each side is convex. So its two ends say it.
            let Some((q, w)) = within(a, b, limit) else { return false };
            let behind = |s: &&Proven, q: [f64; 2]| s.n[0] * q[0] + s.n[1] * q[1] >= s.d - FIT_TOL && q[0].hypot(q[1]) >= self.r - s.deep - WALL_TOL;
            !here.iter().any(|s| behind(s, q) && behind(s, w))
        })
    }
}

/// The two ends of the part of the segment `a`-`b` in the circle `r` about the
/// origin.
fn within(a: [f64; 2], b: [f64; 2], r: f64) -> Option<([f64; 2], [f64; 2])> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let len = e[0].hypot(e[1]);
    if len <= 1e-12 {
        return Some((a, a));
    }
    let u = [e[0] / len, e[1] / len];
    let mid = -(a[0] * u[0] + a[1] * u[1]);
    let foot = [a[0] + mid * u[0], a[1] + mid * u[1]];
    let half = (r * r - foot[0] * foot[0] - foot[1] * foot[1]).max(0.0).sqrt();
    let (from, to) = ((mid - half).max(0.0), (mid + half).min(len));
    let at = |k: f64| [a[0] + k * u[0], a[1] + k * u[1]];
    (from <= to).then(|| (at(from), at(to)))
}

/// The facets of `judged` that stand inside the wall of one of the tapped
/// `holes`: metal that the thread of that hole does not own. The wall is
/// read on `model`, all the bodies that can draw it. A facet or a hole that
/// is not finite owns nothing here: the solid law refuses it by name.
#[must_use]
pub fn inside_the_tapped_wall(holes: &[TappedHole], model: &[&[Triangle]], judged: &[Triangle]) -> Vec<Triangle> {
    let read = |h: &TappedHole| h.own_wall(&h.near(model.iter().flat_map(|m| m.iter()))).map(|own| (*h, own));
    let owns: Vec<(TappedHole, Own)> = holes.iter().filter(|h| h.readable()).filter_map(read).collect();
    judged
        .iter()
        .filter(|f| {
            let t = corners(f);
            // The tap does not reach a facet under its end.
            let meets = |h: &TappedHole| span(&t)[1] > h.bottom_z + WALL_TOL && !h.near([*f].into_iter()).is_empty();
            t.iter().flatten().all(|v| v.is_finite()) && owns.iter().any(|(h, own)| meets(h) && own.has_inside(&t))
        })
        .cloned()
        .collect()
}

/// The diameter of the narrowest place of `model` that the tap passes in the
/// hole, mm: a record with this diameter names that place as the tapped hole,
/// and nothing stands inside it. `None` where metal closes the hole.
#[must_use]
pub fn narrowest_width(hole: &TappedHole, model: &[&[Triangle]]) -> Option<f64> {
    if !hole.readable() {
        return None;
    }
    let r = narrowest(hole.xy, hole.bottom_z, &hole.near(model.iter().flat_map(|m| m.iter())));
    (r.is_finite() && r > 0.0).then_some(2.0 * r)
}

#[cfg(test)]
#[path = "tap_shape_tests.rs"]
mod shape_tests;
#[cfg(test)]
#[path = "tap_ring_tests.rs"]
mod ring_tests;
#[cfg(test)]
#[path = "tap_wall_tests.rs"]
mod tests;
