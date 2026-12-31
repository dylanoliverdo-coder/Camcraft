//! The way of a swing to the pole, by the machine (#9840, #9846).
//! Provenance: the machines of the tests of #9778 and #8085; the two joint solutions of a pole
//! from J. J. Craig, "Introduction to Robotics", ch. 4.

use super::*;
use crate::cl::{ArcMove, angles_to_axis, axis_to_angles};
use crate::fixture::a_turn_tests::machine as a_table_with;
use crate::fixture_table_head::tests::endless_b_table;
use crate::geometry::Point3;

/// A rapid of 10 mm along X for each pose [A, B]; move `i` ends at X `10 i`. A 0 B 0 is the upright as stated.
fn rapids(poses: &[[f64; 2]]) -> Toolpath {
    let p = |i: usize| Point3::new(10.0 * i as f64, 2.0, 3.0);
    let to = |(i, [a, b]): (usize, &[f64; 2])| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(MoveKind::Rapid, p(i.saturating_sub(1)), p(i), None) };
    Toolpath::new(poses.iter().enumerate().map(to).collect())
}

/// `m` with the travel of its rotary `name`.
pub(crate) fn with_travel(mut m: Machine, name: &str, travel: (f64, f64)) -> Machine {
    m.axes.iter_mut().find(|a| a.rotary && a.name == name).expect("the rotary").travel = Some(travel);
    m
}

/// The tool axis half way through each swing that has a way of its own, with its move, for a post that writes the
/// joints of the solver.
fn half_way(m: &Machine, poses: &[[f64; 2]]) -> Vec<(usize, [f64; 3])> {
    half_way_by(m, poses, true)
}

fn half_way_by(m: &Machine, poses: &[[f64; 2]], joints: bool) -> Vec<(usize, [f64; 3])> {
    let Some(swings) = of(m, &rapids(poses), joints) else { return Vec::new() };
    let mut out = Vec::new();
    for at in 0..poses.len() {
        let mid = 10.0 * at as f64 - 5.0;
        for (i, w) in swings.posted.path.moves.windows(2).enumerate() {
            let (a, b) = (w[1].from.x, w[1].to.x);
            if swings.posted.source(i + 1) != Some(at) || mid <= a + 1e-9 || mid > b + 1e-9 {
                continue;
            }
            // The half is mostly the end of a piece. Else it is on the chord of a piece of one degree.
            let (t, from, to) = (((mid - a) / (b - a)).min(1.0), w[0].axis.expect("posed"), w[1].axis.expect("posed"));
            out.push((at, [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t)));
        }
    }
    out
}

fn near(got: [f64; 3], want: [f64; 3]) -> bool {
    (0..3).all(|k| (got[k] - want[k]).abs() < 1e-6)
}

#[test]
fn a_table_that_turns_without_end_holds_its_b_on_the_way() {
    let m = endless_b_table();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    for b in [-170.0, -90.0, 45.0, 100.0] {
        let way = half_way(&m, &[[0.0, 0.0], [90.0, b]]);
        assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "B{b}: {way:?}");
    }
    // From a lean at B 30, B stays at 30 to the one pole and on to the other.
    let way = half_way(&m, &[[60.0, 30.0], [-90.0, 70.0], [90.0, 100.0]]);
    assert_eq!(way.iter().map(|w| w.0).collect::<Vec<_>>(), vec![1, 2]);
    assert!(way.iter().all(|(_, axis)| (axis_to_angles(*axis)[1] - 30.0).abs() < 1e-6), "{way:?}");
}

/// An A table under a B head: A 90 B 0 and A -90 B 180 hold one tool axis. The travel of A decides.
#[test]
fn a_chain_with_a_outside_turns_to_the_solution_inside_its_travel() {
    let open = a_table_with(Some("b_head"));
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let way = half_way(&open, &[[0.0, 0.0], [90.0, 60.0]]);
    assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "to A 90 B 0: {way:?}");
    // The two signs of the word: one travel has A 90 inside, the other one has A -90.
    let ways: Vec<_> = [(-120.0, 30.0), (-30.0, 120.0)].map(|t| half_way(&with_travel(open.clone(), "A", t), &[[0.0, 0.0], [90.0, 0.0]])).into_iter().collect();
    let flipped: Vec<_> = ways.iter().filter(|w| !w.is_empty()).collect();
    assert_eq!(flipped.len(), 1, "the way to A 90 B 0 is the stated one: {ways:?}");
    assert!(near(flipped[0][0].1, [1.0, 0.0, 0.0]), "A -45 B 90 half way: {ways:?}");
}

/// B 180 and B -180 are one pose: the table takes the near one, with a pole in the path and without one.
#[test]
fn a_turn_across_b_180_goes_the_way_of_the_table() {
    let m = endless_b_table();
    let at = |a: f64, b: f64| angles_to_axis([a, b, 0.0]).expect("an axis");
    for (poses, half) in [
        ([[20.0, 180.0], [90.0, -180.0]], at(55.0, 180.0)),
        ([[20.0, 170.0], [20.0, -170.0]], at(20.0, 180.0)),
        ([[20.0, 0.0], [20.0, 180.0]], at(20.0, -90.0)),
    ] {
        let way = half_way(&m, &poses);
        assert!(matches!(way[..], [(1, axis)] if near(axis, half)), "{poses:?}: {way:?}");
    }
    // One and a half turns on, the table at B 540 comes from B 170: the letters say the same.
    let round = [[20.0, 90.0], [20.0, 170.0], [20.0, -90.0], [20.0, 0.0], [20.0, 90.0], [20.0, 170.0], [20.0, 180.0]];
    assert!(half_way(&m, &round).iter().all(|w| w.0 == 2), "only the turn from B 170 to B -90: {:?}", half_way(&m, &round));
}

/// A lone A table has no B: its turns are those of `swing_pieces` (#9863).
#[test]
fn a_lone_a_table_turns_about_x() {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let way = half_way(&a_table_with(None), &[[0.0, 0.0], [90.0, 45.0]]);
    assert!(matches!(way[..], [(1, axis)] if near(axis, [0.0, -s, s])), "{way:?}");
}

/// Haas and Tormach write A alone on a machine that has a B too: A counts on through 180, and the joints of the
/// solver turn back through the upright there (#9876).
#[test]
fn a_post_that_writes_a_alone_turns_about_x_on_each_machine_with_a_b() {
    let over = [[0.0, 0.0], [2.0, 180.0], [-2.0, 180.0]];
    for (what, m) in [("a B head", a_table_with(Some("b_head"))), ("a B table without end", endless_b_table())] {
        // The letters go from A 2 B 180 to A -2 B 180, the way of these posts.
        assert!(half_way_by(&m, &over, false).iter().all(|w| w.0 != 2), "{what}: over A 180");
        // Over A 90 the letters turn B, and A alone goes through the pole.
        let way = half_way_by(&m, &[[0.0, 0.0], [70.0, 0.0], [110.0, 0.0]], false);
        assert!(matches!(way[..], [(2, axis)] if near(axis, [0.0, -1.0, 0.0])), "{what}: {way:?}");
    }
    let way = half_way(&with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0)), &over);
    assert!(way.iter().any(|w| w.0 == 2 && near(w.1, [0.0, 0.0, 1.0])), "the joints turn back: {way:?}");
}

#[test]
fn a_swing_that_the_machine_makes_as_stated_has_no_second_way() {
    let endless = endless_b_table();
    assert_eq!(half_way(&endless, &[[90.0, 45.0]]), vec![], "the first pose is no swing");
    assert_eq!(half_way(&endless, &[[0.0, 0.0], [60.0, 45.0]]), vec![], "no pole");
    assert_eq!(half_way(&endless, &[[0.0, 0.0], [90.0, 0.0]]), vec![], "B 0 as stated");
    let limited = with_travel(endless, "B", (-360.0, 360.0));
    for (what, m) in [("a B on an A", a_table_with(Some("b_on_a"))), ("a B with a travel", limited)] {
        assert_eq!(half_way(&m, &[[0.0, 0.0], [90.0, 45.0]]), vec![], "{what}");
    }
}

/// The pieces of a move join, keep its kind and feed, follow its arc, and none turns more than a degree.
#[test]
fn the_pieces_of_a_move_join_from_end_to_end() {
    let (p, q) = (Point3::new(10.0, 0.0, 0.0), Point3::new(-10.0, 0.0, 0.0));
    let up = Move { axis: Some(UP), ..Move::new(MoveKind::Rapid, p, p, None) };
    let arc = ArcMove::xy(crate::geo2d::Point2::new(0.0, 0.0), true);
    for arc in [None, Some(arc)] {
        let lean = Move { axis: angles_to_axis([90.0, 45.0, 0.0]), arc, ..Move::new(MoveKind::Feed, p, q, Some(200.0)) };
        let swings = of(&endless_b_table(), &Toolpath::new(vec![up, lean]), true).expect("a way of its own");
        let (start, pieces) = swings.posted.path.moves.split_first().expect("moves");
        assert_eq!((swings.posted.source(0), start.to), (None, p));
        assert!(pieces.len() >= 90 && pieces.iter().all(|m| m.kind == MoveKind::Feed && m.feed == Some(200.0) && m.arc.is_none()));
        assert!(pieces.windows(2).all(|w| w[0].to == w[1].from) && pieces[0].from == p, "joined");
        let last = pieces.last().expect("a last one");
        assert!((last.to.x - q.x).abs() < 1e-9 && near(last.axis.expect("posed"), [0.0, -1.0, 0.0]), "{last:?}");
        for w in swings.posted.path.moves.windows(2) {
            let (a, b) = (w[0].axis.expect("posed"), w[1].axis.expect("posed"));
            let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
            assert!(dot.clamp(-1.0, 1.0).acos().to_degrees() <= 1.0 + 1e-6);
        }
        let off = pieces.iter().map(|m| m.to.x.hypot(m.to.y)).fold(f64::INFINITY, f64::min);
        assert_eq!(off > 9.9, arc.is_some(), "{off}");
    }
}

/// A chain with A outside, with no pole and no turn across B 180: the joints turn evenly, and the letters of a
/// lean with an A and a B do not (#9954).
#[test]
fn a_chain_with_a_outside_turns_to_a_lean_with_two_letters_in_its_joints() {
    let chain = a_table_with(Some("b_head"));
    let joints = |a: f64, b: f64| {
        let [x, y, z] = angles_to_axis([a, b, 0.0]).expect("an axis");
        [(-y).atan2(z).to_degrees(), x.asin().to_degrees()]
    };
    for (from, to) in [([0.0, 0.0], [30.0, 50.0]), ([30.0, 50.0], [0.0, 0.0]), ([40.0, 20.0], [-25.0, 60.0])] {
        let way = half_way(&chain, &[[0.0, 0.0], from, to]);
        let (p, q) = (joints(from[0], from[1]), joints(to[0], to[1]));
        let want = crate::cl::tilt_chain::chain_axis([0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])]);
        let last = way.last().expect("a way of its own");
        // The post writes a joint at 0.001 degrees, and the half can be on the chord of a piece.
        assert!(last.0 == 2 && (0..3).all(|k| (last.1[k] - want[k]).abs() < 1e-4), "{from:?} to {to:?}: {way:?}, not {want:?}");
    }
    assert_eq!(half_way(&chain, &[[0.0, 0.0], [40.0, 0.0], [-30.0, 0.0]]), vec![], "one letter: the joints are the letters");
}

/// In each piece the letters stay on the way of the joints: at a pole, beside one, and across B 180.
#[test]
fn the_letters_of_each_piece_follow_the_joints() {
    let chain = a_table_with(Some("b_head"));
    let flips = with_travel(chain.clone(), "A", (-150.0, 30.0));
    let endless = endless_b_table();
    let cases: [(&Machine, [[f64; 2]; 3]); 6] = [
        (&chain, [[0.0, 0.0], [70.0, 1.0], [70.0, 179.0]]),
        (&chain, [[0.0, 0.0], [80.0, 0.0], [80.0, 180.0]]),
        (&flips, [[0.0, 0.0], [10.0, 5.0], [60.0, 0.0]]),
        (&endless, [[0.0, 0.0], [20.0, 170.3], [40.0, -170.0]]),
        (&endless, [[20.0, 180.0], [90.0, 70.0], [35.0, 60.0]]),
        (&endless, [[20.0, 33.0], [90.0, 70.0], [-35.0, 60.0]]),
    ];
    for (m, poses) in cases {
        let path = rapids(&poses);
        let swings = of(m, &path, true).expect("a way of its own");
        let mut track = tilt_chain::JointTrack::new(m);
        let solved = |mv: &Move| track.step(mv).or_else(|| track.step_upright(mv)).expect("posed").expect("solved").joints;
        let joints: Vec<[f64; 3]> = path.moves.iter().map(solved).collect();
        let mut held = UP;
        for (i, mv) in swings.posted.path.moves.iter().enumerate() {
            let axis = mv.axis.expect("posed");
            if let Some(at) = swings.posted.source(i) {
                let (la, lb) = (axis_to_angles(held), axis_to_angles(axis));
                for s in (0..=8).map(|k| f64::from(k) / 8.0) {
                    let on = angles_to_axis([la[0] + (lb[0] - la[0]) * s, la[1] + (lb[1] - la[1]) * s, 0.0]).expect("an axis");
                    let x = mv.from.x + (mv.to.x - mv.from.x) * s;
                    let share = (x - path.moves[at].from.x) / 10.0;
                    let real = track.axis_at([0, 1].map(|j| joints[at - 1][j] + (joints[at][j] - joints[at - 1][j]) * share));
                    let off = (0..3).map(|j| (on[j] - real[j]).powi(2)).sum::<f64>().sqrt().to_degrees();
                    assert!(off < 0.02, "{poses:?}: move {at}, share {share}: {off} degrees off, {la:?} to {lb:?}");
                }
            }
            held = axis;
        }
    }
}
