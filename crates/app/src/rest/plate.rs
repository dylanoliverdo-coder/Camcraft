//! The plate that a copy of a pattern folder stands on with the first place (#9212), and what the blocks of the other copies fill
//! past its edge (#9270).
//!
//! A copy that is as far away as the stock is wide has a block of its own, also when the pitch is that width rounded
//! ([`stretch_of`], #9402; [`Rounding`], #9871). A nearer copy stands on the plate of the first place, for
//! two blocks beside each other are at least one block apart along an axis. After an earlier setup that proves nothing, and the reader
//! asks `rest::one_part` too (#9319). Past the edge of the plate a copy meets nothing, but for the block of another copy: a copy
//! between two blocks that touch stands on the two of them.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::copies::{Placing, V, sub};
use crate::schema::PatternKind;

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;
/// The readers of a stamp and of a verdict can differ by the noise of a sum.
const NOISE: f64 = 1e-9;

/// x0, x1, y0, y1.
pub(super) type Rect = [f64; 4];

/// One plate holds the first place and the copy at `at`.
#[derive(Clone)]
pub(super) struct Plate {
    at: V,
    block: Rect,
    /// Where stock can stand as this copy sees it: its part of the plate of the first place, and the blocks beside it.
    parts: Vec<Rect>,
    bottom: f64,
}

/// The most (mm) that a pitch loses when it is typed in inches with three decimals (#9402): half a thousandth of an inch.
const PITCH_STEP: f64 = 0.0127 + SAME;

/// How much longer a shift can be meant than it is, as a factor (#9402): each pitch in it can be short by [`PITCH_STEP`], so two pitches
/// of 0.787 in are 40 mm. Two places are on one block only when the longer shift is inside the block too. A factor and not a length:
/// it is the same in the frame of a tilted tool. One number for each reader, from the shortest pitch of all the folders.
pub(super) fn stretch_of<'a>(kinds: impl Iterator<Item = &'a PatternKind>) -> f64 {
    let pitches_in_a_mm = |k: &PatternKind| match k {
        PatternKind::Linear { count: 2.., spacing, .. } | PatternKind::Grid { count1: 2.., spacing1: spacing, count2: ..2, .. } | PatternKind::Grid { count1: ..2, count2: 2.., spacing2: spacing, .. } => 1.0 / spacing,
        PatternKind::Grid { dir1, count1: 2.., spacing1, dir2, spacing2, .. } => (1.0 / spacing1 + 1.0 / spacing2) / (dir1[0] * dir2[1] - dir1[1] * dir2[0]).abs(),
        // One copy has no pitch.
        PatternKind::Linear { .. } | PatternKind::Grid { .. } => 0.0,
    };
    1.0 + PITCH_STEP * kinds.map(pitches_in_a_mm).fold(0.0, f64::max)
}

/// The most (mm) that the rounding of the pitches of `kind` takes from the shift of `i` and `j` steps, along each axis (#9871): each step
/// can be short by [`PITCH_STEP`] along its own direction. Two directions can cancel each other along an axis, and their roundings do not.
pub(crate) fn rounding_of(kind: &PatternKind, [i, j]: [i64; 2]) -> V {
    let of = |dir: &V, n: i64| dir.map(|d| n as f64 * d.abs() * PITCH_STEP);
    match kind {
        PatternKind::Linear { dir, .. } => of(dir, i.abs()),
        PatternKind::Grid { dir1, dir2, .. } => {
            let (a, b) = (of(dir1, i.abs()), of(dir2, j.abs()));
            [0, 1, 2].map(|k| a[k] + b[k])
        }
    }
}

/// What the rounding of the pitches of all the folders can take from a shift.
pub(super) struct Rounding {
    /// [`stretch_of`] them.
    pub(super) stretch: f64,
    /// The grids whose two directions both go along one axis: there the factor can be less than the roundings of the steps (#9871).
    grids: Vec<PatternKind>,
}

impl Rounding {
    pub(super) fn of<'a>(kinds: impl Iterator<Item = &'a PatternKind> + Clone) -> Self {
        let leans = |k: &&PatternKind| matches!(k, PatternKind::Grid { dir1, count1: 2.., dir2, count2: 2.., .. } if (0..2).any(|k| dir1[k].abs().min(dir2[k].abs()) > 1e-9));
        Self { stretch: stretch_of(kinds.clone()), grids: kinds.filter(leans).cloned().collect() }
    }

    /// The most that a grid which has the shift `at` between two of its copies loses there, along X and Y. A shift that is none of theirs
    /// has the factor only.
    fn of_steps(&self, at: V) -> [f64; 2] {
        let most = |most: [f64; 2], lost: V| [most[0].max(lost[0]), most[1].max(lost[1])];
        self.grids.iter().filter_map(|k| Some(rounding_of(k, steps_to(k, at)?))).fold([0.0; 2], most)
    }

    /// [`in_one_block`] with the factor, and also with each step as long as it can be meant. So it never says "yes" where the factor
    /// says "no".
    pub(super) fn in_one_block(&self, at: V, block: Rect) -> bool {
        in_one_block(at, block, self.stretch) && self.holds_with_steps(at, block, 0.0)
    }

    fn holds_with_steps(&self, at: V, block: Rect, noise: f64) -> bool {
        let lost = self.of_steps(at);
        let size = [block[1] - block[0], block[3] - block[2]];
        [0, 1].iter().all(|&k| at[k].abs() + lost[k] + noise < size[k] - SAME)
    }

    /// For a stamp: is there a grid that can decide more than the factor?
    pub(super) fn has_grids(&self) -> bool {
        !self.grids.is_empty()
    }

    /// For a stamp: do the steps of a grid change what the factor says of the shift?
    pub(super) fn a_grid_decides(&self, at: V, block: Rect) -> bool {
        in_one_block(at, block, self.stretch - NOISE) && !self.holds_with_steps(at, block, NOISE)
    }
}

/// How many steps of the grid `kind` along each direction make the shift `at`; none for a shift that is not between two of its copies.
fn steps_to(kind: &PatternKind, at: V) -> Option<[i64; 2]> {
    let PatternKind::Grid { dir1, count1, spacing1, dir2, count2, spacing2 } = kind else { return None };
    let cross = |a: &V, b: &V| a[0] * b[1] - a[1] * b[0];
    let all = cross(dir1, dir2);
    let (i, j) = ((cross(&at, dir2) / all / spacing1).round(), (cross(dir1, &at) / all / spacing2).round());
    // Two directions along one line give no number here, and no comparison with it is true.
    let there = [0, 1].iter().all(|&k| (dir1[k] * spacing1 * i + dir2[k] * spacing2 * j - at[k]).abs() < SAME);
    (at[2] == 0.0 && there && i.abs() < f64::from(*count1) && j.abs() < f64::from(*count2)).then_some([i as i64, j as i64])
}

/// How much longer each shift of a folder can be meant than it is ([`stretch_of`]).
pub(crate) fn pitch_stretch(world: &World) -> f64 {
    Placing::of_each(world, "").rounding.stretch
}

/// The shift is shorter than the block along each axis, also when it is `stretch` times as long ([`stretch_of`]).
pub(super) fn in_one_block(at: V, block: Rect, stretch: f64) -> bool {
    at[0].abs() * stretch < block[1] - block[0] - SAME && at[1].abs() * stretch < block[3] - block[2] - SAME
}

/// For a stamp: does `stretch` change what an upright reader says of the shift? The height is not asked, so a shift along Z always can.
pub(super) fn a_step_short(at: V, block: Rect, stretch: f64) -> bool {
    at[2] != 0.0 || in_one_block(at, block, 1.0 - NOISE) && !in_one_block(at, block, stretch + NOISE)
}

/// The part of `block` that `block` moved by `v` fills.
fn met(block: Rect, v: V) -> Option<Rect> {
    let [x0, x1, y0, y1] = block;
    let m = [x0.max(x0 + v[0]), x1.min(x1 + v[0]), y0.max(y0 + v[1]), y1.min(y1 + v[1])];
    (m[1] - m[0] > SAME && m[3] - m[2] > SAME).then_some(m)
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that can have a block of its own. `others`: the places of the program so far
    /// that have a block of their own.
    pub(super) fn of(at: V, others: &[V], (block, rounding): (Rect, &Rounding), bottom: f64) -> Option<Self> {
        // The first place is at `-at` as this copy sees it.
        let mut parts = vec![met(block, sub([0.0; 3], at)).filter(|_| rounding.in_one_block(at, block))?];
        for r in others.iter().filter_map(|c| met(block, sub(*c, at))) {
            if !parts.iter().any(|b| holds(*b, r)) {
                parts.push(r);
            }
        }
        Some(Self { at, block, parts, bottom })
    }

    pub(super) fn parts(&self) -> &[Rect] {
        &self.parts
    }

    /// The box round all of [`Self::parts`].
    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let none = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        let [x0, x1, y0, y1] = self.parts.iter().fold(none, |b, p| [b[0].min(p[0]), b[1].max(p[1]), b[2].min(p[2]), b[3].max(p[3])]);
        (x0, x1, y0, y1)
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> impl Iterator<Item = f64> {
        self.at.into_iter().chain(self.block).chain([self.bottom, self.parts.len() as f64]).chain(self.parts.iter().flatten().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Rect = [-50.0, 50.0, -20.0, 20.0];

    fn plate(at: f64, others: &[f64]) -> Option<Plate> {
        let others: Vec<V> = others.iter().map(|y| [0.0, *y, 0.0]).collect();
        Plate::of([0.0, at, 0.0], &others, (BLOCK, &Rounding::of([].iter())), 0.0)
    }

    #[test]
    fn a_copy_sees_the_first_plate_and_each_block_that_reaches_it() {
        let parts = |at, others: &[f64]| plate(at, others).expect("on the plate").parts().to_vec();
        assert_eq!(parts(-20.0, &[]), [[-50.0, 50.0, 0.0, 20.0]], "one plate: air past its edge");
        assert_eq!(parts(-20.0, &[-40.0]), [[-50.0, 50.0, 0.0, 20.0], [-50.0, 50.0, -20.0, 0.0]], "two blocks that touch");
        assert_eq!(parts(-30.0, &[-60.0]), [[-50.0, 50.0, 10.0, 20.0], [-50.0, 50.0, -20.0, -10.0]], "20 mm of air between them");
        assert_eq!(parts(0.0, &[-40.0]), [BLOCK], "the first place sees its own block");
        assert!(plate(-40.0, &[-40.0]).is_none(), "a block of its own");
    }

    fn along_y(spacing: f64) -> PatternKind {
        PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 4, spacing }
    }

    /// Each row: the pitch, how many of them, is it one block, and does the stamp change.
    #[test]
    fn a_pitch_a_rounding_step_under_the_width_is_two_blocks() {
        for (pitch, n, one, asked) in [
            (40.0, 1.0, false, false),
            (1.574_803 * 25.4, 1.0, false, true),
            (1.5748 * 25.4, 1.0, false, true),
            (40.0 - 0.0127, 1.0, false, true),
            (40.0 - 0.0128, 1.0, true, false),
            (39.9, 1.0, true, false),
            (0.7874 * 25.4, 2.0, false, true),
            (0.787 * 25.4, 2.0, false, true),
            (0.787 * 25.4, 1.0, true, false),
            (19.98, 2.0, true, false),
            (40.0 / 3.0 - 0.0126, 3.0, false, true),
            (40.1, 1.0, false, false),
        ] {
            let (at, stretch, rounding) = ([0.0, -pitch * n, 0.0], stretch_of([along_y(pitch)].iter()), Rounding::of([along_y(pitch)].iter()));
            assert_eq!(in_one_block(at, BLOCK, stretch), one, "{n} x {pitch}");
            assert_eq!(Plate::of(at, &[], (BLOCK, &rounding), 0.0).is_some(), one, "{n} x {pitch}");
            assert_eq!(a_step_short(at, BLOCK, stretch), asked, "{n} x {pitch}");
        }
        assert!(a_step_short([0.0, 0.0, 5.0], BLOCK, 1.0), "along Z");
    }

    /// The numbers of a limit: a short pitch of a different folder makes a pitch near the width two blocks. That is on the safe side.
    #[test]
    fn a_short_pitch_of_a_different_folder_holds_more() {
        for (pitch, other, one) in [(39.9, None, true), (39.9, Some(5.0), false), (39.8, Some(5.0), true), (39.5, Some(1.0), false), (39.4, Some(1.0), true)] {
            let folders: Vec<PatternKind> = std::iter::once(pitch).chain(other).map(along_y).collect();
            assert_eq!(in_one_block([0.0, -pitch, 0.0], BLOCK, stretch_of(folders.iter())), one, "{pitch} beside {other:?}");
            assert!(in_one_block([0.0, -pitch, 0.0], BLOCK, stretch_of([along_y(pitch)].iter())), "{pitch} by itself");
        }
    }

    /// Two pitches of 1.968 in along X are 100 mm, and one of 1.5748 in along Y is 40 mm: each axis has its own steps.
    #[test]
    fn a_grid_counts_the_pitches_of_the_two_directions() {
        let grid = |spacing1, spacing2| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 3, spacing1, dir2: [0.0, 1.0, 0.0], count2: 3, spacing2 };
        let of = |k: PatternKind| stretch_of([k].iter());
        let (x, y) = (1.968 * 25.4, 1.5748 * 25.4);
        assert!(!in_one_block([2.0 * x, 0.0, 0.0], BLOCK, of(grid(x, 60.0))), "along X");
        assert!(!in_one_block([x, y, 0.0], BLOCK, of(grid(x, y))), "along the two");
        assert!(in_one_block([x, 20.0, 0.0], BLOCK, of(grid(x, 20.0))), "one plate");
        assert_eq!(stretch_of([].iter()), 1.0, "no folder");
        let line = |n1, n2, spacing1, spacing2| of(PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: n1, spacing1, dir2: [0.0, 1.0, 0.0], count2: n2, spacing2 });
        assert_eq!([line(1, 3, 0.05, 40.0), line(3, 1, 40.0, 0.05)], [of(along_y(40.0)); 2], "one line of a grid");
        assert_eq!(line(1, 1, 0.05, 0.05), 1.0, "one copy has no pitch");
        assert_eq!(of(PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 1, spacing: 0.05 }), 1.0, "one copy has no pitch");
        assert_eq!(stretch_of([along_y(40.0), along_y(20.0)].iter()), of(along_y(20.0)), "the shortest pitch");
    }

    /// 60 degrees between the two directions: one step along each is 277 mm along X, and along Y the two cancel each other to 40 mm.
    fn leaning(spacing1: f64, spacing2: f64) -> PatternKind {
        PatternKind::Grid { dir1: [0.0, 1.0, 0.0], count1: 2, spacing1, dir2: [0.75_f64.sqrt(), -0.5, 0.0], count2: 2, spacing2 }
    }

    /// #9871: each step of a grid that leans counts by itself. The factor alone took the two pitches in inches for one block.
    #[test]
    fn a_grid_that_leans_counts_each_step() {
        let block: Rect = [-150.0, 150.0, -20.0, 20.0];
        for (s1, s2, one, asked) in [
            (200.001, 320.002, false, false),
            (7.874 * 25.4, 12.599 * 25.4, false, true),
            (199.982, 320.0, false, true),
            (199.98, 320.0, true, false),
            (199.9, 320.0, true, false),
        ] {
            let of = Rounding::of([leaning(s1, s2)].iter());
            for side in [1.0, -1.0] {
                let at = [side * 0.75_f64.sqrt() * s2, side * (s1 - 0.5 * s2), 0.0];
                assert_eq!(of.in_one_block(at, block), one, "{s1}, {s2}");
                assert_eq!(of.a_grid_decides(at, block), asked, "{s1}, {s2}");
                assert_eq!(Plate::of(at, &[], (block, &of), 0.0).is_some(), one, "{s1}, {s2}");
            }
        }
        // The same shift between two copies of a row is one block, as before: the steps of the grid are not in it.
        let (y, x) = (39.9923, 277.0);
        assert!(Rounding::of([leaning(200.0, 320.0)].iter()).in_one_block([x, y, 0.0], block), "no shift of the grid");
        let square = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 3, spacing1: 50.0, dir2: [0.0, 1.0, 0.0], count2: 3, spacing2: 30.0 };
        assert!(!Rounding::of([square, along_y(40.0)].iter()).has_grids(), "the factor holds more along the axes");
    }

    /// The steps of a grid only take a "one block" away: whatever is held with the factor stays held.
    #[test]
    fn the_steps_of_a_grid_free_nothing() {
        let mut seed = 9871_u64;
        let mut next = |lo: f64, hi: f64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            lo + (hi - lo) * (seed >> 33) as f64 / (1_u64 << 31) as f64
        };
        let (mut more, mut one) = (0, 0);
        for _ in 0..4000 {
            let (a, b) = (next(0.0, std::f64::consts::TAU), next(0.3, 2.8));
            let (s1, s2) = (next(20.0, 200.0), next(20.0, 200.0));
            let grid = PatternKind::Grid { dir1: [a.cos(), a.sin(), 0.0], count1: 4, spacing1: s1, dir2: [(a + b).cos(), (a + b).sin(), 0.0], count2: 4, spacing2: s2 };
            let (i, j) = (next(-3.4, 3.4).round(), next(-3.4, 3.4).round());
            let at = [0, 1].map(|k| [a.cos(), a.sin()][k] * i * s1 + [(a + b).cos(), (a + b).sin()][k] * j * s2);
            // A block whose width is the shift, and up to 0.05 mm more.
            let (wide, high) = (at[0].abs() + next(0.0, 0.05), at[1].abs() + 50.0);
            let (block, of) = ([0.0, wide, 0.0, high], Rounding::of([grid].iter()));
            let (now, before) = (of.in_one_block([at[0], at[1], 0.0], block), in_one_block([at[0], at[1], 0.0], block, of.stretch));
            assert!(before || !now, "{at:?} in {block:?}");
            more += usize::from(before && !now);
            one += usize::from(now);
        }
        assert!(more > 20 && one > 100, "the two answers are in the sample: {more}, {one}");
    }

    #[test]
    fn the_box_round_the_parts_holds_the_block_beside() {
        assert_eq!(plate(-20.0, &[-40.0]).expect("plate").bounds(), (-50.0, 50.0, -20.0, 20.0));
        assert_eq!(plate(-20.0, &[]).expect("plate").bounds(), (-50.0, 50.0, 0.0, 20.0));
    }

    #[test]
    fn a_block_beside_is_in_the_key() {
        let key = |others: &[f64]| plate(-20.0, others).expect("plate").numbers().collect::<Vec<_>>();
        assert_ne!(key(&[]), key(&[-40.0]));
    }
}
