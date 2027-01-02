//! The first turn of a rotary operation (#9914): from the upright tool over
//! the start to the first pose of the path.
//!
//! The path has no record of that turn. [`super::rotary::rotary_hits`] and
//! [`super::rotary_turn`] start the first move on its own pose. A post that
//! writes the pose under tool centre point control goes to the target X/Y at
//! the clearance height with the rotaries at zero. Then one rapid takes Z
//! down and turns the rotaries. With a first pose near B180 the tool goes
//! through the bar on that rapid.
//!
//! X and Y stand still. The control moves Z, A and B in proportion, or each
//! at its own rapid rate, and then the first one that is there waits. An axis
//! whose rate the machine does not state can be at any place while the others
//! move, so each such place is read ([`turn_ways`]). A turn that cannot be
//! read to its end is refused. Each way is read on the uncut field of the
//! rotary law: nothing is cut before the first rapid. [`FirstTurnProof`] is the
//! other reading: planes about the work that prove a turn clear (#10108).
//!
//! Provenance: the rapid of ISO 6983 (G00: the path between the ends is not
//! stated by the standard, each axis can go at its own rate), and Rodrigues'
//! rotation formula, over the field of [`super::rotary_field`] (sources cited
//! there). Our own design.

use crate::cl::tilt_chain::chain_axis;
use crate::geometry::{Point3, Triangle};

use super::probe::{Atom, Cutter};
use super::rotary::{lerp, pose, RotaryAxis, RotaryLaw, MAX_SAMPLES};
use super::rotary_field::Field;
use super::rotary_geom::{add_s, cross, dot, p3, shapes, sub, unit, V3};
use super::RoundBar;

#[path = "rotary_first_hull.rs"]
mod hull;
use hull::{halves, span, Hull};
pub use hull::FirstTurnProof;

/// The largest turn between two samples, degrees (the letters' law too).
const TURN_STEP: f64 = 2.0;
/// The largest way of the far end of the tool between two samples, mm.
const SWING_STEP: f64 = 1.0;
/// A travel smaller than this is none.
const STILL: f64 = 1e-9;
/// Where a rate is not stated, one place that is read stands for the places
/// that no point of the tool is farther from than this, mm.
const PLACE: f64 = 1.0;
/// The most places of one such turn. A turn that needs more is refused.
const MOST_PLACES: usize = 1 << 16;
/// Each order of Z, A and B, one axis after the other.
const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// One way that the axes of a turn can go, in fractions 0..1 of the travels
/// of Z, A and B.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnWay {
    /// From rest over each stop to the next, in proportion.
    Stops(Vec<[f64; 3]>),
    /// Each place that the axes can be at while they move. An axis with a
    /// stated rate has the time that it needs: those go together. `None` is an
    /// axis with no stated rate: it can be at any place at each time.
    Within([Option<f64>; 3]),
}

/// The first rapid of an operation, X and Y at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstTurn {
    /// The target of the rapid: the tip at the first pose.
    pub to: Point3,
    /// The height that the rapid starts at, over the target X/Y.
    pub from_z: f64,
    /// The joints [A, B] of the first pose, degrees. The start is A0 B0.
    pub joints: [f64; 2],
    /// A is the outer factor of the chain. Else B is, and the letters of the
    /// pose law are the joints.
    pub a_outer: bool,
}

impl FirstTurn {
    /// The tool axis with the rotaries at the fractions `a` and `b`.
    fn axis(&self, a: f64, b: f64) -> V3 {
        let j = [self.joints[0] * a, self.joints[1] * b, 0.0];
        if self.a_outer { chain_axis([j[0], j[1]]) } else { pose(j, j, 0.0) }
    }

    /// The tip and the tool axis with Z, A and B at the fractions `at`.
    pub(super) fn place(&self, at: [f64; 3]) -> (Point3, V3) {
        let over = Point3::new(self.to.x, self.to.y, self.from_z);
        (lerp(over, self.to, at[0]), self.axis(at[1], at[2]))
    }

    fn finite(&self) -> bool {
        self.to.is_finite() && self.from_z.is_finite() && self.joints.iter().all(|v| v.is_finite())
    }
}

/// The ways of a turn from rest to rest. `travel` is the way of Z (mm), A and
/// B (degrees); `rates` are their rapid rates per minute, where the machine
/// states them. In proportion comes first. With each rate known, the second
/// way is each axis at its own rate. If not, the stated axes keep their rates
/// and each other axis can be at any place: first the ends of that (one axis
/// after the other), then the places between them.
#[must_use]
pub fn turn_ways(travel: [f64; 3], rates: [Option<f64>; 3]) -> Vec<TurnWay> {
    const DONE: [f64; 3] = [1.0; 3];
    let mut out = vec![TurnWay::Stops(vec![DONE])];
    let moves = travel.map(|t| t.abs() >= STILL);
    if moves.iter().filter(|m| **m).count() < 2 {
        return out; // one axis alone has one way
    }
    // The time of each axis. One that stands still needs no rate.
    let times = [0, 1, 2].map(|k| match rates[k].filter(|r| r.is_finite() && *r > 0.0) {
        _ if !moves[k] => Some(0.0),
        rate => rate.map(|r| travel[k].abs() / r),
    });
    // The stops of the stated axes, with each other axis at the fraction `at`.
    let together = |at: f64| -> Vec<[f64; 3]> {
        let mut ends: Vec<f64> = times.iter().flatten().copied().filter(|t| *t > 0.0).collect();
        ends.sort_by(f64::total_cmp);
        ends.iter().map(|t| times.map(|own| own.map_or(at, |own| if own <= *t { 1.0 } else { t / own }))).collect()
    };
    if times.iter().all(Option::is_some) {
        out.push(TurnWay::Stops(together(1.0)));
        return out;
    }
    if (0..3).filter(|k| moves[*k] && times[*k].is_some()).count() == 2 {
        // The one axis that is not stated arrives first, or starts last.
        let first = times.map(|own| if own.is_none() { 1.0 } else { 0.0 });
        out.push(TurnWay::Stops([vec![first], together(1.0)].concat()));
        out.push(TurnWay::Stops([together(0.0), vec![DONE]].concat()));
        out.push(TurnWay::Within(times));
        return out;
    }
    // One stated rate alone says nothing about the order.
    for order in ORDERS {
        let mut at = moves.map(|m| if m { 0.0 } else { 1.0 });
        let mut stops = Vec::new();
        for k in order.into_iter().filter(|k| moves[*k]) {
            at[k] = 1.0;
            stops.push(at);
        }
        let way = TurnWay::Stops(stops);
        if !out.contains(&way) {
            out.push(way);
        }
    }
    out.push(TurnWay::Within(moves.map(|m| (!m).then_some(0.0))));
    out
}

/// The stock before the first cut: its mesh, and the bar that the mesh of a
/// declared round stands for, which is read in place of the mesh (#9852).
type Stock<'a> = (Option<&'a [Triangle]>, Option<RoundBar>);

/// Why a turn is not judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The first pose, or the time that an axis needs, is not a number.
    NotKnown,
    /// An axis has no stated rapid rate, and the places that the axes can be at
    /// are more than are read.
    TooManyPlaces,
}

/// Why the reading of a way stopped before its end.
enum Stop {
    /// The reader has what it needs.
    Found,
    /// More places than [`MOST_PLACES`].
    TooMany,
}

/// The tool, and the cylinder on the line of the work that holds all the
/// work. It tells with no field how far the tool is from the work.
struct Reach {
    origin: V3,
    dir: V3,
    round: f64,
    /// Where the work starts and ends along the line.
    ends: (f64, f64),
    atoms: Vec<Atom>,
    pilot: f64,
    /// The planes about the work: a place in front of one is not looked up.
    hull: Option<Hull>,
    /// The way from the tip to the farthest point of the tool.
    far: f64,
    step: f64,
}

impl Reach {
    /// `None`: the work or the tool cannot be read.
    fn new(ax: &RotaryAxis, (stock, bar): Stock<'_>, part: &[Triangle], cutter: &Cutter, step: f64) -> Option<Self> {
        let (atoms, dir, origin) = (cutter.atoms(), unit(ax.dir)?, p3(ax.origin));
        let off = |p: Point3| {
            let v = across(sub(p3(p), origin), dir);
            dot(v, v).sqrt()
        };
        let corners = || stock.unwrap_or(&[]).iter().chain(part).flat_map(|t| [t.a, t.b, t.c]);
        let round = corners().map(off).chain(bar.map(|b| b.farthest(off))).try_fold(0.0f64, |most, r| r.is_finite().then_some(most.max(r)))?;
        let spans = corners().map(|p| dot(sub(p3(p), origin), dir)).map(|v| (v, v)).chain(bar.map(|b| b.along(origin, dir)));
        let ends = spans.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        let far = atoms.iter().map(|a| a.z1.hypot(a.rho_peak(a.z0, a.z1))).fold(0.0, f64::max);
        let known = !atoms.is_empty() && ends.0 <= ends.1 && far.is_finite() && step.is_finite() && step > 0.0;
        known.then(|| Self { origin, dir, round, ends, atoms, pilot: cutter.pilot_band(), hull: None, far, step })
    }

    fn with_hull(self, stock: Stock<'_>, part: &[Triangle]) -> Self {
        let axis = [self.ends.0, self.ends.1].map(|v| add_s(self.origin, self.dir, v));
        Self { hull: Hull::of(axis, self.dir, stock, part), ..self }
    }

    /// The most that a point of the tool moves over the travel of each axis, mm.
    fn travel(&self, turn: &FirstTurn) -> [f64; 3] {
        let swing = turn.joints.map(|deg| self.far * deg.to_radians().abs());
        [(turn.to.z - turn.from_z).abs(), swing[0], swing[1]]
    }

    /// The way from the tool to the cylinder of the work, mm. It is never more
    /// than the true one.
    fn gap(&self, tip: Point3, axis: V3) -> f64 {
        let pieces = shapes(&self.atoms, tip, axis, 0.0, self.pilot);
        let least = pieces.iter().map(|(s, ..)| {
            let (a, b, r) = s.ends();
            let (wa, wb) = (sub(a, self.origin), sub(b, self.origin));
            // The nearest point of the piece's middle line to the axis.
            let (pa, pb) = (across(wa, self.dir), across(wb, self.dir));
            let d = sub(pb, pa);
            let t = if dot(d, d) > 1e-18 { (-dot(pa, d) / dot(d, d)).clamp(0.0, 1.0) } else { 0.0 };
            let near = add_s(pa, d, t);
            // Beside the work, or past one of its ends.
            let (va, vb) = (dot(wa, self.dir), dot(wb, self.dir));
            (dot(near, near).sqrt() - self.round).max(self.ends.0 - va.max(vb)).max(va.min(vb) - self.ends.1) - r
        });
        least.fold(f64::INFINITY, f64::min)
    }

    /// Gives `found` each place of `way` with the tool in the cylinder of the
    /// work and not in front of a plane, until it says that it has what it needs.
    fn read(&self, turn: &FirstTurn, way: &TurnWay, found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        match way {
            TurnWay::Stops(stops) => self.along(turn, stops, found),
            TurnWay::Within(times) => self.within(turn, times, found),
        }
    }

    fn along(&self, turn: &FirstTurn, stops: &[[f64; 3]], found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        let mut from = [0.0; 3];
        for &to in stops {
            let down = ((to[0] - from[0]) * (turn.to.z - turn.from_z)).abs();
            let deg = ((to[1] - from[1]) * turn.joints[0]).abs() + ((to[2] - from[2]) * turn.joints[1]).abs();
            let n = (down / self.step).max(deg / TURN_STEP).max(self.far * deg.to_radians() / SWING_STEP).ceil();
            let n = (n as usize).clamp(1, MAX_SAMPLES);
            for k in 0..=n {
                let s = k as f64 / n as f64;
                let (tip, axis) = turn.place([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * s));
                if self.gap(tip, axis) <= 0.0 && !self.apart(tip, axis) && found(tip, axis) {
                    return Err(Stop::Found);
                }
            }
            from = to;
        }
        Ok(())
    }

    /// [`TurnWay::Within`], the large parts first: each is halved until the tool
    /// cannot get to the work in it, or until one place stands for it.
    fn within(&self, turn: &FirstTurn, times: &[Option<f64>; 3], found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        let travel = self.travel(turn);
        let mut parts = std::collections::VecDeque::from([([0.0; 4], [1.0; 4])]);
        let mut places = 0usize;
        while let Some((lo, hi)) = parts.pop_front() {
            places += 1;
            if places > MOST_PLACES {
                return Err(Stop::TooMany);
            }
            let (at, by) = span(times, &lo, &hi);
            let (tip, axis) = turn.place(at);
            let moved = [0, 1, 2].map(|k| by[k] * travel[k]);
            let most: f64 = moved.iter().sum();
            let gap = self.gap(tip, axis);
            if gap > most {
                continue;
            }
            if gap <= 0.0 && !self.apart(tip, axis) && found(tip, axis) {
                return Err(Stop::Found);
            }
            if most <= PLACE {
                continue;
            }
            parts.extend(halves(times, lo, hi, moved));
        }
        Ok(())
    }
}

/// The part of `v` that is square to the unit `dir`.
fn across(v: V3, dir: V3) -> V3 {
    add_s(v, dir, -dot(v, dir))
}

/// The work of one operation before its first cut, and the tool that comes.
pub struct FirstTurnLaw {
    field: Field,
    reach: Reach,
    law: RotaryLaw,
}

impl FirstTurnLaw {
    /// Whether each way of `turn` stays outside the cylinder that holds all
    /// the work: the cheap door before a field is built.
    /// `None`: this cannot be read.
    #[must_use]
    pub fn stays_out(turn: &FirstTurn, ways: &[TurnWay], ax: &RotaryAxis, stock: Stock<'_>, part: &[Triangle], cutter: &Cutter, law: &RotaryLaw) -> Option<bool> {
        let reach = Reach::new(ax, stock, part, cutter, law.step).filter(|_| readable(turn, ways))?;
        Some(ways.iter().all(|way| reach.read(turn, way, &mut |_, _| true).is_ok()))
    }

    /// The uncut field of the work.
    ///
    /// # Errors
    /// The work or the tool cannot be read: the caller refuses, never passes.
    pub fn new(ax: &RotaryAxis, stock: Stock<'_>, part: &[Triangle], cutter: &Cutter, law: &RotaryLaw) -> Result<Self, &'static str> {
        const NO_WORK: &str = "the work about its axis cannot be read";
        if cutter.atoms().is_empty() || !(law.step.is_finite() && law.step > 0.0) {
            return Err("its tool has no shape to judge");
        }
        let field = Field::build(ax, stock.0, stock.1, part, law.cell).ok_or(NO_WORK)?;
        let reach = Reach::new(ax, stock, part, cutter, law.step).ok_or(NO_WORK)?.with_hull(stock, part);
        Ok(Self { field, reach, law: *law })
    }

    /// What the tool goes through on `turn`, in one of `ways`: `Some(true)`
    /// for the part, `Some(false)` for the stock, `None` when each way is
    /// clear.
    ///
    /// # Errors
    /// The turn cannot be read to its end: the caller refuses, never passes.
    pub fn strikes(&self, turn: &FirstTurn, ways: &[TurnWay]) -> Result<Option<bool>, Unread> {
        if !readable(turn, ways) {
            return Err(Unread::NotKnown);
        }
        let mut struck = None;
        for way in ways {
            // On a line the part is looked for behind the stock too. In the
            // places between the lines the first metal holds the post.
            let line = matches!(way, TurnWay::Stops(_));
            if !line && struck.is_some() {
                continue;
            }
            let read = self.reach.read(turn, way, &mut |tip, axis| {
                let hit = self.field.check(&self.reach.atoms, tip, axis, 0.0, self.reach.pilot, self.law.rapid_allow);
                struck = hit.map(|h| h.part).or(struck);
                struck.is_some_and(|part| part || !line)
            });
            match read {
                Ok(()) => {}
                Err(Stop::Found) => return Ok(struck),
                Err(Stop::TooMany) => return Err(Unread::TooManyPlaces),
            }
        }
        Ok(struck)
    }

    /// The tip `to` and the tool axis `axis` turned `deg` degrees about the
    /// line of the work.
    #[must_use]
    pub fn about(&self, to: Point3, axis: V3, deg: f64) -> (Point3, V3) {
        let (s, c) = deg.to_radians().sin_cos();
        let (origin, dir) = (self.reach.origin, self.reach.dir);
        let turned = |v: V3| add_s(add_s(v.map(|x| x * c), cross(dir, v), s), dir, dot(dir, v) * (1.0 - c));
        let p = add_s(origin, turned(sub(p3(to), origin)), 1.0);
        (Point3::new(p[0], p[1], p[2]), turned(axis))
    }
}

/// Whether each number of the turn and of its ways is one.
pub(super) fn readable(turn: &FirstTurn, ways: &[TurnWay]) -> bool {
    turn.finite()
        && ways.iter().all(|way| match way {
            TurnWay::Stops(stops) => stops.iter().flatten().all(|v| v.is_finite()),
            TurnWay::Within(times) => times.iter().flatten().all(|v| v.is_finite()),
        })
}

#[cfg(test)]
#[path = "rotary_first_tests.rs"]
mod tests;
