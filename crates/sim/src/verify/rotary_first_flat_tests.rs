//! Pins of the proof that a first turn is clear (#10108): a flat and a square
//! bar fill little of the cylinder that holds them.
//!
//! What strikes is asked of points of the tool in the exact box, not of the
//! law. Provenance: our own fixtures; the bars, the poses and the holder are
//! those of issue #10108. The rates are inputs, not those of a machine.

use super::super::super::rotary_geom::Shape;
use super::*;

/// Half the length of each bar of the issue, mm.
const HALF: f64 = 25.0;
/// The spindle housing of the built-in tilt head on top of the holder.
const HOUSING: Option<(f64, f64, f64)> = Some((160.0, 45.0, 110.0));

/// The size of a bar along X: in Y, in Z, and half its length.
type Size = (f64, f64, f64);

/// A box along X, `w` wide in Y, from `z0` to `z1`.
fn boxed(w: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    long_box(w, z0, z1, HALF)
}

fn long_box(w: f64, z0: f64, z1: f64, half: f64) -> Vec<Triangle> {
    let at = |k: usize| Point3::new(if k & 1 == 0 { -half } else { half }, if k & 2 == 0 { -w / 2.0 } else { w / 2.0 }, if k & 4 == 0 { z0 } else { z1 });
    let sides = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    sides.iter().flat_map(|&[a, b, c, d]| [Triangle::new(at(a), at(b), at(c)), Triangle::new(at(a), at(c), at(d))]).collect()
}

/// The ball of radius 3 with a holder of d63 from 100 mm.
fn wide() -> Cutter {
    Cutter { shank_len: 90.0, holder_radius: 31.5, holder_len: 60.0, ..cutter() }
}

/// The first pose `a`, `b`, 3 mm past the end of the bar, at the radius of a
/// clearance 10 mm over its corners.
fn pose_at((w, h, half): Size, (a, b, a_outer): (f64, f64, bool)) -> FirstTurn {
    let clear = (w / 2.0).hypot(h / 2.0) + 10.0;
    let mut t = FirstTurn { to: Point3::ZERO, from_z: clear, joints: [a, b], a_outer };
    let n = t.axis(1.0, 1.0);
    let r = clear / n[1].hypot(n[2]);
    t.to = Point3::new(-half - 3.0, r * n[1], r * n[2]);
    t.from_z = clear.max(t.to.z);
    t
}

fn law_on((w, h, half): Size) -> FirstTurnLaw {
    let coarse = RotaryLaw { cell: 2.0, ..LAW };
    FirstTurnLaw::new(&AX, (None, None), &long_box(w, -h / 2.0, h / 2.0, half), &wide(), &coarse).unwrap_or_else(|e| panic!("{e}"))
}

fn proof_on((w, h, half): Size, housing: Option<(f64, f64, f64)>) -> FirstTurnProof {
    FirstTurnProof::new(&AX, (None, None), &long_box(w, -h / 2.0, h / 2.0, half), &wide(), housing).expect("a proof")
}

/// The way from the nearest point of the tool to the box at one place, mm.
/// The points are on the skin of each piece, at most 6 mm apart along it.
fn way_to_the_box((w, h, half): Size, reach: &Reach, tip: Point3, axis: V3) -> f64 {
    let e1 = unit(cross(axis, if axis[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] })).expect("a side");
    let e2 = cross(axis, e1);
    let mut least = f64::INFINITY;
    for (piece, ..) in shapes(&reach.atoms, tip, axis, 0.0, reach.pilot) {
        let (a, b, r) = piece.ends();
        let run = sub(b, a);
        let rows = (dot(run, run).sqrt() / 6.0).ceil().max(1.0) as usize;
        let radii: &[f64] = if matches!(piece, Shape::Cyl { .. }) { &[0.3, 0.6, 1.0] } else { &[0.7] };
        for (i, k, part) in (0..=rows).flat_map(|i| (0..24).flat_map(move |k| radii.iter().map(move |p| (i, k, p)))) {
            let (s, c) = (f64::from(k) * std::f64::consts::TAU / 24.0).sin_cos();
            let p = add_s(add_s(add_s(a, run, i as f64 / rows as f64), e1, r * part * c), e2, r * part * s);
            let out = [p[0].abs() - half, p[1].abs() - w / 2.0, p[2].abs() - h / 2.0];
            let far = out.map(|v| v.max(0.0));
            least = least.min(if out.iter().all(|v| *v < 0.0) { out.into_iter().fold(f64::NEG_INFINITY, f64::max) } else { dot(far, far).sqrt() });
        }
    }
    least
}

/// The nearest that the tool gets to the box with Z, A and B each at any of
/// `n` + 1 fractions: each order and each ratio of the speeds is in there.
fn nearest(size: Size, reach: &Reach, t: &FirstTurn, n: usize) -> f64 {
    let at = |k: usize| k as f64 / n as f64;
    let mut least = f64::INFINITY;
    for (z, a, b) in (0..=n).flat_map(|z| (0..=n).flat_map(move |a| (0..=n).map(move |b| (z, a, b)))) {
        let (tip, axis) = t.place([at(z), at(a), at(b)]);
        least = least.min(way_to_the_box(size, reach, tip, axis));
    }
    least
}

/// The turns of the issue, that were refused with one stated rate or none. The
/// spindle housing is clear of these short bars too.
#[test]
fn a_right_job_on_a_flat_or_square_bar_is_proven_clear() {
    let jobs = [((60.0, 8.0, HALF), 82.286, 180.0, 5.0), ((20.0, 100.0, HALF), 80.485, 180.0, 15.0), ((50.0, 50.0, HALF), 90.0, 90.0, 5.0), ((50.0, 50.0, HALF), 80.0, 180.0, 5.0), ((50.0, 50.0, HALF), 45.0, 180.0, 1.0)];
    for (size, a, b, least) in jobs {
        let (proof, t) = (proof_on(size, HOUSING), pose_at(size, (a, b, false)));
        let near = nearest(size, &proof.reach, &t, 20);
        assert!(near > least, "{size:?} A{a} B{b}: the tool is {near} mm from the bar");
        assert!(proof.clears(&t), "{size:?} A{a} B{b}");
    }
}

/// A sweep of poses in the two nests, with the housing and without it. Where one
/// place of the axes strikes, nothing is proven. The other law agrees: it finds
/// no strike on a turn that is proven clear.
#[test]
fn no_strike_on_a_flat_bar_is_proven_clear() {
    let (mut struck, mut freed, mut by_housing) = (0, 0, 0);
    for size in [(60.0, 8.0, HALF), (20.0, 100.0, HALF), (50.0, 50.0, HALF), (20.0, 100.0, 200.0)] {
        let (law, bare, whole) = (law_on(size), proof_on(size, None), proof_on(size, HOUSING));
        let poses = [-100.0, -80.0, -45.0, 20.0, 65.0, 82.0, 110.0].into_iter().flat_map(|a| [0.0, 90.0, 180.0].map(|b| (a, b)));
        for (a, b, a_outer) in poses.flat_map(|(a, b)| [false, true].map(|outer| (a, b, outer))) {
            let t = pose_at(size, (a, b, a_outer));
            let off = t.to.y.hypot(t.to.z);
            if off.is_nan() || off > 300.0 {
                continue; // a tool along the bar has no such pose
            }
            let what = format!("{size:?} A{a} B{b}, A outside {a_outer}");
            for proof in [&bare, &whole] {
                let near = nearest(size, &proof.reach, &t, 10);
                assert!(near > 0.0 || !proof.clears(&t), "a strike is proven clear: {what}: {near} mm");
                struck += usize::from(near < 0.0);
            }
            assert!(bare.clears(&t) || !whole.clears(&t), "the housing frees nothing: {what}");
            by_housing += usize::from(bare.clears(&t) && !whole.clears(&t));
            if bare.clears(&t) {
                let is = law.strikes(&t, &turn_ways(travel(&t), [None; 3]));
                assert!(!matches!(is, Ok(Some(_))), "{what}: {is:?}");
                freed += usize::from(is.is_err());
            }
        }
    }
    assert!(struck > 20 && freed > 5 && by_housing > 2, "struck {struck}, freed {freed}, held by the housing {by_housing}");
}

/// The case of the review of #10108: the holder passes this long bar, and the
/// housing over it goes 10 mm into it with B near 99 degrees.
#[test]
fn the_spindle_housing_is_in_the_proof() {
    let size = (20.0, 100.0, 200.0);
    let t = pose_at(size, (45.0, 180.0, false));
    let (bare, whole) = (proof_on(size, None), proof_on(size, HOUSING));
    let (tip, axis) = t.place([0.0, 0.0, 99.0 / 180.0]);
    assert!(way_to_the_box(size, &bare.reach, tip, axis) > 0.0 && way_to_the_box(size, &whole.reach, tip, axis) < -5.0);
    assert!(bare.clears(&t) && !whole.clears(&t));
    for housing in [(160.0, 45.0, f64::INFINITY), (f64::NAN, 45.0, 110.0), (160.0, -1.0, 110.0)] {
        assert!(FirstTurnProof::new(&AX, (None, None), &boxed(20.0, -50.0, 50.0), &wide(), Some(housing)).is_none(), "{housing:?}");
    }
}

/// A table goes round to the same pose the other way: the case of the review.
#[test]
fn the_other_way_round_is_a_turn_of_its_own() {
    let size = (60.0, 40.0, 60.0);
    let mut t = pose_at(size, (60.0, 180.0, false));
    t.to.x = 63.0;
    let other = FirstTurn { joints: [60.0, -180.0], ..t };
    let proof = proof_on(size, None);
    assert!(nearest(size, &proof.reach, &other, 24) < -5.0);
    assert!(proof.clears(&t) && !proof.clears(&other));
}

/// The field reads the place between the line of the work and its skin as
/// metal. The planes do not free a tool there: it is held, as before.
#[test]
fn a_tool_between_the_work_and_its_line_is_held() {
    let law = FirstTurnLaw::new(&AX, (None, None), &boxed(20.0, -40.0, -30.0), &cutter(), &LAW).unwrap_or_else(|e| panic!("{e}"));
    let t = FirstTurn { to: Point3::new(0.0, 0.0, -20.0), from_z: 30.0, joints: [0.0, 0.0], a_outer: true };
    assert!(matches!(law.strikes(&t, &[TurnWay::Stops(vec![[1.0; 3]])]), Ok(Some(_))));
    let proof = FirstTurnProof::new(&AX, (None, None), &boxed(20.0, -40.0, -30.0), &cutter(), None).expect("a proof");
    assert!(!proof.clears(&t));
}

/// The planes see a flat end of the holder as flat, and the tip of the tool
/// goes down no farther than the plane lets it.
#[test]
fn a_piece_is_clear_only_after_the_whole_of_its_move() {
    let ends = [[-HALF, 0.0, 0.0], [HALF, 0.0, 0.0]];
    let hull = Hull::of(ends, [1.0, 0.0, 0.0], (None, None), &boxed(20.0, -10.0, 10.0)).expect("planes");
    let up = [0.0, 0.0, 1.0];
    let (tip, disc) = (Point3::new(0.0, 0.0, 15.0), Shape::Cyl { p0: [0.0, 0.0, 15.0], ax: up, len: 50.0, r: 30.0 });
    let ball = Shape::Sph { c: [0.0, 0.0, 15.0], r: 3.0 };
    assert!(hull.clears(&disc, tip, 4.9, 0.0) && !hull.clears(&disc, tip, 5.1, 0.0));
    assert!(hull.clears(&ball, tip, 1.9, 0.0) && !hull.clears(&ball, tip, 2.1, 0.0));
    // The far rim is 58.3 mm from the tip, and the far side of the ball 3 mm.
    assert!(hull.clears(&disc, tip, 0.0, 4.9 / 58.31) && !hull.clears(&disc, tip, 0.0, 5.1 / 58.31));
    assert!(hull.clears(&ball, tip, 0.0, 1.9 / 3.0) && !hull.clears(&ball, tip, 0.0, 2.1 / 3.0));
    assert!(hull.clears(&disc, tip, 2.4, 2.4 / 58.31) && !hull.clears(&disc, tip, 2.6, 2.6 / 58.31));
}

/// Parts that are left when the count is used up are not clear.
#[test]
fn a_proof_that_is_not_done_is_no_proof() {
    let size = (60.0, 8.0, HALF);
    let (proof, t) = (proof_on(size, None), pose_at(size, (82.286, 180.0, false)));
    assert!(proof.clears(&t) && !proof.clears_in(&t, 100));
    assert!(!proof.clears(&FirstTurn { from_z: f64::NAN, ..t }));
}

/// The field is asked only for places that no plane clears: it is the slow
/// part of a turn that is not proven.
#[test]
fn a_place_in_front_of_a_plane_is_not_looked_up() {
    let size = (100.0, 100.0, HALF);
    let (law, t) = (law_on(size), pose_at(size, (80.0, 180.0, false)));
    let bare = Reach { hull: None, ..law_on(size).reach };
    let mut spared = 0;
    for way in turn_ways(travel(&t), [None; 3]) {
        let _ = law.reach.read(&t, &way, &mut |tip, axis| {
            assert!(!law.reach.apart(tip, axis), "{way:?}: {tip:?} {axis:?}");
            false
        });
        let _ = bare.read(&t, &way, &mut |tip, axis| {
            spared += usize::from(law.reach.apart(tip, axis));
            false
        });
    }
    assert!(spared > 0, "the turn goes through the empty part of the cylinder");
}

/// Z goes down along the side of the bar: that way does not go to the plane.
#[test]
fn a_piece_beside_the_bar_can_go_down() {
    let hull = Hull::of([[-HALF, 0.0, 0.0], [HALF, 0.0, 0.0]], [1.0, 0.0, 0.0], (None, None), &boxed(20.0, -10.0, 10.0)).expect("planes");
    let ball = |y: f64| Shape::Sph { c: [0.0, y, 0.0], r: 3.0 };
    assert!(hull.clears(&ball(15.0), Point3::new(0.0, 15.0, 0.0), 50.0, 0.0));
    assert!(!hull.clears(&ball(12.9), Point3::new(0.0, 12.9, 0.0), 50.0, 0.0));
}

/// The mesh of a declared round is inside it (#9852). A ball that is 0.1 mm in
/// the round is outside the planes of the mesh alone.
#[test]
fn the_planes_have_the_true_round_behind_them() {
    let mut mesh = bar(60.0);
    for k in 0..32 {
        let (rim, next) = (mesh[2 * k], mesh[2 * k + 1]);
        mesh.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), rim.b, rim.a));
        mesh.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), next.c, next.b));
    }
    let round = RoundBar::of(&mesh).expect("a round bar");
    let (s, c) = 40f64.to_radians().sin_cos();
    let at = [0.0, -62.9 * c, -62.9 * s];
    let clears = |round| {
        let hull = Hull::of([[-16.0, 0.0, 0.0], [16.0, 0.0, 0.0]], [1.0, 0.0, 0.0], (Some(&mesh), round), &[]).expect("planes");
        hull.clears(&Shape::Sph { c: at, r: 3.0 }, Point3::new(at[0], at[1], at[2]), 0.0, 0.0)
    };
    assert_eq!([clears(None), clears(Some(round))], [true, false]);
}

/// The tool stands beside the work, lies over it half way and goes down into it
/// after that. The middle of the turn is clear, and the turn is not: with B and
/// with A.
#[test]
fn a_turn_that_is_clear_at_its_middle_is_not_proven() {
    let (work, tool) = (boxed(2.0 * HALF, -10.0, 10.0), Cutter { shank_len: 90.0, ..cutter() });
    let b = FirstTurn { to: Point3::new(-60.0, 0.0, 30.0), from_z: 30.0, joints: [0.0, 180.0], a_outer: true };
    let a = FirstTurn { to: Point3::new(0.0, 60.0, 30.0), joints: [180.0, 0.0], ..b };
    for (t, dir) in [(b, [1.0, 0.0, 0.0]), (a, [0.0, 1.0, 0.0])] {
        let ax = RotaryAxis { origin: Point3::ZERO, dir };
        let law = FirstTurnLaw::new(&ax, (None, None), &work, &tool, &LAW).unwrap_or_else(|e| panic!("{e}"));
        let proof = FirstTurnProof::new(&ax, (None, None), &work, &tool, None).expect("a proof");
        let (tip, axis) = t.place([1.0, 0.5, 0.5]);
        assert!(law.reach.apart(tip, axis), "{t:?}: clear at its middle");
        assert!(!proof.clears(&t), "{t:?}");
        assert!(matches!(law.strikes(&t, &turn_ways(travel(&t), [None; 3])), Ok(Some(_))), "{t:?}");
    }
}

/// Z alone goes down on the bar: the middle and the places about it are clear,
/// and the end strikes. A part goes to both of its ends.
#[test]
fn a_strike_at_the_end_of_the_turn_is_not_proven_clear() {
    let proof = FirstTurnProof::new(&AX, (None, None), &boxed(50.0, -10.0, 10.0), &cutter(), None).expect("a proof");
    let down_to = |z: f64| FirstTurn { to: Point3::new(0.0, 0.0, z), from_z: 40.0, joints: [0.0, 0.0], a_outer: true };
    assert!(proof.clears(&down_to(11.0)) && !proof.clears(&down_to(9.0)));
}
