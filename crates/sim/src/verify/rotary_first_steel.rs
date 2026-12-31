//! The first turn of a rotary operation against a fixture (#9993): the turn
//! of [`super::rotary_first`], read against steel that is not on the line of
//! the work.
//!
//! A clamp stands anywhere, so the cylinder and the field of the work say
//! nothing about it. The whole tool (cutter, shank, holder, spindle housing)
//! is read as flat-ended cylinders against the box of the fixture, and against
//! its closed mesh where it has one. The mesh only takes a strike of the box
//! away, as in the other fixture laws.
//!
//! Two kinds of steel are read:
//!
//! - Steel that rides the part, and all steel under a head that tilts, stands
//!   still in the frame of the part. There are no [`TurnTable`]s.
//! - Steel that stands still on a machine whose table turns is read in the
//!   frame of the machine: the tool is carried through the turn that the
//!   tables make at that place.
//!
//! The places that the axes can be at are halved. A part of them is clear
//! when the tool at its middle is proved farther from the steel than a point
//! of the tool can move inside it. A part that is not proved clear when no
//! point moves more than [`FINE`] is a strike: a near miss can be held, and a
//! strike does not pass.
//!
//! Provenance: rotation about a fixed line (J. J. Craig, "Introduction to
//! Robotics", ch. 2) and interval halving with a bound on the motion (C.
//! Ericson, "Real-Time Collision Detection", ch. 5), over the separation proof
//! of [`crate::fixture_mesh`] (sources cited there). Our own design.

use std::collections::VecDeque;

use crate::fixture::{FixtureBox, FIXTURE_HIT_TOL};
use crate::fixture_mesh::{band_clear_of_box, FixtureMesh, MeshedFixture};
use crate::geometry::Point3;

use super::posed_steel::{off_axis, turn_about};
use super::rotary::RotaryAxis;
use super::rotary_first::{readable, FirstTurn, TurnWay};
use super::SteelBand;

/// The most that a point of the tool moves in a part that is not halved
/// again, mm.
const FINE: f64 = 0.25;
/// The most parts of one way. A way that needs more is refused.
const MOST_PARTS: usize = 1 << 16;
/// A tool that leans less than this is upright: the rounding of a turn there
/// and back.
const UPRIGHT: f64 = 1e-12;

/// A rotary that turns the part, as the first turn moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnTable {
    /// Its joint in [`FirstTurn::joints`]: 0 is A, 1 is B.
    pub joint: usize,
    /// Its line with the rotaries at zero. The joint turns the tool
    /// right-handed about it, so the table turns the part the other way.
    pub line: RotaryAxis,
}

/// The tool on its first turn, and the tables under it.
pub struct FirstTurnSteel<'a> {
    turn: &'a FirstTurn,
    /// The one nearest to the part first.
    tables: &'a [TurnTable],
    stack: &'a [SteelBand],
    /// What the control can leave the turn by, mm.
    pad: f64,
    /// The most that a point of the tool moves over the travel of Z, A and B.
    travel: [f64; 3],
}

/// A part of the places of a way: the ends of its four free numbers.
type Part = ([f64; 4], [f64; 4]);

impl<'a> FirstTurnSteel<'a> {
    /// `pad` is the distance that the control can leave the turn by.
    ///
    /// # Errors
    /// The turn, the tool or a table cannot be read: the caller refuses, never
    /// passes.
    pub fn new(turn: &'a FirstTurn, tables: &'a [TurnTable], stack: &'a [SteelBand], pad: f64) -> Result<Self, &'static str> {
        if !readable(turn, &[]) {
            return Err("its first pose is not known");
        }
        // The far point of each band from the tip.
        let far = stack.iter().map(|b| b.lo.abs().max(b.hi.abs()).hypot(b.r)).try_fold(0.0f64, |most, d| d.is_finite().then_some(most.max(d)));
        let Some(far) = far.filter(|d| *d > 0.0 && pad.is_finite() && pad >= 0.0) else { return Err("its tool has no shape to judge") };
        let ends = [turn.from_z, turn.to.z].map(|z| Point3::new(turn.to.x, turn.to.y, z));
        // A head swings the tool about its tip. A table carries the tip about
        // its line; the tool does not lean by it.
        let mut arms = [far; 2];
        for (i, table) in tables.iter().enumerate() {
            let arm = match tables.first() {
                Some(near) if i > 0 => {
                    // The tables before this one carried the tip: its way to a
                    // point of the first line stays the same.
                    let apart: f64 = tables[..=i].windows(2).map(|w| way(w[0].line.origin, w[1].line.origin)).sum();
                    ends.iter().map(|p| way(*p, near.line.origin)).fold(0.0, f64::max) + apart
                }
                _ => ends.iter().map(|p| off_axis(&table.line, *p)).fold(0.0, f64::max),
            };
            match arms.get_mut(table.joint) {
                Some(slot) if arm.is_finite() => *slot = arm,
                _ => return Err("the line of its table cannot be read"),
            }
        }
        let swing = |k: usize| turn.joints[k].to_radians().abs() * arms[k];
        Ok(Self { turn, tables, stack, pad, travel: [(turn.to.z - turn.from_z).abs(), swing(0), swing(1)] })
    }

    /// Whether the tool meets the fixture `steel` on one of `ways`. `mesh` is
    /// its facets, where they can take a strike of the box away.
    ///
    /// # Errors
    /// A way has too many places to read, or a time that is not known: the
    /// caller refuses, never passes.
    pub fn meets(&self, ways: &[TurnWay], steel: &FixtureBox, mesh: Option<&MeshedFixture>) -> Result<bool, &'static str> {
        if !readable(self.turn, ways) {
            return Err("the time that an axis needs is not known");
        }
        let mesh = mesh.and_then(|m| m.mesh().ok());
        for way in ways {
            let struck = match way {
                TurnWay::Stops(stops) => {
                    let mut from = [0.0; 3];
                    let mut any = false;
                    for &to in stops {
                        let at = |p: &[f64; 4]| [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * p[3]);
                        any = any || self.walk(&at, [3; 3], steel, mesh)?;
                        from = to;
                    }
                    any
                }
                TurnWay::Within(times) => {
                    let last = times.iter().flatten().copied().fold(0.0, f64::max);
                    let at = |p: &[f64; 4]| [0, 1, 2].map(|k| times[k].map_or(p[k], |own| if own > 0.0 { (p[3] * last / own).min(1.0) } else { 1.0 }));
                    self.walk(&at, [0, 1, 2].map(|k| if times[k].is_none() { k } else { 3 }), steel, mesh)?
                }
            };
            if struck {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Halves the places that `at` gives. `by` is the free number that moves
    /// each axis, and each axis goes one way only over it.
    fn walk(&self, at: &dyn Fn(&[f64; 4]) -> [f64; 3], by: [usize; 3], steel: &FixtureBox, mesh: Option<&FixtureMesh>) -> Result<bool, &'static str> {
        let mut parts: VecDeque<Part> = VecDeque::from([([0.0; 4], [1.0; 4])]);
        let mut read = 0usize;
        while let Some((lo, hi)) = parts.pop_front() {
            read += 1;
            if read > MOST_PARTS {
                return Err("the turn has too many places to read against a fixture");
            }
            let mid: [f64; 4] = [0, 1, 2, 3].map(|i| f64::midpoint(lo[i], hi[i]));
            let (a, m, b) = (at(&lo), at(&mid), at(&hi));
            let moved = [0, 1, 2].map(|k| (b[k] - m[k]).abs().max((m[k] - a[k]).abs()) * self.travel[k]);
            let most: f64 = moved.iter().sum();
            let (tip, axis) = self.place(m);
            if self.clear(tip, axis, most, steel, mesh) {
                continue;
            }
            if most <= FINE || !self.clear(tip, axis, 0.0, steel, mesh) {
                return Ok(true);
            }
            let mut share = [0.0; 4];
            for k in 0..3 {
                share[by[k]] += moved[k];
            }
            let cut = (0..4).max_by(|x, y| share[*x].total_cmp(&share[*y])).unwrap_or(3);
            let (mut under, mut over) = (hi, lo);
            (under[cut], over[cut]) = (mid[cut], mid[cut]);
            parts.extend([(lo, under), (over, hi)]);
        }
        Ok(false)
    }

    /// The tip and the tool axis in the frame of the steel, with Z, A and B at
    /// the fractions `at`.
    fn place(&self, at: [f64; 3]) -> (Point3, [f64; 3]) {
        let (mut tip, axis) = self.turn.place(at);
        let mut up = Point3::new(axis[0], axis[1], axis[2]);
        for table in self.tables {
            let turned = -(self.turn.joints[table.joint] * at[table.joint + 1]).to_radians();
            tip = turn_about(&table.line, tip, turned);
            up = turn_about(&RotaryAxis { origin: Point3::ZERO, ..table.line }, up, turned);
        }
        let upright = up.x.abs() <= UPRIGHT && up.y.abs() <= UPRIGHT && up.z > 0.0;
        (tip, if upright { [0.0, 0.0, 1.0] } else { [up.x, up.y, up.z] })
    }

    /// Whether each band of the tool is proved more than `margin` clear.
    fn clear(&self, tip: Point3, axis: [f64; 3], margin: f64, steel: &FixtureBox, mesh: Option<&FixtureMesh>) -> bool {
        let margin = margin + self.pad + FIXTURE_HIT_TOL;
        // A band of no length is no steel, as in `posed_steel`.
        self.stack.iter().filter(|b| b.lo != b.hi).all(|b| {
            band_clear_of_box(tip, tip, axis, b.lo, b.hi, b.r, steel, margin)
                || mesh.is_some_and(|m| {
                    let up = f64::midpoint(b.lo, b.hi);
                    let middle = Point3::new(tip.x + axis[0] * up, tip.y + axis[1] * up, tip.z + axis[2] * up);
                    !m.band_meets_along(tip, tip, axis, b.lo, b.hi, b.r, margin) && !m.contains(middle)
                })
        })
    }
}

fn way(a: Point3, b: Point3) -> f64 {
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

#[cfg(test)]
#[path = "rotary_first_steel_tests.rs"]
mod tests;
