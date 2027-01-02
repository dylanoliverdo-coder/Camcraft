//! Implements the exact helix entry and its flat circle (#4895 step a1) from the helix formulas of public machining handbooks (Machinery's Handbook, helical interpolation; RS-274 / ISO 6983 G17 helical G2/G3).
//!
//! The rule (design `docs/design/path-kernel-k0-rev3.md` 4.4, decision 10 of
//! #4895, and `docs/decisions/4895-a1-exact-helix.md`):
//!
//! - pitch `p = pi * D * tan(a)` with the typed angle `a`, never rounded;
//! - half-turns `n = ceil((start - floor) / (p / 2))`, at least one;
//! - the helix ENDS at the end angle (where the first cut starts) and starts
//!   `n` half-turns before it, at `floor + n * p / 2`; its last depth is
//!   exactly the floor;
//! - a flat circle of two half arcs on the floor follows: end angle, end
//!   angle + 180 degrees, end angle.
//!
//! The exact form is a list of [`EntryArc`]s: one arc for each half-turn.

use crate::frame::PlanePoint;
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, Point2};
use std::f64::consts::{PI, TAU};

/// Refusal reason: an input of the helix is out of range (#4895 a1).
pub const HELIX_GEOMETRY: &str =
    "the helix needs a finite positive radius, a descent angle above 0 and below 90 degrees, a finite end angle and a start above the floor";
/// Refusal reason: the helix of the typed diameter does not fit (#4895 a1).
pub const HELIX_NO_ROOM: &str = "the helix of the typed diameter does not fit in the cutter-centre area at the start of the cut; the kernel does not make it smaller and does not fly a ramp or a plunge in its place";
/// Refusal reason: a helix wider than the tool leaves a core (#4895 a1).
pub const HELIX_CORE: &str = "the helix radius is above the flat bottom of the tool (the tool radius less its corner radius): a core of material would stand in the middle of the helix";
/// Refusal reason: the helix needs more half-turns than the limit.
pub const HELIX_TOO_LONG: &str = "the helix needs more half-turns than the kernel limit at the typed angle";

/// Refusal reason: a sampled helix move is steeper than the typed angle by
/// more than [`ANGLE_TOL`] (#4895 a1 review).
pub const HELIX_SLOPE: &str = "a sampled helix move is steeper than the typed angle by more than 0.01 degrees";

/// The tolerance of the helix angle (degrees): design 4.4, "the angle of each
/// helix move equals the typed angle within 0.01 deg".
pub const ANGLE_TOL: f64 = 0.01;
/// The largest end angle (radians, either sign) that the helix takes: the
/// angle is reduced to one turn before the half-turns are added, and a
/// larger value is refused (#4895 a1 review).
pub const MAX_END_ANGLE: f64 = 1.0e6;

/// The most half-turns of one helix (twice the old planners' 1024 turns).
pub const MAX_HELIX_HALF_TURNS: u32 = 2048;
/// The most sample points of one helix and its flat circle.
const MAX_POINTS: usize = 1 << 18;

/// One exact arc of an entry: a circle arc about `centre` with a depth that
/// changes linearly with the angle (a helical arc), or a flat arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntryArc {
    centre: Point2,
    radius: f64,
    start: f64,
    sweep: f64,
    z0: f64,
    z1: f64,
}

impl EntryArc {
    #[must_use]
    pub fn centre(&self) -> Point2 {
        self.centre
    }
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }
    /// The start angle (radians, from +X, counter-clockwise positive).
    #[must_use]
    pub fn start_angle(&self) -> f64 {
        self.start
    }
    /// The signed sweep (radians): positive is counter-clockwise (G3).
    #[must_use]
    pub fn sweep(&self) -> f64 {
        self.sweep
    }
    #[must_use]
    pub fn start_depth(&self) -> f64 {
        self.z0
    }
    #[must_use]
    pub fn end_depth(&self) -> f64 {
        self.z1
    }
    /// The point at the fraction `t` (0 to 1) of the arc.
    #[must_use]
    pub fn point(&self, t: f64) -> (Point2, f64) {
        let a = self.start + self.sweep * t;
        let z = if t >= 1.0 { self.z1 } else { self.z0 + (self.z1 - self.z0) * t };
        (Point2::new(self.centre.x + self.radius * a.cos(), self.centre.y + self.radius * a.sin()), z)
    }
    /// The descent angle of the arc (degrees above the plane; 0 when flat).
    #[must_use]
    pub fn descent_angle(&self) -> f64 {
        ((self.z0 - self.z1).abs() / (self.radius * self.sweep.abs())).atan().to_degrees()
    }
    /// The points of the arc without its start: chords within `tol`, and, on
    /// a helical arc at the angle `angle_deg`, chords no steeper than the
    /// angle plus [`ANGLE_TOL`] (a chord is shorter than its arc and drops
    /// as much: its slope is `tan(a) * d / (2 sin(d / 2))` for a chord of
    /// the angle `d`).
    fn sample(&self, tol: f64, angle_deg: f64) -> Result<Vec<PlanePoint>, Refusal> {
        let step = 2.0 * (1.0 - (tol / self.radius).min(1.0)).acos();
        let raw = (self.sweep.abs() / step.max(1e-6)).ceil();
        if !(raw.is_finite() && raw <= MAX_POINTS as f64) {
            return Err(Refusal::new(Stage::Entry, HELIX_TOO_LONG));
        }
        // `raw` is a whole number in [0, MAX_POINTS]: the cast is exact.
        let mut m = (raw as usize).max(2);
        if self.z0 != self.z1 {
            // Half the tolerance for the chord, half for the rounding.
            let limit = angle_deg + 0.5 * ANGLE_TOL;
            let ratio = if limit < 90.0 { limit.to_radians().tan() / angle_deg.to_radians().tan() } else { f64::INFINITY };
            let steep = |m: usize| {
                let d = self.sweep.abs() / m as f64;
                d / (2.0 * (0.5 * d).sin()) > ratio
            };
            while steep(m) {
                m = m.saturating_mul(2);
                if m > MAX_POINTS {
                    return Err(Refusal::new(Stage::Entry, HELIX_TOO_LONG));
                }
            }
        }
        (1..=m).map(|j| {
            let (at, z) = self.point(j as f64 / m as f64);
            PlanePoint::new(at, z)
        }).collect()
    }
}

/// The half-turns of an [`ExactHelix`] that starts at least `height` over its floor and goes down `half` in each: a whole
/// number, one or more. A caller that must know the start before the helix is made asks this one count.
#[must_use]
pub fn half_turns(height: f64, half: f64) -> f64 {
    (height / half).ceil().max(1.0)
}

/// The exact helix about one centre and its flat circle on the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct ExactHelix {
    arcs: Vec<EntryArc>,
    half_turns: u32,
    pitch: f64,
    angle: f64,
}

impl ExactHelix {
    /// The helix about `centre` of `radius`, at the typed descent angle
    /// `angle_deg`, that ends at `end_angle` (radians: the angle about the
    /// centre where the first cut starts) exactly on `floor`, and starts at
    /// or above `start_at_least` by whole half-turns. `ccw` is the hand (G3
    /// when true). No value is rounded to fit.
    pub fn new(centre: Point2, radius: f64, angle_deg: f64, end_angle: f64, start_at_least: f64, floor: f64, ccw: bool) -> Result<Self, Refusal> {
        // A helix is a path by itself: it needs no region and no plan (the Helical bore of V2).
        crate::host::check()?;
        let bad = || Refusal::new(Stage::Entry, HELIX_GEOMETRY);
        let finite = [centre.x, centre.y, radius, angle_deg, end_angle, start_at_least, floor].iter().all(|v| v.is_finite());
        if !finite
            || radius <= KERNEL_TOL
            || !(angle_deg > 0.0 && angle_deg < 90.0)
            || start_at_least <= floor + KERNEL_TOL
            || end_angle.abs() > MAX_END_ANGLE
        {
            return Err(bad());
        }
        // One turn before any half-turn is added: no half-turn collapses in
        // the rounding of a large angle.
        let end_angle = end_angle.rem_euclid(TAU);
        let pitch = PI * 2.0 * radius * angle_deg.to_radians().tan();
        let half = 0.5 * pitch;
        let raw = half_turns(start_at_least - floor, half);
        if !(raw.is_finite() && half > 0.0) {
            return Err(bad());
        }
        if raw > f64::from(MAX_HELIX_HALF_TURNS) {
            return Err(Refusal::new(Stage::Entry, HELIX_TOO_LONG).at(centre));
        }
        // `raw` is a whole number in [1, MAX_HELIX_HALF_TURNS]: the cast is exact.
        let n = raw as u32;
        let (sign, top) = (if ccw { 1.0 } else { -1.0 }, floor + f64::from(n) * half);
        let start = end_angle - sign * PI * f64::from(n);
        let mut arcs = Vec::with_capacity(n as usize + 2);
        for k in 0..n {
            let z0 = top - f64::from(k) * half;
            // The last depth is exactly the floor.
            let z1 = if k + 1 == n { floor } else { top - f64::from(k + 1) * half };
            arcs.push(EntryArc { centre, radius, start: start + sign * PI * f64::from(k), sweep: sign * PI, z0, z1 });
        }
        for k in 0..2 {
            arcs.push(EntryArc { centre, radius, start: end_angle + sign * PI * f64::from(k), sweep: sign * PI, z0: floor, z1: floor });
        }
        Ok(Self { arcs, half_turns: n, pitch, angle: angle_deg })
    }
    /// The arcs: `half_turns` helical half arcs, then the two flat half arcs.
    #[must_use]
    pub fn arcs(&self) -> &[EntryArc] {
        &self.arcs
    }
    #[must_use]
    pub fn half_turns(&self) -> u32 {
        self.half_turns
    }
    /// The pitch (depth for each whole turn).
    #[must_use]
    pub fn pitch(&self) -> f64 {
        self.pitch
    }
    /// The depth where the helix starts.
    #[must_use]
    pub fn start_depth(&self) -> f64 {
        self.arcs.first().map_or(0.0, EntryArc::start_depth)
    }
    /// The point where the helix starts.
    #[must_use]
    pub fn start_point(&self) -> Point2 {
        self.arcs.first().map_or(Point2::new(0.0, 0.0), |a| a.point(0.0).0)
    }
    /// The helical arcs only.
    #[must_use]
    pub fn helix(&self) -> &[EntryArc] {
        self.arcs.get(..self.half_turns as usize).unwrap_or(&[])
    }
    /// The flat circle only.
    #[must_use]
    pub fn flat(&self) -> &[EntryArc] {
        self.arcs.get(self.half_turns as usize..).unwrap_or(&[])
    }
    /// The sampled helix (without its start point) and the sampled flat
    /// circle (with its start point), at chords within `tol`.
    pub(super) fn sampled(&self, tol: f64) -> Result<(Vec<PlanePoint>, Vec<PlanePoint>), Refusal> {
        let mut descent = Vec::new();
        for a in self.helix() {
            descent.extend(a.sample(tol, self.angle)?);
        }
        // The shared check of each sampled move: never steeper than the
        // typed angle plus the tolerance.
        let mut from = self.arcs.first().map(|a| a.point(0.0));
        for q in &descent {
            if let Some((p, z)) = from {
                let run = (q.at().x - p.x).hypot(q.at().y - p.y);
                let deg = (z - q.depth()).abs().atan2(run).to_degrees();
                if deg.is_nan() || deg > self.angle + ANGLE_TOL {
                    return Err(Refusal::new(Stage::Entry, HELIX_SLOPE).at(q.at()));
                }
            }
            from = Some((q.at(), q.depth()));
        }
        let mut flat = Vec::new();
        if let Some(a) = self.flat().first() {
            let (at, z) = a.point(0.0);
            flat.push(PlanePoint::new(at, z)?);
        }
        for a in self.flat() {
            flat.extend(a.sample(tol, self.angle)?);
        }
        if descent.len().saturating_add(flat.len()) > MAX_POINTS {
            return Err(Refusal::new(Stage::Entry, HELIX_TOO_LONG));
        }
        Ok((descent, flat))
    }
}
