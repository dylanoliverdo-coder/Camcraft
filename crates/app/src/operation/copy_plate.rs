//! Do two finished parts at two copies of a pattern folder stand on one plate (#9434, #9871)? The distances between the copies, and
//! what the rounding of the pitches can take from each one.
//!
//! Provenance: our own law (`docs/decisions/9871-rounded-pitch-next-part.md`), from the document model of the pattern folders (#3012).

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::super::SrcRef;
use super::super::material::GOUGE_TOL;
use crate::geometry::Point3;
use crate::pattern_folder::folders;
use crate::rest::rounding_of;
use crate::schema::{PatternDef, PatternKind};

/// Two boxes are apart when they share no more than this, mm.
const APART: f64 = 1e-6;

type V = [f64; 3];

/// The least and the greatest X, Y and Z.
#[derive(Clone, Copy)]
pub(super) struct Bounds(pub(super) V, pub(super) V);

impl Bounds {
    pub(super) fn of(points: impl Iterator<Item = Point3>) -> Option<Self> {
        let mut out: Option<Self> = None;
        for p in points {
            let p = [p.x, p.y, p.z];
            let b = out.get_or_insert(Self(p, p));
            for (k, v) in p.into_iter().enumerate() {
                b.0[k] = b.0[k].min(v);
                b.1[k] = b.1[k].max(v);
            }
        }
        out
    }

    pub(super) fn moved(self, by: V) -> Self {
        Self([0, 1, 2].map(|k| self.0[k] + by[k]), [0, 1, 2].map(|k| self.1[k] + by[k]))
    }

    pub(super) fn same(self, o: Self) -> bool {
        (0..3).all(|k| (self.0[k] - o.0[k]).abs() <= GOUGE_TOL && (self.1[k] - o.1[k]).abs() <= GOUGE_TOL)
    }

    /// Whether the two share more than `slack` on each of the first `axes`.
    pub(super) fn shares(self, o: Self, axes: usize, slack: f64) -> bool {
        (0..axes).all(|k| self.1[k].min(o.1[k]) - self.0[k].max(o.0[k]) > slack)
    }
}

/// Does the part `part`, moved by `by`, stand on one plate with one of `own`, the parts that the operation works on? Only when the two
/// share metal wherever the shift was meant to be: up to `lost` more along each axis, to each side (#9871, the step of #9402). What two
/// boxes share along an axis is least at one of the ends, and each axis is by itself. So the two corners read them all.
pub(super) fn on_one_plate(own: &[Bounds], part: Bounds, by: V, lost: V) -> bool {
    own.iter().any(|p| [1.0, -1.0].iter().all(|side| part.moved([0, 1, 2].map(|k| by[k] + side * lost[k])).shares(*p, 2, APART)))
}

/// For the stamp: does the rounding of the pitch decide about two finished parts of the member `name` (#9871)?
pub(in crate::operation) fn a_step_decides(world: &World, name: &str, setup: Option<&str>, src: &SrcRef) -> bool {
    let Some((_, def)) = folders(world).into_iter().find(|(_, def)| !def.suppressed && def.members.iter().any(|m| m == name)) else {
        return false;
    };
    let read = super::each_part(world, src, |e| crate::setup_align::entity_aabb_in(world, e, setup).and_then(|b| Bounds::of([b.min, b.max].into_iter())));
    let own: Vec<Bounds> = read.into_iter().filter(|(_, own, _)| *own).map(|(_, _, b)| b).collect();
    Rows::of(&def).any_distance(|by, lost| own.iter().any(|part| on_one_plate(&own, *part, by, [0.0; 3]) && !on_one_plate(&own, *part, by, lost)))
}

/// A distance between two copies that are both cut: the part at copy `hit`, as
/// copy `cuts` meets it.
pub(super) struct Pair {
    pub(super) cuts: u32,
    pub(super) hit: u32,
    pub(super) by: V,
}

/// The copies of a folder as steps along its two directions.
pub(super) struct Rows<'a> {
    kind: &'a PatternKind,
    /// How many copies are along each direction, and the shift of one step.
    count: [i64; 2],
    step: [V; 2],
    off: HashSet<u32>,
}

impl<'a> Rows<'a> {
    pub(super) fn of(def: &'a PatternDef) -> Self {
        let step = |dir: &V, by: f64| [dir[0] * by, dir[1] * by, 0.0]; // as `pattern_folder::offsets`
        let (count, step) = match &def.kind {
            PatternKind::Linear { dir, count, spacing } => ([*count, 1], [step(dir, *spacing), [0.0; 3]]),
            PatternKind::Grid { dir1, count1, spacing1, dir2, count2, spacing2 } => ([*count1, *count2], [step(dir1, *spacing1), step(dir2, *spacing2)]),
        };
        Self { kind: &def.kind, count: count.map(i64::from), step, off: def.disabled_instances.iter().copied().collect() }
    }

    fn by(&self, [i, j]: [i64; 2]) -> V {
        [0, 1, 2].map(|k| self.step[0][k] * i as f64 + self.step[1][k] * j as f64)
    }

    /// The most that the rounding of the pitches takes from so many steps, along each axis.
    pub(super) fn lost(&self, steps: [i64; 2]) -> V {
        rounding_of(self.kind, steps)
    }

    /// The number of the copy after so many steps from copy 1, when it is on.
    fn number(&self, [i, j]: [i64; 2]) -> Option<u32> {
        u32::try_from(j * self.count[0] + i + 1).ok().filter(|n| !self.off.contains(n))
    }

    /// The steps from copy 1 to `copy`.
    pub(super) fn steps_of(&self, copy: u32) -> [i64; 2] {
        let (n, across) = (i64::from(copy) - 1, self.count[0].max(1));
        [n % across, n / across]
    }

    /// The copies that are on, each with its shift, in their order.
    pub(super) fn copies(&self) -> impl Iterator<Item = (u32, V)> {
        let [across, down] = self.count;
        (0..down).flat_map(move |j| (0..across).map(move |i| [i, j])).filter_map(move |at| Some((self.number(at)?, self.by(at))))
    }

    /// The distances between the copies that are on where `read` says yes to the shift and to what it can lose, each with the first pair
    /// that has it. Copy 1 as the one that is hit is not here: the model is drawn there. Nothing is read before it is asked for.
    pub(super) fn pairs(&self, read: impl Fn(V, V) -> bool) -> impl Iterator<Item = Pair> {
        let [across, down] = self.count;
        let steps = (1 - down..down).flat_map(move |dj| (1 - across..across).map(move |di| [di, dj]));
        steps.filter(|d| *d != [0, 0]).filter_map(move |[di, dj]| {
            let by = self.by([di, dj]);
            if !read(by, self.lost([di, dj])) {
                return None;
            }
            // The copies that have a copy of the folder so many steps away.
            let (is, js) = ((-di).max(0)..across.min(across - di), (-dj).max(0)..down.min(down - dj));
            let mut from = js.flat_map(|j| is.clone().map(move |i| [i, j]));
            let (cuts, hit) = from.find_map(|[i, j]| Some((self.number([i, j])?, self.number([i + di, j + dj]).filter(|n| *n != 1)?)))?;
            Some(Pair { cuts, hit, by })
        })
    }

    /// Does `decides` say yes to a distance that a path is read at? It stops at the first one: the stamp asks this at each status. With
    /// copy 1 off no part is made there, and the drawn one is read with the shift as it is.
    fn any_distance(&self, decides: impl Fn(V, V) -> bool) -> bool {
        let drawn = !self.off.contains(&1) && self.copies().any(|(n, by)| decides(by.map(|v| -v), self.lost(self.steps_of(n))));
        drawn || self.pairs(decides).next().is_some()
    }
}

#[cfg(test)]
#[path = "copy_plate_tests.rs"]
mod tests;
