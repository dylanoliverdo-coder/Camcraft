//! Tests of law (d7) on a turn that a machine can make in B either way round (#9729);
//! our own fixtures.

use super::*;
use crate::verify::rapid_stack_lean_turn::{half_turn_in_b, unit, ways_about_x};
use crate::verify::turns_two_ways;

/// A turn in place at `(0, 0, z)` from the axis `from` to the axis `to`.
fn turn_at(z: f64, from: [f64; 3], to: [f64; 3]) -> Vec<Move> {
    let at = (0.0, 0.0, z);
    vec![go(MoveKind::Rapid, at, at, Some(from)), go(MoveKind::Rapid, at, at, Some(to))]
}

/// The unit axis at `deg` in B.
fn axis_b(deg: f64) -> [f64; 3] {
    [deg.to_radians().sin(), 0.0, deg.to_radians().cos()]
}

/// #9729: B 90 to B -90 (lead 0 and lag 0 on two opposite walls) is a half turn,
/// and neither way is shorter. The rim of the holder is at `z - 25` at the two
/// ends, over the block from Z 55. Under the tip its corner comes down to
/// `z - 44.7`, over the block from Z 74.7. An axis Z of 1e-9 is rounding, on each
/// side of the horizontal.
#[test]
fn a_half_turn_in_b_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    let (right, left) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
    for z in [56.0, 60.0, 66.0] {
        assert_eq!(named(z, right, left), hit(1), "B90 to B-90 at Z{z}");
        assert_eq!(named(z, left, right), hit(1), "B-90 to B90 at Z{z}");
    }
    assert_eq!(named(80.0, right, left), vec![], "clear air each way");
    for e in [1e-9, -1e-9] {
        assert_eq!(named(56.0, [1.0, 0.0, e], [-1.0, 0.0, e]), hit(1), "an axis Z of {e}");
        assert_eq!(named(80.0, [1.0, 0.0, e], [-1.0, 0.0, e]), vec![], "an axis Z of {e} in clear air");
    }
    assert_eq!(named(60.0, right, axis_b(-89.0)), vec![], "179 degrees: one way only, over the block");
}

/// #9823: the same half turn while the tip travels, as each link from wall to wall does.
#[test]
fn a_half_turn_in_b_on_a_travelling_rapid_is_read_both_ways() {
    let named = |z: f64, from: f64, to: f64| {
        let (p, q) = ((-10.0, -2.5, z), (10.0, 2.5, z));
        let moves = vec![go(MoveKind::Rapid, p, p, Some(axis_b(from))), go(MoveKind::Rapid, p, q, Some(axis_b(to)))];
        alone(moves, &tool(50.0), Mode::Envelope, None)
    };
    for (from, to) in [(90.0, -90.0), (-90.0, 90.0)] {
        assert_eq!(named(60.0, from, to), hit(1), "B{from} to B{to}");
        assert_eq!(named(90.0, from, to), vec![], "B{from} to B{to} in clear air");
    }
}

/// #9729: B 0 to B 180 goes through B 90 or through B -90. A wall that stands on
/// one side only is named, whichever side it is.
#[test]
fn a_half_turn_from_the_upright_meets_a_wall_on_each_side() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(0.0), [0.0, 0.0, -1.0]), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 25.0), hit(1), "a wall at +X");
    assert_eq!(named(&|p| p.x > -25.0), hit(1), "a wall at -X");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// #9729: B 150 to B -60 is 210 degrees through B 0 and 150 degrees under the tip.
/// The long way passes the wall at +X, and the short way does not come near it
/// (its largest X is 27.2). Only the canonical walk can name this row.
#[test]
fn a_wall_on_the_way_through_b0_is_named_too() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_b(150.0), axis_b(-60.0)), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.x < 29.0), hit(1), "a wall on the way through B0");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// The unit axis at `deg` about X from the upright: A `deg` with B 0.
fn axis_a(deg: f64) -> [f64; 3] {
    [0.0, -deg.to_radians().sin(), deg.to_radians().cos()]
}

/// #9729: the half turn between two Y walls is about X. The letters are then A -90
/// and A 90, where B is any value: a Z or an X of rounding size puts it at 0, 90 or
/// 180. The heights are those of [`a_half_turn_in_b_is_read_both_ways`].
#[test]
fn a_half_turn_about_x_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    // The row with `bit` is one bit under a Y of 1: its canonical A is 1.2e-6 degrees off 90.
    // The rows after it are walls of an STL far from the origin, up to the limit (#9823).
    let bit = 1.0 - f64::EPSILON / 2.0;
    let rows = [
        ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]),
        ([0.0, 1.0, 1e-9], [0.0, -1.0, 1e-9]),
        ([0.0, 1.0, -1e-9], [0.0, -1.0, -1e-9]),
        ([6e-17, 1.0, 0.0], [6e-17, -1.0, 0.0]),
        ([6e-17, 1.0, 0.0], [-6e-17, -1.0, 0.0]),
        ([1e-9, bit, 0.0], [1e-9, -bit, 0.0]),
        ([1.5e-6, 1.0, 0.0], [1.5e-6, -1.0, 0.0]),
        ([-3e-6, 1.0, 0.0], [-3e-6, -1.0, 0.0]),
        ([3e-6, 1.0, 1e-9], [-3e-6, -1.0, -1e-9]),
        ([8.6e-6, 1.0, 0.0], [8.6e-6, -1.0, 0.0]),
    ];
    for (a, b) in rows {
        for (from, to) in [(a, b), (b, a)] {
            for z in [56.0, 60.0, 66.0] {
                assert_eq!(named(z, from, to), hit(1), "{from:?} to {to:?} at Z{z}");
            }
            assert_eq!(named(80.0, from, to), vec![], "{from:?} to {to:?} in clear air");
        }
    }
    // The program has A-89.997 to A89.997: one way only.
    assert_eq!(named(60.0, [5e-5, 1.0, 0.0], [5e-5, -1.0, 0.0]), vec![], "off the plane");
}

/// #9729: one degree on each side of the half turn about X, as in B. Under it the
/// turn goes one way only, over the block. From it on, the way under the tip is read.
#[test]
fn a_turn_about_x_is_read_both_ways_from_the_half_turn_on() {
    let t = tool(50.0);
    let named = |z: f64, from: f64, to: f64| {
        let about_x = alone(turn_at(z, axis_a(from), axis_a(to)), &t, Mode::Envelope, None);
        assert_eq!(about_x, alone(turn_at(z, axis_b(from), axis_b(to)), &t, Mode::Envelope, None), "{from} to {to} at Z{z}: as in B");
        about_x
    };
    for (from, to) in [(-90.0, 90.0), (90.0, -90.0), (-90.0, 91.0), (91.0, -90.0), (-91.0, 91.0), (-60.0, 121.0)] {
        assert_eq!(named(62.0, from, to), hit(1), "{from} to {to}");
        assert_eq!(named(90.0, from, to), vec![], "{from} to {to} in clear air");
    }
    for (from, to) in [(-90.0, 89.0), (89.0, -90.0), (-89.5, 89.5)] {
        assert_eq!(named(62.0, from, to), vec![], "{from} to {to}: one way only");
    }
}

/// #9729: 210 degrees about X over the tip and 150 degrees under it: a wall that only
/// the way over the tip meets is named, as [`a_wall_on_the_way_through_b0_is_named_too`].
#[test]
fn a_wall_on_the_way_over_the_tip_about_x_is_named_too() {
    let named = |cut: &dyn Fn(Point2) -> bool| {
        let prior = grid(cut);
        alone(turn_at(45.0, axis_a(150.0), axis_a(-60.0)), &tool(20.0), Mode::Boundary, Some(&prior))
    };
    assert_eq!(named(&|p| p.y > -29.0), hit(1), "a wall on the way through the upright");
    assert_eq!(named(&|_| true), vec![], "no wall");
}

/// #9729: the walls of an STL are not exactly vertical. A wall 20 mm high that is wider
/// at the bottom by one step of a 32-bit number at 15 mm has its axis 2.7e-6 degrees over
/// the horizontal. A program writes three decimals, so the turn is still B 90 to B -90. An
/// axis that the program writes as 89.997 is under a half turn, and goes one way only.
#[test]
fn a_half_turn_between_the_walls_of_an_stl_is_read_both_ways() {
    let t = tool(50.0);
    let named = |z: f64, from: [f64; 3], to: [f64; 3]| alone(turn_at(z, from, to), &t, Mode::Envelope, None);
    for off in [2.7e-6, 1e-4, 4.9e-4] {
        for z in [56.0, 60.0, 66.0] {
            assert_eq!(named(z, axis_b(90.0 - off), axis_b(off - 90.0)), hit(1), "B, {off} degrees off at Z{z}");
            assert_eq!(named(z, axis_a(90.0 - off), axis_a(off - 90.0)), hit(1), "about X, {off} degrees off at Z{z}");
        }
        assert_eq!(named(80.0, axis_b(90.0 - off), axis_b(off - 90.0)), vec![], "{off} degrees off in clear air");
    }
    assert_eq!(named(60.0, axis_b(89.997), axis_b(-89.997)), vec![], "one way only");
    assert_eq!(named(60.0, axis_a(89.997), axis_a(-89.997)), vec![], "one way only about X");
}

/// #9729: the text of a finding asks [`turns_two_ways`], which reads the pose that is held
/// coming in, and the limit of the law.
#[test]
fn a_rapid_that_can_turn_two_ways_is_told_from_the_others() {
    let at = |axis: Option<[f64; 3]>| go(MoveKind::Rapid, (0.0, 0.0, 60.0), (0.0, 0.0, 60.0), axis);
    let feed = |axis: Option<[f64; 3]>| Move { kind: MoveKind::Feed, ..at(axis) };
    let two = |moves: Vec<Move>| {
        let n = moves.len();
        let path = Toolpath::new(moves);
        (0..=n).filter(|i| turns_two_ways(&path, *i)).collect::<Vec<_>>()
    };
    let (right, left) = (Some(axis_b(90.0)), Some(axis_b(-90.0)));
    assert_eq!(two(vec![at(right), at(None), at(left), at(None)]), vec![2], "the pose is held up to the turn");
    assert_eq!(two(vec![at(Some(axis_a(-90.0))), at(Some(axis_a(90.0)))]), vec![1], "about X");
    assert_eq!(two(vec![at(right), feed(left)]), Vec::<usize>::new(), "a feed");
    assert_eq!(two(vec![at(right), at(Some(axis_b(-89.0)))]), Vec::<usize>::new(), "179 degrees");
    assert_eq!(two(vec![at(None), at(right)]), Vec::<usize>::new(), "from the upright");
    assert_eq!(two(vec![at(right), at(Some([f64::NAN; 3]))]), Vec::<usize>::new(), "no direction");
}

/// #9823: two poses on one Y wall can have B 0 and B 180 by rounding. The tool does not turn,
/// so the words do not say that it does. Away from A 90 the same B turns the axis.
#[test]
fn a_half_turn_in_b_that_leaves_the_axis_where_it_is_is_no_turn() {
    let at = |axis: [f64; 3]| go(MoveKind::Rapid, (0.0, 0.0, 60.0), (0.0, 0.0, 60.0), Some(axis));
    let two = |from: [f64; 3], to: [f64; 3]| turns_two_ways(&Toolpath::new(vec![at(from), at(to)]), 1);
    let on_cone = |a: f64, z: f64| [0.0, a.to_radians().sin(), z * a.to_radians().cos()];
    let same_wall = [
        ([0.0, 1.0, 1e-9], [0.0, 1.0, -1e-9]),
        ([0.0, 1.0, 6e-17], [0.0, 1.0, -6e-17]),
        ([6e-17, 1.0, 0.0], [-6e-17, 1.0, 0.0]),
        (on_cone(89.9, 1.0), on_cone(89.9, -1.0)),
    ];
    for (a, b) in same_wall {
        assert!(half_turn_in_b(a, b), "{a:?} to {b:?}: a row of this test turns B");
        assert!(!two(a, b) && !two(b, a), "{a:?} to {b:?}");
    }
    assert!(two(on_cone(45.0, 1.0), on_cone(45.0, -1.0)), "A-45 B0 to A-45 B180");
    // Under the axis B reads -180 or 180 by the sign of a zero: a post that writes it goes round.
    assert!(two([-1e-9, 0.6, -0.8], [1e-9, 0.6, -0.8]), "B-180 to B180");
}

/// #10007: what law (d7) says of a turn between two Y walls whose axes have the X `x` and the
/// Z `z`, over a block that `cut` took down. X and Z are rounding: they put B at 90, at -90 or
/// at 0, and the canonical turn goes past one side only. The holder comes to 44.7 mm from the
/// tip on each side, at Z 27 to 77.
fn past_the_sides((x, z): (f64, f64), travel: f64, back: bool, cut: &dyn Fn(Point2) -> bool) -> Vec<Warning> {
    let (p, q) = ((0.0, -travel, 52.0), (0.0, travel, 52.0));
    let (from, to) = if back { ([x, -1.0, z], [x, 1.0, z]) } else { ([x, 1.0, z], [x, -1.0, z]) };
    let moves = vec![go(MoveKind::Rapid, p, p, Some(from)), go(MoveKind::Rapid, p, q, Some(to))];
    alone(moves, &tool(50.0), Mode::Boundary, Some(&grid(cut)))
}

/// The X and Z of the walls: the rows of the issue, one at the limit and two with a slant.
const ROUNDING: [(f64, f64); 11] = [
    (0.0, 0.0),
    (6e-17, 0.0),
    (-6e-17, 0.0),
    (1.5e-6, 0.0),
    (-1.5e-6, 0.0),
    (3e-6, 0.0),
    (-3e-6, 0.0),
    (8.6e-6, 0.0),
    (-8.6e-6, 0.0),
    (3e-6, 3e-6),
    (-3e-6, -3e-6),
];

#[test]
fn a_half_turn_about_x_meets_a_wall_at_plus_x_whatever_the_rounding() {
    for at in ROUNDING {
        assert_eq!(past_the_sides(at, 0.0, false, &|p| p.x < 29.0), hit(1), "X and Z {at:?}");
    }
    assert_eq!(past_the_sides((-3e-6, 0.0), 1.0, true, &|p| p.x < 29.0), hit(1), "back, on a travelling rapid");
}

#[test]
fn a_half_turn_about_x_meets_a_wall_at_minus_x_whatever_the_rounding() {
    for at in ROUNDING {
        assert_eq!(past_the_sides(at, 0.0, false, &|p| p.x > -29.0), hit(1), "X and Z {at:?}");
    }
    assert_eq!(past_the_sides((3e-6, 0.0), 1.0, true, &|p| p.x > -29.0), hit(1), "back, on a travelling rapid");
}

#[test]
fn a_half_turn_about_x_with_the_walls_out_of_reach_is_clear() {
    for at in [(0.0, 0.0), (3e-6, 0.0), (-3e-6, -3e-6)] {
        assert_eq!(past_the_sides(at, 0.0, false, &|p| p.x.abs() < 46.0), vec![], "walls 46 mm off: X and Z {at:?}");
    }
    assert_eq!(past_the_sides((-3e-6, 0.0), 1.0, true, &|_| true), vec![], "no wall");
}

/// #10007: with B at 45 by rounding, the program turns A at a slant, over the tip on one side or
/// under it on the other side. The canonical turn is one of the two, and this is the other one.
#[test]
fn a_half_turn_about_x_is_read_on_the_letters_of_its_poses_both_ways() {
    let ways = |x: f64, z: f64| ways_about_x([x, 1.0, z], [x, -1.0, z]);
    let at_half = |(from, to): &([f64; 3], [f64; 3])| midpose::pose(*from, *to, 0.5);
    for (x, z) in [(3e-6_f64, 3e-6_f64), (-3e-6, 3e-6), (3e-6, -3e-6), (-3e-6, -3e-6)] {
        let far = std::f64::consts::FRAC_1_SQRT_2;
        let want = [-far * x.signum(), 0.0, -far * z.signum()];
        let slant = |a: [f64; 3]| a.iter().zip(want).all(|(v, w)| (v - w).abs() < 1e-6);
        assert!(ways(x, z).iter().any(|w| slant(at_half(w))), "X {x}, Z {z}: through {want:?}");
    }
    assert_eq!(ways_about_x(axis_a(150.0), axis_a(-60.0)).len(), 2, "off A 90 the letter B says where the axis is");
    assert_eq!(ways_about_x(axis_a(-89.0), axis_a(89.0)), vec![], "178 degrees: one way");
}

/// #10007: X and Z of the first wall; the second wall has the opposite signs. B then turns by a
/// half turn with A, and each of the two letters can go either way round.
const OPPOSITE: [(f64, f64); 10] = [
    (0.0, 1e-9),
    (0.0, -1e-9),
    (0.0, 1.5e-6),
    (0.0, -1.5e-6),
    (1.5e-6, 0.0),
    (-1.5e-6, 0.0),
    (3e-6, 3e-6),
    (3e-6, -3e-6),
    (-3e-6, 3e-6),
    (-3e-6, -3e-6),
];

/// #10007: what law (d7) says of a turn in place at Z 100 between two Y walls, from the axis
/// `(x, y, z)` to the opposite one, beside a column of 2 x 2 mm up to Z 70 at `column`. The other
/// stock is at Z 0, 2 mm under the holder where it hangs straight down. The holder is long and slim.
fn past_a_column((x, z): (f64, f64), y: f64, column: Option<(f64, f64)>) -> Vec<Warning> {
    let t = ToolGeom { holder_radius: 10.0, holder_len: 60.0, shank_len: 30.0, ..tool(20.0) };
    let solid = cube(Point3::new(-80.0, -80.0, 0.0), Point3::new(80.0, 80.0, 70.0));
    let ring = [(-80.0, -80.0), (80.0, -80.0), (80.0, 80.0), (-80.0, 80.0)].map(|(x, y)| Point2::new(x, y));
    let outline = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let mut prior = Dexel::block(-80.0, -80.0, 80.0, 80.0, 70.0, 1.0).expect("block");
    for k in 0..prior.nx * prior.ny {
        let p = prior.center(k % prior.nx, k / prior.nx);
        if !column.is_some_and(|(cx, cy)| (p.x - cx).abs() <= 1.0 && (p.y - cy).abs() <= 1.0) {
            prior.lower(k, 0.0);
        }
    }
    let path = Toolpath::new(turn_at(100.0, [x, y, z], [-x, -y, -z]));
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode: Mode::Boundary, stock_top_z: 70.0, clearance_z: 150.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let columns = Columns::of_grid(&prior);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: Some(&columns) };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w
}

/// #10007: the sign of the rounding in Z decides which of the four ways goes past which column.
/// With one way left out, one of the four columns is not named.
#[test]
fn a_half_turn_in_a_and_b_meets_a_column_at_each_corner_whatever_the_signs() {
    for (y, z) in [(1.0, 1e-9), (1.0, -1.5e-6), (-1.0, 1.5e-6), (-1.0, -1e-9)] {
        for column in [(45.7, 65.2), (45.7, -65.2), (-45.7, 65.2), (-45.7, -65.2)] {
            assert_eq!(past_a_column((0.0, z), y, Some(column)), hit(1), "Y {y}, Z {z}: the column at {column:?}");
        }
    }
    assert_eq!(past_a_column((0.0, 1e-9), 1.0, None), vec![], "no column");
}

/// #10007: each combination of the ways of A and B is read, for each pair of opposite signs. The
/// walk of the law adds the two ways of B with the canonical A to those of [`ways_about_x`].
#[test]
fn a_half_turn_in_a_and_b_is_read_on_each_combination_of_the_ways() {
    let at = |x: f64, z: f64| go(MoveKind::Rapid, (0.0, 0.0, 100.0), (0.0, 0.0, 100.0), Some([x, -1.0, z]));
    for (x, z) in OPPOSITE {
        let (a, b) = ([x, 1.0, z], [-x, -1.0, -z]);
        assert!(half_turn_in_b(unit(Some(a)).unwrap(), unit(Some(b)).unwrap()), "X {x}, Z {z}: a row of this test turns B");
        let (read, _) = places(&at(-x, -z), (Some(a), Some(b)), 98.0, 0.01).expect("a turn that can be read");
        let (la, lb) = (crate::cl::axis_to_angles(a), crate::cl::axis_to_angles(b));
        for (da, db) in [(180.0, 180.0), (180.0, -180.0), (-180.0, 180.0), (-180.0, -180.0)] {
            for s in [0.25, 0.5, 0.75] {
                let want = midpose::pose(la, [la[0] + da, la[1] + db, lb[2]], s);
                let near = |v: [f64; 3]| v.iter().zip(want).all(|(v, w)| (v - w).abs() < 0.01);
                assert!(read.iter().any(|(_, v)| near(*v)), "X {x}, Z {z}: A by {da} and B by {db}, at {s}: {want:?}");
            }
        }
    }
}

/// #10007: the walls of [`past_the_sides`], with opposite signs of the rounding at the two ends.
#[test]
fn a_half_turn_with_opposite_rounding_meets_a_wall_on_each_side() {
    let named = |(x, z): (f64, f64), cut: &dyn Fn(Point2) -> bool| {
        alone(turn_at(52.0, [x, 1.0, z], [-x, -1.0, -z]), &tool(50.0), Mode::Boundary, Some(&grid(cut)))
    };
    for at in [(0.0, 1e-9), (0.0, -1.5e-6), (1.5e-6, 0.0), (-1.5e-6, 0.0), (3e-6, -3e-6)] {
        assert_eq!(named(at, &|p| p.x < 29.0), hit(1), "X and Z {at:?}: a wall at +X");
        assert_eq!(named(at, &|p| p.x > -29.0), hit(1), "X and Z {at:?}: a wall at -X");
    }
    assert_eq!(named((0.0, 1e-9), &|_| true), vec![], "no wall");
}

/// #10007: a long tool with a thin shank, on a turn in place in raw stock. All its ways on one
/// lattice have more points than a lattice holds, and the turn was named without a reading.
#[test]
fn a_half_turn_of_a_long_slim_tool_is_read_on_lattices_that_hold_it() {
    let t = ToolGeom { radius: 1.5, shank_radius: 1.5, shank_len: 130.0, holder_radius: 15.0, holder_len: 30.0, ..tool(50.0) };
    let (_, outline) = block();
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode: Mode::Boundary, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: None, outline: Some(&outline), facets: None, prior: None };
    let tool = Tool::of(&cx).expect("a tool of this law");
    let fits = |p: &[&Placed<'_>]| lattice::Lattice::under(p.iter().copied(), &stock, lattice::cell_of(&stock, 1.5)).is_ok();
    // With an X of 3e-6 the canonical way goes past a side (#9823).
    for x in [0.0, 3e-6, -3e-6, 8.6e-6] {
        let turn = turn_at(40.0, [x, 1.0, 0.0], [x, -1.0, 0.0])[1];
        let Reading::Low(ways) = read(&turn, (Some([x, 1.0, 0.0]), turn.axis), &tool, Part::Stack, &cx) else { panic!("X {x}: the level holder is under the top") };
        let all: Vec<_> = ways.iter().flatten().collect();
        assert!(!fits(&all), "X {x}, the ways together: a row of this test is over the limit");
        let read: Vec<Vec<_>> = parts(&ways, true).map(|p| p.iter().collect()).collect();
        assert_eq!(read.iter().map(Vec::len).sum::<usize>(), all.len(), "X {x}: each band is read one time");
        assert_eq!(read[0].len(), ways[0].len(), "X {x}: the first entry is on one lattice");
        assert!(read.iter().all(|p| fits(p)), "X {x}: each part is on a lattice that holds it");
    }
}
