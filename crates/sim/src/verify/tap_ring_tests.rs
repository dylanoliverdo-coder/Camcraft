//! The tapped hole's own wall on the meshes that a model can have (#10189):
//! sides with points on their chords, pockets, coarse sides, a record a
//! little off the axis. Our own shapes and numbers.

use super::*;
use crate::geometry::Point3;

/// The hole of radius `r` about (`off`, 0) from `hi` down to `lo`: `n` sides
/// from the angle `turn`, each split in `split` along its chord. `open` takes
/// the part of the wall between two fractions of the way round.
#[derive(Clone, Copy)]
struct Wall {
    r: f64,
    n: usize,
    split: usize,
    turn: f64,
    off: f64,
    hi: f64,
    lo: f64,
}

fn wall(r: f64, n: usize, split: usize, hi: f64, lo: f64) -> Wall {
    Wall { r, n, split, turn: 0.0, off: 0.0, hi, lo }
}

impl Wall {
    /// The point `t` sides round from the first corner, on the chords.
    fn at(&self, t: f64, z: f64) -> Point3 {
        let corner = |k: f64| {
            let a = self.turn + k * std::f64::consts::TAU / self.n as f64;
            (self.r * a.cos(), self.r * a.sin())
        };
        let (a, b, f) = (corner(t.floor()), corner(t.floor() + 1.0), t.fract());
        Point3::new(a.0 + f * (b.0 - a.0) + self.off, a.1 + f * (b.1 - a.1), z)
    }

    fn quad(&self, t0: f64, t1: f64, hi: f64, lo: f64) -> [Triangle; 2] {
        let (a, b, c, d) = (self.at(t0, lo), self.at(t0, hi), self.at(t1, hi), self.at(t1, lo));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    }

    fn mesh(&self) -> Vec<Triangle> {
        let s = self.split as f64;
        (0..self.n * self.split).flat_map(|k| self.quad(k as f64 / s, (k + 1) as f64 / s, self.hi, self.lo)).collect()
    }

    /// The wall with a pocket through it at half its height, from `t0` to
    /// `t1` sides round: the pocket's two flanks go out from the wall.
    fn pocketed(&self, t0: f64, t1: f64) -> Vec<Triangle> {
        let (a, b) = (self.lo + (self.hi - self.lo) * 0.6, self.lo + (self.hi - self.lo) * 0.3);
        let mut out = Vec::new();
        for k in 0..self.n {
            let (k0, k1) = (k as f64, (k + 1) as f64);
            out.extend(self.quad(k0, k1, self.hi, a));
            out.extend(self.quad(k0, k1, b, self.lo));
            for (from, to) in [(k0, k1.min(t0)), (k0.max(t1), k1)] {
                if to > from {
                    out.extend(self.quad(from, to, a, b));
                }
            }
        }
        for t in [t0, t1] {
            let (p, q) = (self.at(t, a), self.at(t, b));
            let far = |p: Point3| Point3::new(p.x * 2.0, p.y * 2.0, p.z);
            out.extend([Triangle::new(p, q, far(q)), Triangle::new(p, far(q), far(p))]);
        }
        out
    }
}

fn hole(radius: f64, major: f64, floor_z: f64) -> TappedHole {
    TappedHole { xy: [0.0, 0.0], radius, thread_radius: major, entry_z: 20.0, floor_z, bottom_z: 4.0 }
}

fn inside(h: TappedHole, model: &[Triangle]) -> usize {
    inside_the_tapped_wall(&[h], &[model], model).len()
}

#[test]
fn a_smaller_hole_with_points_on_its_chords_is_not_the_tapped_wall() {
    // The two jobs of review 6570104904, and its M8 row.
    for (up, low, n, split, major) in [(5.3, 5.25, 24, 3, 6.0), (5.15, 5.1, 22, 3, 6.0), (3.4, 3.375, 24, 4, 4.0), (3.4, 3.375, 32, 4, 4.0)] {
        for radius in [up, major] {
            let mut model = wall(up, n, split, 20.0, 12.0).mesh();
            assert_eq!(inside(hole(radius, major, 4.0), &model), 0, "{up} alone, {n} sides in {split}");
            model.extend(wall(low, n, split, 12.0, -10.0).mesh());
            let all = 2 * n * split;
            assert_eq!(inside(hole(radius, major, 4.0), &model), all, "{up} over {low}, record {radius}, {n} sides in {split}");
        }
    }
}

#[test]
fn a_pocket_with_its_edges_on_a_side_of_a_coarse_hole_is_not_a_smaller_hole() {
    for n in [16, 18, 20, 24, 48] {
        for (t0, t1) in [(0.5, 2.5), (0.3, 0.7), (1.0, 3.5), (0.5, n as f64 / 2.0)] {
            let model = wall(3.4, n, 1, 20.0, -10.0).pocketed(t0, t1);
            for radius in [3.4, 4.0] {
                assert_eq!(inside(hole(radius, 4.0, 4.0), &model), 0, "{n} sides, pocket {t0} to {t1}, record {radius}");
            }
        }
    }
}

#[test]
fn a_record_a_little_off_the_axis_reads_the_axis_of_the_model() {
    for off in [0.004, 0.006, 0.01, 0.015, 0.02, 0.03, 0.049] {
        for n in [48, 96] {
            for radius in [3.4, 4.0] {
                let one = Wall { off, ..wall(3.4, n, 1, 20.0, -10.0) };
                assert_eq!(inside(hole(radius, 4.0, 4.0), &one.mesh()), 0, "one hole off by {off}, record {radius}");
                // The step is read about that axis too.
                let mut two = Wall { off, ..wall(3.4, n, 1, 20.0, 12.0) }.mesh();
                two.extend(Wall { off, ..wall(3.35, n, 1, 12.0, -10.0) }.mesh());
                assert_eq!(inside(hole(radius, 4.0, 4.0), &two), 2 * n, "a step off by {off}, record {radius}");
            }
        }
    }
    // Farther off, the record names a different place, and it is refused.
    let far = Wall { off: 0.2, ..wall(3.4, 96, 1, 20.0, -10.0) };
    assert!(inside(hole(3.4, 4.0, 4.0), &far.mesh()) > 0);
}

#[test]
fn two_meshes_of_one_hole_are_one_wall_and_a_flat_is_not() {
    let mut model = wall(3.4, 96, 1, 20.0, 12.0).mesh();
    let fine = model.clone();
    model.extend(Wall { turn: 0.1, ..wall(3.4, 20, 2, 12.0, -10.0) }.mesh());
    assert_eq!(inside(hole(4.0, 4.0, 4.0), &model), 0, "a coarse mesh under a fine one");
    // 16 sides beside 96 on one circle: a polygon and a coarse mesh have the same
    // shape, so it is not proven. A record as wide as its flats says it.
    let model = [fine, Wall { turn: 0.1, ..wall(3.4, 16, 2, 12.0, -10.0) }.mesh()].concat();
    assert_eq!(inside(hole(4.0, 4.0, 4.0), &model), 64);
    let width = narrowest_width(&hole(4.0, 4.0, 4.0), &[&model]).expect("open");
    assert!((width - 6.8 * (std::f64::consts::PI / 16.0).cos()).abs() < 1e-9, "{width}");
    assert_eq!(inside(hole(width / 2.0, 4.0, 4.0), &model), 0);
    // One flat, 0.2 mm inside a fine hole, with its two ends on the circle.
    let mut flat = wall(3.4, 96, 1, 20.0, -10.0).mesh();
    let half = (3.2f64 / 3.4).acos();
    let (a, b) = ((3.4 * half.cos(), -3.4 * half.sin()), (3.4 * half.cos(), 3.4 * half.sin()));
    flat.push(Triangle::new(Point3::new(a.0, a.1, 5.0), Point3::new(b.0, b.1, 5.0), Point3::new(b.0, b.1, 9.0)));
    assert_eq!(inside(hole(3.4, 4.0, 4.0), &flat), 1);
}

#[test]
fn a_side_over_or_under_a_smaller_hole_does_not_excuse_it() {
    // Two coarse meshes of 6.8 mm, turned half a side against each other. The
    // hole of 6.76 mm between them has each of its sides on a chord of one of
    // the two in plan, but at a different height.
    let half = std::f64::consts::PI / 25.0;
    let low = 3.4 * half.cos() / (half / 2.0).cos();
    assert!((3.4 - low - 0.02).abs() < 0.001, "the step is 0.02 mm: {low}");
    let mut model = wall(3.4, 25, 1, 20.0, 14.0).mesh();
    model.extend(Wall { turn: half, ..wall(3.4, 25, 1, 8.0, -10.0) }.mesh());
    model.extend(Wall { turn: half / 2.0, ..wall(low, 50, 1, 14.0, 8.0) }.mesh());
    for radius in [3.4, 4.0] {
        assert_eq!(inside(hole(radius, 4.0, 4.0), &model), 100, "record {radius}");
    }
}

#[test]
fn a_hole_with_draft_over_a_straight_smaller_hole_is_the_tapped_wall() {
    // 6.9 mm at the top, 6.8 mm at z 12, then a straight hole.
    let model = |low: f64, n: usize| {
        let (up, down) = (wall(3.45, n, 1, 20.0, 12.0), wall(3.4, n, 1, 20.0, 12.0));
        let mut out: Vec<Triangle> = (0..n)
            .flat_map(|k| {
                let (a, b) = (k as f64, (k + 1) as f64);
                [Triangle::new(down.at(a, 12.0), up.at(a, 20.0), up.at(b, 20.0)), Triangle::new(down.at(a, 12.0), up.at(b, 20.0), down.at(b, 12.0))]
            })
            .collect();
        out.extend(wall(low, n, 1, 12.0, -10.0).mesh());
        out
    };
    for n in [24, 48, 96] {
        assert_eq!(inside(hole(4.0, 4.0, 4.0), &model(3.35, n)), 2 * n, "{n} sides, 6.7 mm under it");
        assert_eq!(inside(hole(4.0, 4.0, 4.0), &model(3.4, n)), 0, "{n} sides, 6.8 mm under it");
        assert_eq!(inside(hole(3.35, 4.0, 4.0), &model(3.35, n)), 0, "{n} sides, the 6.7 mm hole declared");
    }
}

#[test]
fn a_hole_under_the_floor_of_its_record_is_no_smaller_hole() {
    // The plate over z 12 is away, or it has a counterbore wider than the
    // thread. The record ends there, and the tap goes on to z 4.
    for (n, split) in [(16, 1), (18, 4), (24, 3), (48, 2)] {
        for off in [0.0, 0.03] {
            let low = |r: f64| Wall { off, ..wall(r, n, split, 12.0, -10.0) }.mesh();
            for over in [Vec::new(), wall(5.0, n, 1, 20.0, 12.0).mesh()] {
                let with = |r: f64| [over.clone(), low(r)].concat();
                let all = 2 * n * split;
                assert_eq!(inside(hole(3.4, 4.0, 12.0), &with(3.4)), 0, "{n} sides, off {off}: its own hole");
                assert_eq!(inside(hole(3.4, 4.0, 12.0), &with(3.5)), 0, "{n} sides, off {off}: a wider hole");
                assert_eq!(inside(hole(3.4, 4.0, 12.0), &with(3.35)), all, "{n} sides, off {off}: a smaller hole");
            }
        }
    }
}

struct Rng(u64);

impl Rng {
    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.within(0.0, n as f64) as usize).min(n - 1)
    }
}

#[test]
fn each_random_step_is_found_and_no_plain_hole_is() {
    // One to three lengths of hole, each with a mesh of its own. The judge is
    // the drawing: a length that is smaller than the widest one is inside.
    let mut g = Rng(0x1234_5678_9ABC_DEF1);
    let mut wrong = 0;
    let jobs: usize = std::env::var("CAMCRAFT_TAP_RING_JOBS").ok().and_then(|v| v.parse().ok()).unwrap_or(1200);
    for job in 0..jobs {
        let own = g.within(3.35, 6.0);
        let off = if g.pick(2) == 0 { g.within(-0.049, 0.049) } else { 0.0 };
        let cuts = [vec![20.0, -10.0], vec![20.0, 12.0, -10.0], vec![20.0, 14.0, 8.0, -10.0]][g.pick(3)].clone();
        let step = [0.0, 0.0, 0.02, 0.05, 0.2][g.pick(5)];
        let small = g.pick(cuts.len() - 1);
        // The plate over the rest can be away.
        let gone = cuts.len() > 2 && g.pick(5) == 0;
        let mut model = Vec::new();
        let mut drawn = Vec::new();
        let mut sags: Vec<(f64, f64)> = Vec::new();
        let mut turns: Vec<(usize, f64)> = Vec::new();
        for (k, z) in cuts.windows(2).enumerate() {
            let r = if k == small && cuts.len() > 2 { own - step } else { own };
            let n = [16, 18, 22, 24, 32, 48, 96, 200][g.pick(8)];
            let w = Wall { turn: g.within(0.0, 6.0), off, ..wall(r, n, 1 + g.pick(4), z[0], z[1]) };
            let t0 = g.within(0.0, n as f64 * 0.4);
            let mesh = if g.pick(3) == 0 { Wall { split: 1, ..w }.pocketed(t0, t0 + g.within(0.2, n as f64 * 0.5)) } else { w.mesh() };
            if k > 0 || !gone {
                drawn.push((z[0], r));
                if z[0] > 4.0 {
                    turns.push((n, w.turn.rem_euclid(std::f64::consts::TAU / n as f64)));
                    sags.push((r, r * (1.0 - (std::f64::consts::PI / n as f64).cos())));
                }
                model.extend(mesh);
            }
        }
        // The file rounds each corner: five decimals, or three.
        let unit = if g.pick(4) == 0 { 1e3 } else { 1e5 };
        let round = |p: Point3| Point3::new((p.x * unit).round() / unit, (p.y * unit).round() / unit, p.z);
        let model: Vec<_> = model.iter().map(|t| Triangle::new(round(t.a), round(t.b), round(t.c))).collect();
        let radius = if g.pick(2) == 0 { own } else { own + 0.6 };
        // The record ends at the end of the tap, or at the end of a length. The
        // hole that is meant is the widest one down to there, else the record's.
        let floor = [4.0, cuts[1].max(4.0)][g.pick(2)];
        let meant = drawn.iter().filter(|d| d.0 > floor).map(|d| d.1).reduce(f64::max).unwrap_or(radius);
        let is_step = drawn.iter().any(|d| d.0 > 4.0 && d.1 < meant);
        // Sides deeper than 0.05 mm (or than those of an 18-gon) beside a different
        // mesh of the circle are not proven: held. One near the line is not judged.
        let own_sags = || sags.iter().filter(|s| (s.0 - meant).abs() < 1e-9).map(|s| s.1);
        let most = own_sags().fold(0.0, f64::max);
        let line = WALL_SAG.min(FINE * own);
        // Two lengths with one count of sides that happen to stand in one line are one
        // prism, or the wider one stays behind the outline of the other: not judged.
        let in_line = turns.iter().enumerate().any(|(k, t)| {
            turns[..k].iter().any(|o| {
                let (turn, by) = (std::f64::consts::TAU / t.0 as f64, (t.1 - o.1).abs());
                t.0 == o.0 && by.min(turn - by) * own * (turn / 2.0).sin() < step + 0.02
            })
        });
        if (most - line).abs() < 0.002 || in_line {
            continue;
        }
        // The coarse sides of a slightly wider hole can stand inside the own wall, as
        // the flats of a polygon do: held too.
        let dip = sags.iter().filter(|s| s.0 > meant + WALL_TOL).map(|s| meant - WALL_TOL - (s.0 - s.1)).fold(f64::NEG_INFINITY, f64::max);
        if dip.abs() < 0.002 {
            continue;
        }
        let is_step = is_step || dip > 0.0 || (most > line && own_sags().count() > 1);
        let found = inside(hole(radius, own + 0.6, floor), &model);
        assert_eq!(found > 0, is_step, "job {job}: own {own}, step {step} at {small} of {cuts:?}, off {off}, record {radius} to {floor}, unit {unit}: gone {gone}: {found} of {}", model.len());
        wrong += usize::from(is_step);
    }
    assert!(wrong * 5 > jobs && wrong * 5 < jobs * 4, "{wrong} of {jobs}");
}
