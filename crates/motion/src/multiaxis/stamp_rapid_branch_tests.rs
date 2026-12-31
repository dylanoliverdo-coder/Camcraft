//! The rapid proof across a rotary joint branch (`stamp_rapid`, #6264;
//! the second review of PR #6282): two tool axes a hair apart can post
//! as joints half a turn apart, so only a bit-identical axis is a held
//! pose. The joints are read from the one joint rule the post, the
//! machine check and the replay share (`cl::tilt_chain`).
//!
//! Provenance: our own fixture; the two joint solutions of a tilt pair
//! are textbook wrist kinematics (J. J. Craig, "Introduction to
//! Robotics", ch. 3-4). No vendor material consulted.

use super::*;
use crate::cl::tilt_chain::Chain;
use crate::cl::{axis_to_angles, Move, MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::multiaxis::stamp_between::guard_between;

const R: f64 = 1.0;
const TOL: f64 = 0.05;
/// 10 mm from the tip to the top of the shank: its reach is 11.
const STACK: Shank = Shank { flute_len: 4.0, shank_r: 1.0, shank_len: 6.0, holder_r: 0.0, holder_len: 0.0 };

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The tool axis of the head chain (A about X carries B about Y) at
/// joints `a`, `b` (degrees).
fn head_axis(a: f64, b: f64) -> [f64; 3] {
    let (a, b) = (a.to_radians(), b.to_radians());
    [b.sin(), -a.sin() * b.cos(), a.cos() * b.cos()]
}

/// The tilt pair of the shipped tilt head (`assets/machines/tilthead.mch`):
/// A about X, travel -120..120, carries B about Y, travel -120..120.
fn tilt_head() -> Chain {
    Chain::from_rotaries(&serde_json::json!([
        { "name": "A", "direction": [1.0, 0.0, 0.0], "travel": [-120.0, 120.0], "turnsPart": false },
        { "name": "B", "direction": [0.0, 1.0, 0.0], "travel": [-120.0, 120.0], "parent": "A", "turnsPart": false },
    ]))
}

/// The joints [A, B] a rapid to `axis` takes from the `held` joints.
fn joints(chain: &Chain, axis: [f64; 3], held: [f64; 2]) -> [f64; 2] {
    let step = chain.solve(axis_to_angles(axis), Some(held), false).expect("solved");
    [step.joints[0], step.joints[1]]
}

/// Two poses a hair apart on the two sides of the A travel limit, with
/// the joints the tilt head takes for each: walking the head's A joint
/// up to +120 at B 115, the first step whose joints jump to the other
/// branch. Returns (axis before, joints before, axis after, joints after).
fn branch_pair() -> ([f64; 3], [f64; 2], [f64; 3], [f64; 2]) {
    let chain = tilt_head();
    assert!(chain.has_pair());
    let mut held = [119.0, 115.0];
    let mut last = head_axis(119.99, 115.0);
    for k in 1..4000 {
        let axis = head_axis(119.99 + 1e-5 * f64::from(k), 115.0);
        let was = joints(&chain, last, held);
        let now = joints(&chain, axis, was);
        if (now[0] - was[0]).abs() > 179.0 {
            return (last, was, axis, now);
        }
        (held, last) = (was, axis);
    }
    panic!("the walk over the A travel limit changes the joint branch");
}

/// A small facet across the tool's column 8 mm from a tip at the origin
/// (on the shank) under `axis`, and its box.
fn facet_on(axis: [f64; 3]) -> [Triangle; 1] {
    let c = [8.0 * axis[0], 8.0 * axis[1], 8.0 * axis[2]];
    [Triangle::new(p(c[0], c[1] - 0.5, c[2] - 0.5), p(c[0], c[1] + 0.5, c[2] - 0.5), p(c[0], c[1], c[2] + 0.5))]
}

#[test]
fn a_rapid_across_a_rotary_branch_is_a_turn_however_small() {
    let (a0, j0, a1, j1) = branch_pair();
    // The two axes differ by less than a microradian, both lean up...
    let th = angle(a0, a1);
    assert!(th > 0.0 && th < 1e-6, "{th}");
    assert!(a0[2] > 0.2 && a1[2] > 0.2, "{a0:?} {a1:?}");
    // ...and the head's A joint swings half a turn between them.
    assert!((j1[0] - j0[0]).abs() > 179.0, "{j0:?} -> {j1:?}");
    // Half way through that joint move the column stands 25 deg off both
    // end poses, on a facet that both end columns clear by 2.8 mm.
    let mid = head_axis((j0[0] + j1[0]) / 2.0, (j0[1] + j1[1]) / 2.0);
    assert!(angle(mid, a0).to_degrees() > 20.0, "{mid:?}");
    let f = facet_on(mid);
    let tip = p(0.0, 0.0, 0.0);
    for a in [a0, a1] {
        assert!(rapid_in_air(tip, a, tip, a, &f, R, TOL, &STACK), "the end column clears the facet");
    }
    // The rapid between them is not a held pose: it is not proved within
    // the tool's reach of the facet. (Head 30fc74b51 read it as held.)
    assert!(!same_pose(a0, a1));
    assert!(!rapid_in_air(tip, a0, tip, a1, &f, R, TOL, &STACK), "a branch change is never proved as a held pose");
    // On a path: turned to the first pose high over the part, brought
    // down under it, then restated on the second pose in place.
    let mut high = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), p(0.0, 0.0, 100.0), None);
    high.axis = Some(a0);
    let hold = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), tip, None);
    let mut swing = Move::new(MoveKind::Rapid, tip, tip, None);
    swing.axis = Some(a1);
    let path = Toolpath::new(vec![high, hold, swing]);
    // The guard refuses it by name where it stands...
    let e = guard_between(&path, &f, R, TOL, &STACK).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains("swarf rapid between its move ends at move 2") && e.contains("two rotary joint branches"), "{e}");
    // ...and the lift takes the swing the tool's reach over the part,
    // where the guard proves it for any joint path.
    let (lifted, n) = lift_turns(&path, &f, R, &STACK);
    assert_eq!((n, lifted.moves.len()), (1, 5));
    let top = f[0].c.z + 11.0 + LIFT;
    let turn = &lifted.moves[3];
    assert!((turn.from.z - top).abs() < 1e-9 && (turn.to.z - top).abs() < 1e-9 && turn.axis == Some(a1), "{turn:?}");
    assert!(guard_between(&lifted, &f, R, TOL, &STACK).is_ok());
}

#[test]
fn a_restated_bit_identical_pose_is_held_and_keeps_its_joints() {
    let (a0, j0, _, j1) = branch_pair();
    // The same axis again commands the joints the head holds: no swing.
    assert_eq!(joints(&tilt_head(), a0, j0), j0);
    // So the held-column proof stands: the facet 2.8 mm off the column,
    // within the tool's reach, does not stop the rapid, and nothing lifts.
    let f = facet_on(head_axis((j0[0] + j1[0]) / 2.0, (j0[1] + j1[1]) / 2.0));
    let (from, to) = (p(0.0, 0.0, 3.0), p(0.0, 0.0, 0.0));
    assert!(same_pose(a0, a0) && rapid_in_air(from, a0, to, a0, &f, R, TOL, &STACK));
    let mut high = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), p(0.0, 0.0, 100.0), None);
    high.axis = Some(a0);
    let mut down = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), to, None);
    down.axis = Some(a0);
    let path = Toolpath::new(vec![high, down]);
    assert_eq!(lift_turns(&path, &f, R, &STACK).1, 0);
    assert!(guard_between(&path, &f, R, TOL, &STACK).is_ok());
    // A signed zero is another bit pattern (under a tool pointing down
    // its sign picks B 180 or B -180): it is not read as held.
    assert!(!same_pose([0.0, 1.0, 0.0], [-0.0, 1.0, 0.0]));
    // Neither is the float dust of a pose computed twice (the five-axis
    // catalog example has one such rapid): it lifts like each turn.
    let near = [Triangle::new(p(0.0, 5.0, -3.0), p(1.0, 5.0, -3.0), p(0.0, 6.0, -3.0))];
    let mut a = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), p(0.0, 0.0, 100.0), None);
    a.axis = Some([1.0, -1e-17, 0.0]);
    let mut b = Move::new(MoveKind::Rapid, p(0.0, 0.0, 100.0), to, None);
    b.axis = Some([1.0, 0.0, 0.0]);
    let (lifted, n) = lift_turns(&Toolpath::new(vec![a, b]), &near, R, &STACK);
    assert_eq!(n, 1);
    assert!(guard_between(&lifted, &near, R, TOL, &STACK).is_ok());
}
