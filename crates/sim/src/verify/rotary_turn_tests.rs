//! Pins of the joint reading of a rapid (#9876): the turn that the joints
//! make is judged, not the short turn of the letters, and a small turn
//! over A180 that is really small stays clear.
//! Provenance: our own fixtures, an r 6 bar of part and stock along X.

use super::*;
use crate::cl::Move;

fn bar(r: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..32 {
        let (a, b, c, d) = (v(j, -16.0), v(j + 1, -16.0), v(j, 16.0), v(j + 1, 16.0));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
    }
    f
}

fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

/// A rapid under the bar, its tip at radius 9, from A `a` to A `b`.
fn under(a: f64, b: f64) -> Toolpath {
    let stand = |deg: f64| {
        let n = chain_axis([deg, 0.0]);
        (Point3::new(0.0, 9.0 * n[1], 9.0 * n[2]), n)
    };
    let ((p, u), (q, v)) = (stand(a), stand(b));
    let rapid = |from, to, axis| Move { rotary: None, kind: MoveKind::Rapid, from, to, feed: None, arc: None, axis: Some(axis) };
    Toolpath::new(vec![rapid(p, p, u), rapid(p, q, v)])
}

fn judge(path: &Toolpath, joints: &[Option<[f64; 2]>], stock: f64) -> Result<Option<RapidTurn>, &'static str> {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.5, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    rapid_turn_hit(path, joints, &ax, (Some(&bar(stock)), None), &bar(6.0), &cutter(), &law)
}

#[test]
fn the_turn_back_through_the_bar_is_struck_and_the_letters_are_silent() {
    let path = under(178.0, -178.0);
    let joints = [Some([178.0, 0.0]), Some([-178.0, 0.0])];
    assert!(turns_off_the_letters(&path, &joints));
    assert_eq!(judge(&path, &joints, 7.0), Ok(Some(RapidTurn { at: 1, from: [178.0, 0.0], to: [-178.0, 0.0], part: true })));
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.5, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    assert!(super::super::rotary::rotary_hits(&path, &ax, Some(&bar(7.0)), &bar(6.0), &cutter(), &law).is_empty());
}

#[test]
fn a_small_turn_over_180_that_counts_on_is_clear() {
    let path = under(178.0, -178.0);
    assert_eq!(judge(&path, &[Some([178.0, 0.0]), Some([182.0, 0.0])], 7.0), Ok(None));
}

#[test]
fn a_move_that_states_no_pose_keeps_the_joints() {
    // The turn is read from the last stated pose, over the silent move.
    let mut path = under(178.0, -178.0);
    let still = Move { from: path.moves[0].to, to: path.moves[0].to, axis: None, ..path.moves[0] };
    path.moves.insert(1, still);
    let hit = judge(&path, &[Some([178.0, 0.0]), None, Some([-178.0, 0.0])], 7.0);
    assert!(matches!(hit, Ok(Some(RapidTurn { at: 2, .. }))), "{hit:?}");
}

#[test]
fn a_path_with_unknown_joints_is_refused() {
    let path = under(178.0, -178.0);
    assert!(judge(&path, &[None], 7.0).is_err());
    assert!(judge(&path, &[None, Some([f64::NAN, 0.0])], 7.0).is_err());
    assert!(turns_off_the_letters(&path, &[None]), "a list of another length is never passed over");
}
