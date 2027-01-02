//! Tests of where a leaning nose can be (#10179); our own shapes. The law is read against points of the nose, which are put in place
//! here on the ways that two kinds of machine turn, and share no code with the bound.

use super::*;
use crate::cl::{ArcPlane, angles_to_axis};
use crate::geo2d::Point2;

const LEN: f64 = 110.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The nose of the issue: 90 wide, 70 mm over the tip.
fn nose() -> Nose {
    Nose { radius: 45.0, foot: 70.0, allow: 0.01 }
}

fn block(x: f64, y: f64, z: f64) -> Aabb {
    Aabb { min: p(-x / 2.0, -y / 2.0, 0.0), max: p(x / 2.0, y / 2.0, z) }
}

fn go(kind: MoveKind, a: Point3, b: Point3, axis: V) -> Move {
    Move::new(kind, a, b, None).with_axis(axis)
}

fn tilt(b_deg: f64) -> V {
    let (s, c) = b_deg.to_radians().sin_cos();
    [s, 0.0, c]
}

#[test]
fn a_leaning_nose_is_named_only_at_the_block() {
    let b = block(100.0, 120.0, 100.0);
    let at = |tip: Point3, axis: V| nose().leans_into(&Toolpath::new(vec![go(MoveKind::Feed, tip, tip, axis)]), LEN, &b);
    assert!(at(p(0.0, 0.0, 10.0), tilt(30.0)), "70 mm along the tool is Z 70.6 less the half width");
    assert!(!at(p(0.0, 0.0, 95.0), tilt(30.0)));
    assert!(!at(p(50.0, 0.0, 50.0), [1.0, 0.0, 0.0]), "the nose is beside the block");
}

/// The middle of a face over the block says nothing of a nose with no stated width: 45 degrees over, its low side is under the top.
#[test]
fn a_leaning_nose_of_no_stated_width_is_clear_of_no_block_that_its_face_can_reach() {
    let b = block(100.0, 120.0, 100.0);
    let c = std::f64::consts::FRAC_1_SQRT_2;
    let at = |tip: Point3, axis: V| Toolpath::new(vec![go(MoveKind::Feed, tip, tip, axis)]);
    let bare = Nose { radius: 0.0, ..nose() };
    let path = at(p(-30.0, 0.0, 55.0), [c, 0.0, c]);
    assert!(55.0 + 70.0 * c > 100.0 && !bare.leans_into(&path, 0.0, &b), "the middle of the face is over the block");
    assert!(nose().leans_into(&path, LEN, &b), "a nose of 90 there is not");
    // The far corner of the block is (80 + 45) cos 45 = 88 mm along the tool from this tip, and the face is at 70.
    assert!(bare.any_width_leans_into(&path, &b));
    // 30 mm further on it is (50 + 45) cos 45 = 67 mm: the plane of the face is past the block, and no width reaches it.
    assert!(!bare.any_width_leans_into(&at(p(0.0, 0.0, 55.0), [c, 0.0, c]), &b));
    // Upright, the rule is the one of an upright tool.
    for z in [20.0, 29.9, 30.0, 40.0] {
        let path = at(p(0.0, 0.0, z), [0.0, 0.0, 1.0]);
        assert_eq!(bare.any_width_leans_into(&path, &b), bare.goes_under(&path, 100.0), "Z {z}");
    }
}

/// The job of the review: a slot at B60, over blocks that end before the two ends of the slot, with the numbers that were posted.
#[test]
fn a_nose_that_only_crosses_the_block_between_the_ends_of_a_move_is_named() {
    for (wide, end) in [(120.0, 80.0), (20.0, 40.0), (60.0, 80.0), (20.0, 80.0), (20.0, 57.0)] {
        let b = block(160.0, wide, 100.0);
        for kind in [MoveKind::Feed, MoveKind::Rapid] {
            let (start, a, to) = (p(-70.616, -end, 300.0), p(-70.616, -end, 99.067), p(-70.616, end, 99.067));
            let path = Toolpath::new(vec![go(MoveKind::Rapid, start, a, tilt(60.0)), go(kind, a, to, tilt(60.0))]);
            assert!(nose().leans_into(&path, LEN, &b), "{wide} {end} {kind:?}");
            assert!(Nose { radius: 0.0, ..nose() }.any_width_leans_into(&path, &b), "{wide} {end} {kind:?}");
            // 20 mm higher the whole nose is over the block, on the whole move.
            let up = |q: Point3| p(q.x, q.y, q.z + 20.0);
            let path = Toolpath::new(path.moves.iter().map(|m| Move { from: up(m.from), to: up(m.to), ..*m }).collect());
            assert!(!nose().leans_into(&path, LEN, &b), "{wide} {end} {kind:?}");
        }
    }
}

/// A small stream of numbers from 0 to 1.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn from(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.roll()
    }
}

/// Is a point of the nose in the block, 0.05 mm or more from its sides? `tip` and `axis` give the tool at a part of the move.
fn hit(tip: impl Fn(f64) -> V, axis: impl Fn(f64) -> V, b: &Aabb) -> bool {
    let n = nose();
    (0..=60).any(|i| {
        let t = f64::from(i) / 60.0;
        let (o, a) = (tip(t), axis(t));
        // Two directions across the axis.
        let u = if a[2].abs() < 0.9 { [a[1], -a[0], 0.0] } else { [0.0, a[2], -a[1]] };
        let long = u[0].hypot(u[1]).hypot(u[2]);
        let u = u.map(|u| u / long);
        let v = [a[1] * u[2] - a[2] * u[1], a[2] * u[0] - a[0] * u[2], a[0] * u[1] - a[1] * u[0]];
        (0..24).flat_map(|k| [0.0, 0.5, 1.0].map(move |r| (k, r))).flat_map(|(k, r)| [0.0, 0.1, 0.4, 1.0].map(move |h| (k, r, h))).any(|(k, r, h)| {
            let (s, c) = (f64::from(k) * std::f64::consts::TAU / 24.0).sin_cos();
            let q = [0, 1, 2].map(|k| o[k] + a[k] * (n.foot + h * LEN) + r * n.radius * (c * u[k] + s * v[k]));
            (0..3).all(|k| q[k] > at(b.min)[k] + 0.05 && q[k] < at(b.max)[k] - 0.05)
        })
    })
}

/// Each kind of move with a leaning tool: straight, up and down, arcs in the three planes, helices, and turns of the axis on the way of
/// a machine that turns in A and B and of one that turns in B and C. A nose with a point in the block is named.
#[test]
fn a_leaning_nose_in_the_block_is_named_on_each_kind_of_move() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let (mut hits, mut clear, mut turned) = (0, 0, 0);
    for case in 0..6000 {
        let b = block(dice.from(8.0, 200.0), dice.from(8.0, 200.0), 100.0);
        let far = |dice: &mut Dice| p(dice.from(-160.0, 160.0), dice.from(-160.0, 160.0), dice.from(20.0, 190.0));
        let (from, to) = (far(&mut dice), far(&mut dice));
        let kind = if case % 2 == 0 { MoveKind::Feed } else { MoveKind::Rapid };
        // The letters of the two ends. The B and C machine can go more than half a turn in C.
        let polar = case % 3 == 2;
        let most = if case % 5 == 0 { 90.0 } else { 44.0 };
        let ends = [0, 1].map(|_| if polar { [0.0, dice.from(0.0, most), dice.from(-300.0, 300.0)] } else { [dice.from(-most, most) * 0.7, dice.from(-most, most) * 0.7, 0.0] });
        let turns = case % 3 != 0;
        let ends = if turns { ends } else { [ends[1]; 2] };
        let axis = |t: f64| angles_to_axis([0, 1, 2].map(|k| ends[0][k] + t * (ends[1][k] - ends[0][k]))).expect("an axis");
        let mut m = go(kind, from, to, axis(1.0));
        if case % 4 == 3 {
            let plane = [ArcPlane::Xy, ArcPlane::Xz, ArcPlane::Yz][case / 4 % 3];
            let (u, v) = match plane {
                ArcPlane::Xy => ((from.x, from.y), (to.x, to.y)),
                ArcPlane::Xz => ((from.x, from.z), (to.x, to.z)),
                ArcPlane::Yz => ((from.y, from.z), (to.y, to.z)),
            };
            // The middle of the two ends: half a circle.
            m = m.with_arc_in(Point2::new(0.5 * (u.0 + v.0), 0.5 * (u.1 + v.1)), dice.roll() < 0.5, plane);
        }
        let runs = m.segments3(1e-4);
        let tip = |t: f64| {
            let s = t * runs.len() as f64;
            let k = (s as usize).min(runs.len() - 1);
            let ((a, b), s) = (runs[k], s - k as f64);
            [a.x + s * (b.x - a.x), a.y + s * (b.y - a.y), a.z + s * (b.z - a.z)]
        };
        let path = Toolpath::new(vec![go(MoveKind::Rapid, from, from, axis(0.0)), m]);
        let named = nose().leans_into(&path, LEN, &b);
        if hit(tip, axis, &b) {
            hits += 1;
            turned += usize::from(turns);
            assert!(named, "case {case}: {m:?} from {:?}", axis(0.0));
            assert!(nose().any_width_leans_into(&path, &b), "case {case}: {m:?}");
        } else {
            clear += usize::from(!named);
        }
    }
    assert!(hits > 1000 && turned > 600 && clear > 1000, "{hits} hits, {turned} with a turn, {clear} clear");
}

#[test]
fn what_is_no_number_or_turns_the_part_is_near() {
    let b = block(10.0, 10.0, 10.0);
    let over = Toolpath::new(vec![go(MoveKind::Feed, p(0.0, 0.0, 900.0), p(1.0, 0.0, 900.0), tilt(20.0))]);
    let near = |path: &Toolpath| (nose().leans_into(path, LEN, &b), nose().any_width_leans_into(path, &b));
    assert_eq!(near(&over), (false, false));
    let with = |change: fn(&mut Move)| {
        let mut path = over.clone();
        change(&mut path.moves[0]);
        near(&path)
    };
    assert_eq!(with(|m| m.to.x = f64::NAN), (true, true));
    assert_eq!(with(|m| m.axis = Some([0.0; 3])), (true, true));
    assert_eq!(with(|m| m.rotary = Some(90.0)), (true, true));
}
