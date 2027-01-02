//! The flute of a rotary cut against the finished part (#7575), beside the
//! radial field law ([`super::rotary`]). That law uses the flute to carve
//! the standing stock and judges the shank, the holder and the rapids; it
//! never asks whether the flute itself stands in the part. This pass asks
//! only that, and only adds: every finding of the field law stands as it is
//! ([`add_flute_hits`]).
//!
//! **The rule.** On each sample of a cutting move the flute SHRUNK by the
//! budget ([`Shape::shrunk`]) must meet no stretch of a ray that stands in
//! the part ([`Solids`]). Where it does, the flute is more than the budget
//! deep along the face's own normal, whatever face it is (a plane at any
//! angle to the ray, a concave corner, a keyway's wall with the open slot
//! before it, a wall normal to the axis): a [`Warning::Gouge`]. A piece too
//! thin to shrink is in the part where one of its points on a ray stands
//! more than the budget from the skin.
//!
//! **The motion** is the one of the posted words ([`super::rotary_pose`],
//! #7667), every arc that a post for the machine may turn; the pose letters
//! where the words are not known.
//!
//! Limits, stated: only the rays of the field are read (its cells, #7575's
//! decision file), so a wall is missed up to the budget plus one pitch and
//! a thin flute can pass between rays. The carving solids are read: a bull
//! nose by its flat core, a cone not at all. A station where the part's
//! mesh is open is not judged. The poses of a head that arrives early or
//! late are not read.
//!
//! Provenance: the geometry's sources are cited in [`super::rotary_geom`]
//! and [`super::rotary_solid`]. Our own design.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::probe::{Atom, Cutter};
use super::rotary::{dist, lerp, RotaryAxis, MAX_SAMPLES};
use super::rotary_field::Field;
use super::rotary_geom::{add_s, dot, shapes, sub, Shape, V3};
use super::rotary_pose::{RotaryTurns, Track};
use super::rotary_solid::{self, Solids};
use super::types::Warning;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};

/// How the flute pass samples and what it excuses, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluteLaw {
    /// Field cell edge on the material's widest skin.
    pub cell: f64,
    /// Sample spacing along a move.
    pub step: f64,
    /// How deep the flute may stand in the part (the finish budget).
    pub allow: f64,
}

/// The cutting moves whose flute stands in the part, on a machine whose
/// post writes the words of `turns`; ascending, a [`Warning::Gouge`] each.
/// `stock` only sets the field's cells. A field, tool, step or budget that
/// cannot be judged fails closed, as in [`super::rotary_hits`] (#7156).
pub fn rotary_flute_hits(
    turns: &RotaryTurns,
    path: &Toolpath,
    ax: &RotaryAxis,
    (stock, part): (Option<&[Triangle]>, &[Triangle]),
    cutter: &Cutter,
    law: &FluteLaw,
) -> Vec<Warning> {
    let first_cut = path.moves.iter().position(|m| m.kind != MoveKind::Rapid);
    let atoms = cutter.atoms();
    let Some(solid) = Part::build(ax, stock, part, law.cell) else {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::ScanRefused);
    };
    let judged = law.step.is_finite() && law.step > 0.0 && law.allow.is_finite() && law.allow >= 0.0;
    if atoms.is_empty() || !judged {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let bands = (cutter.flute_len, cutter.pilot_band());
    let mut out = Vec::new();
    let mut at = path.moves.first().map_or(Point3::ZERO, |m| m.from);
    let mut track = Track::new(turns, path.moves.first());
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let ways = track.step(m);
        let from = if i == 0 { m.from } else { at };
        at = m.to;
        if m.kind == MoveKind::Rapid {
            continue; // the field law reads the whole tool there
        }
        let struck = std::iter::once(&ways.first).chain(&ways.also).any(|way| {
            let n = ((dist(from, m.to) / law.step).ceil() as usize).max((way.widest() / 2.0).ceil() as usize).clamp(1, MAX_SAMPLES);
            (usize::from(i != 0)..=n).any(|k| {
                let s = k as f64 / n as f64;
                solid.holds(&atoms, lerp(from, m.to, s), way.axis(s), bands, law.allow)
            })
        });
        if struck {
            out.push(Warning::Gouge { at: i });
        }
    }
    out
}

/// Add the flute pass's findings to `out`. A move that a finding of the
/// field law names already (they all hold the post) keeps that one alone.
pub fn add_flute_hits(out: &mut Vec<Warning>, flute: Vec<Warning>) {
    for w in flute {
        let named = |o: &Warning| match (&w, o) {
            (Warning::Gouge { at }, Warning::ShankHit { at: b, .. } | Warning::SweepHit { at: b, .. } | Warning::Gouge { at: b }) => at == b,
            _ => *o == w,
        };
        if !out.iter().any(named) {
            out.push(w);
        }
    }
}

/// The finished part on the rays of the field.
struct Part<'a> {
    f: Field,
    solid: Solids<'a>,
}

impl<'a> Part<'a> {
    fn build(ax: &RotaryAxis, stock: Option<&[Triangle]>, part: &'a [Triangle], cell: f64) -> Option<Self> {
        let mut f = Field::grid(ax, stock, None, part, cell)?;
        let off = add_s(add_s(f.u, f.e1, 0.7), f.e2, 0.4);
        let (p, solid) = rotary_solid::cast(part, f.rows(part), f.nth, |iv, j| f.ray(iv, j), off);
        f.top = p.iter().copied().fold(0.0, f64::max);
        f.p = p;
        Some(Self { f, solid })
    }

    /// Whether the flute of a tool at `tip` along `a` stands more than
    /// `allow` deep in the part on any ray.
    fn holds(&self, atoms: &[Atom], tip: Point3, a: V3, (fl, pilot): (f64, f64), allow: f64) -> bool {
        let pieces: Vec<Shape> = shapes(atoms, tip, a, fl, pilot).into_iter().filter(|(_, flute, carve)| *flute && *carve).map(|(s, ..)| s).collect();
        let low = pieces.iter().map(|s| s.foot(a)).fold(f64::INFINITY, f64::min);
        let mut deep = false;
        for s in &pieces {
            let inner = s.shrunk(allow, s.foot(a) <= low + 1e-9);
            self.f.cells(s, |iv, j| {
                if deep {
                    return;
                }
                let k = iv * self.f.nth + j;
                let p = self.f.p[k];
                let (o, d) = self.f.ray(iv, j);
                let Some((lo, hi)) = s.interval(o, d) else { return };
                // A shrunk entry below `P` puts the whole piece's entry
                // more than `allow` below it along the ray (or on the
                // axis, where the piece holds the axis and the part stands
                // within `allow` of it): most cells stop here.
                if p - lo > allow || lo <= 0.0 {
                    deep = match inner.map(|sh| sh.interval(o, d)) {
                        Some(None) => false,
                        Some(Some((lo, hi))) => self.solid.on(k, p).any(|(a, b)| lo < b && hi > a),
                        None => self.solid.on(k, p).any(|(a, b)| self.deeper(allow, (o, d), (lo.max(a), hi.min(b)))),
                    };
                }
            });
        }
        deep
    }

    /// [`Solids::deeper`] on a ray of the field.
    fn deeper(&self, by: f64, (o, d): (V3, V3), stretch: (f64, f64)) -> bool {
        let v = dot(sub(o, self.f.o), self.f.u);
        self.solid.deeper(by, (o, d), stretch, self.f.row(v - by)..=self.f.row(v + by))
    }
}

/// The field law and this pass on one path, as an operation reads them:
/// cells and steps of 0.25 mm, bands 0.01 mm.
#[cfg(test)]
pub(super) fn both(
    turns: &RotaryTurns,
    path: &Toolpath,
    ax: &RotaryAxis,
    (stock, part): (Option<&[Triangle]>, &[Triangle]),
    cutter: &Cutter,
    allow: f64,
) -> Vec<Warning> {
    let law = super::rotary::RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let mut out = super::rotary::rotary_hits(path, ax, stock, part, cutter, &law);
    add_flute_hits(&mut out, rotary_flute_hits(turns, path, ax, (stock, part), cutter, &FluteLaw { cell: 0.25, step: 0.25, allow }));
    out
}

#[cfg(test)]
#[path = "rotary_flute_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotary_pose_tests.rs"]
mod pose_tests;
