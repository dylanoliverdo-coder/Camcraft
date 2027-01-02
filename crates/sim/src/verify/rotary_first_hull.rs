//! The proof that a first turn is clear (#10108): planes about the work, and
//! the tool on the free side of one of them in each place of the turn.
//!
//! The cylinder of [`super`] holds all the work, but a flat or a
//! square bar fills little of it. A tool in the empty part of that cylinder is
//! clear, and only many small places could show it. Here the work is behind
//! planes. A piece of the tool that is in front of one plane is clear of all
//! the metal, however the bar is shaped behind it.
//!
//! This gives a proof or nothing. It never says that a tool strikes. A turn
//! that it does not prove clear is for [`super::FirstTurnLaw`] to read.
//!
//! Provenance: the supporting plane of a convex set (textbook geometry: two
//! convex bodies are apart when a plane is between them). Our own design.

use crate::geometry::{Point3, Triangle};

use super::super::rotary_geom::{add_s, cross, dot, p3, shapes, sub, unit, Shape, V3};
use super::super::probe::{Atom, Cutter, Prof};
use super::super::rotary::RotaryAxis;
use super::{FirstTurn, Reach, Stock, MOST_PLACES};

/// The planes about the line of the work, and how far they lean along it.
const ROUND: u32 = 36;
const LEANS: [f64; 5] = [-60.0, -30.0, 0.0, 30.0, 60.0];
/// A part of the turn in which no point of the tool moves more than this (mm)
/// is not halved again: the turn is then not proven.
const SMALLEST: f64 = 0.25;
/// A gap smaller than this is none: over the rounding of the numbers, mm.
const NOISE: f64 = 1e-6;

/// The work behind planes: the unit direction out of each one, and how far the
/// work goes in that direction.
pub(super) struct Hull(Vec<(V3, f64)>);

impl Hull {
    /// `axis` is the line of the work from its one end to its other end. It is
    /// work here too: the field reads each place from the line to the skin as
    /// metal, also where the work is beside its line.
    pub(super) fn of(axis: [V3; 2], dir: V3, (stock, bar): Stock<'_>, part: &[Triangle]) -> Option<Self> {
        let any = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let e1 = unit(cross(dir, any))?;
        let e2 = cross(dir, e1);
        let mut out = vec![dir, dir.map(|v| -v)];
        for k in 0..ROUND {
            let (s, c) = (std::f64::consts::TAU * f64::from(k) / f64::from(ROUND)).sin_cos();
            let square = add_s(e1.map(|v| v * c), e2, s);
            out.extend(LEANS.map(|deg: f64| add_s(square.map(|v| v * deg.to_radians().cos()), dir, deg.to_radians().sin())));
        }
        let mut planes: Vec<(V3, f64)> = out.into_iter().map(|d| (d, dot(axis[0], d).max(dot(axis[1], d)))).collect();
        for p in stock.unwrap_or(&[]).iter().chain(part).flat_map(|t| [t.a, t.b, t.c]).map(p3) {
            for (d, most) in &mut planes {
                *most = most.max(dot(p, *d));
            }
        }
        // The mesh of a declared round is inside it (#9852).
        for (d, most) in planes.iter_mut().filter(|_| bar.is_some()) {
            *most = bar.map_or(*most, |b| most.max(b.along([0.0; 3], *d).1));
        }
        planes.iter().all(|(_, most)| most.is_finite()).then_some(Self(planes))
    }

    /// Whether `piece` of the tool with its tip at `tip` is in front of one
    /// plane, also after each move of not more than `down` mm along Z and each
    /// turn of not more than `rad` about the tip.
    pub(super) fn clears(&self, piece: &Shape, tip: Point3, down: f64, rad: f64) -> bool {
        let (a, b, r) = piece.ends();
        let from_tip = |p: V3| {
            let v = sub(p, p3(tip));
            dot(v, v).sqrt()
        };
        let far = from_tip(a).max(from_tip(b));
        let (line, swing) = match piece {
            Shape::Cyl { ax, .. } => (Some(*ax), far.hypot(r) * rad),
            Shape::Sph { .. } | Shape::Nose { .. } => (None, (far + r) * rad),
        };
        self.0.iter().any(|(d, most)| {
            // A cylinder is flat at its ends: seen along its line it has no radius.
            let r = line.map_or(r, |line| r * (1.0 - dot(line, *d).powi(2)).max(0.0).sqrt());
            dot(a, *d).min(dot(b, *d)) - r - most > d[2].abs() * down + swing + NOISE
        })
    }
}

/// The middle of the part `lo` to `hi` of [`super::TurnWay::Within`], and how far
/// each axis goes from it in that part, in fractions of the travels. A part
/// has the fraction of each axis that is not stated, then the time of the
/// others.
pub(super) fn span(times: &[Option<f64>; 3], lo: &[f64; 4], hi: &[f64; 4]) -> ([f64; 3], [f64; 3]) {
    let last = times.iter().flatten().copied().fold(0.0, f64::max);
    let at = |p: &[f64; 4]| [0, 1, 2].map(|k| times[k].map_or(p[k], |own| if own > 0.0 { (p[3] * last / own).min(1.0) } else { 1.0 }));
    let (a, m, b) = (at(lo), at(&[0, 1, 2, 3].map(|i| f64::midpoint(lo[i], hi[i]))), at(hi));
    (m, [0, 1, 2].map(|k| (b[k] - m[k]).max(m[k] - a[k])))
}

/// The part `lo` to `hi` in two, across what moves the tool most (`moved`).
pub(super) fn halves(times: &[Option<f64>; 3], lo: [f64; 4], hi: [f64; 4], moved: [f64; 3]) -> [([f64; 4], [f64; 4]); 2] {
    let mut by = [0.0; 4];
    for k in 0..3 {
        by[if times[k].is_none() { k } else { 3 }] += moved[k];
    }
    let cut = (0..4).max_by(|x, y| by[*x].total_cmp(&by[*y])).unwrap_or(3);
    let (mut under, mut over) = (hi, lo);
    (under[cut], over[cut]) = (f64::midpoint(lo[cut], hi[cut]), f64::midpoint(lo[cut], hi[cut]));
    [(lo, under), (over, hi)]
}

impl Reach {
    /// Whether the tool is clear of the work at one place, by the planes.
    pub(super) fn apart(&self, tip: Point3, axis: V3) -> bool {
        self.hull.as_ref().is_some_and(|hull| shapes(&self.atoms, tip, axis, 0.0, self.pilot).iter().all(|(s, ..)| hull.clears(s, tip, 0.0, 0.0)))
    }
}

/// The proof that a first turn is clear of the work, for each place that Z, A
/// and B can be at while X and Y stand at the target. No rate and no order of
/// the axes is asked.
pub struct FirstTurnProof {
    /// The tool with the spindle housing over it, and the planes.
    pub(super) reach: Reach,
}

impl FirstTurnProof {
    /// `housing` is the spindle housing that the machine states: where it
    /// starts over the tip, its radius and its length. `None`: the work, the
    /// tool or the housing cannot be read, so nothing is proven.
    #[must_use]
    pub fn new(ax: &RotaryAxis, stock: Stock<'_>, part: &[Triangle], cutter: &Cutter, housing: Option<(f64, f64, f64)>) -> Option<Self> {
        let mut reach = Reach::new(ax, stock, part, cutter, 1.0)?.with_hull(stock, part);
        if let Some((z0, r, len)) = housing {
            let (z1, far) = (z0 + len, (z0 + len).hypot(r));
            if !(far.is_finite() && z0 >= 0.0 && r >= 0.0 && len >= 0.0) {
                return None;
            }
            reach.atoms.push(Atom { z0, z1, prof: Prof::Flat(r), cap: false, seat: false });
            reach.far = reach.far.max(far);
        }
        Some(Self { reach })
    }

    /// Whether each place of `turn` is proven clear, with no place left out: a
    /// part of the turn is halved until one plane for each piece of the tool
    /// clears the whole part. `false`: not proven, and nothing is known.
    #[must_use]
    pub fn clears(&self, turn: &FirstTurn) -> bool {
        self.clears_in(turn, MOST_PLACES)
    }

    /// [`Self::clears`] in not more than `most` parts.
    pub(super) fn clears_in(&self, turn: &FirstTurn, most: usize) -> bool {
        const ANY: [Option<f64>; 3] = [None; 3];
        let (reach, travel) = (&self.reach, self.reach.travel(turn));
        let Some(hull) = reach.hull.as_ref().filter(|_| turn.finite()) else { return false };
        let mut parts = vec![([0.0; 4], [1.0; 4])];
        for _ in 0..most {
            let Some((lo, hi)) = parts.pop() else { return true };
            let (at, by) = span(&ANY, &lo, &hi);
            let (tip, axis) = turn.place(at);
            let rad = (by[1] * turn.joints[0]).abs().to_radians() + (by[2] * turn.joints[1]).abs().to_radians();
            if shapes(&reach.atoms, tip, axis, 0.0, reach.pilot).iter().all(|(s, ..)| hull.clears(s, tip, by[0] * travel[0], rad)) {
                continue;
            }
            let moved = [0, 1, 2].map(|k| by[k] * travel[k]);
            if moved.iter().sum::<f64>() <= SMALLEST {
                return false;
            }
            parts.extend(halves(&ANY, lo, hi, moved));
        }
        false
    }
}
