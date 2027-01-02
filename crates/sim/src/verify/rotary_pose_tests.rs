//! Pins of the turns the rotary flute pass reads (#7667): the words that the
//! post writes for the machine. A ring step onto ±Y jumps the letter B
//! from 0 to 180. A machine with one A rotary, or a pair with A outer,
//! turns A alone there, so nothing beside the ring is met. A pair with B
//! outer turns B in that block, and the flute and the shank it swings
//! into the wall stay reported, as a chain that is not known does. Our
//! own fixtures: a round shaft with a round flange; no vendor material.

use super::*;
use super::super::rotary_pose::{rotary_turns_matter, Swing};
use crate::cl::tilt_chain::Chain;
use crate::cl::{axis_to_angles, Move};

/// A 6 mm ball with `flute` mm of flute under a 6 mm shank.
fn tool(flute: f64) -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: flute, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

/// The side of a round bar of radius `r` along world X from `x0` to
/// `x1`, as a 360-gon (sag 0.5 micron at radius 13).
fn round(r: f64, x0: f64, x1: f64) -> Vec<Triangle> {
    let q = |i: usize, x: f64| {
        let t = std::f64::consts::TAU * i as f64 / 360.0;
        Point3::new(x, r * t.cos(), r * t.sin())
    };
    (0..360)
        .flat_map(|i| {
            let k = (i + 1) % 360;
            [Triangle::new(q(i, x0), q(k, x0), q(k, x1)), Triangle::new(q(i, x0), q(k, x1), q(i, x1))]
        })
        .collect()
}

/// A shaft of radius 4 from X -4 to 10 with a flange of radius 13 for X
/// above 6: its wall at X 6 stands beside the tool.
fn flanged() -> Vec<Triangle> {
    let mut f = round(4.0, -4.0, 10.0);
    f.extend(round(13.0, 6.0, 10.0));
    f
}

/// An A-about-X and B-about-Y head pair, the outer one named, both with
/// `travel` degrees either way.
fn pair(outer: &str, travel: f64) -> Chain {
    let rotary = |name: &str, dir: [f64; 3]| {
        let mut r = serde_json::json!({ "name": name, "direction": dir, "travel": [-travel, travel], "turnsPart": false });
        if name != outer {
            r["parent"] = outer.into();
        }
        r
    };
    Chain::from_rotaries(&serde_json::json!([rotary("A", [1.0, 0.0, 0.0]), rotary("B", [0.0, 1.0, 0.0])]))
}

fn a_outer() -> RotaryTurns {
    RotaryTurns::AOuter(Box::new(pair("A", 200.0)))
}

/// A table pair whose B rides on A: B turns without end, or has the travel
/// `b` either way.
fn b_outer(b: Option<f64>) -> RotaryTurns {
    let mut y = serde_json::json!({ "name": "B", "direction": [0.0, 1.0, 0.0], "turnsPart": true, "parent": "A", "rollover": false });
    if let Some(t) = b {
        y["travel"] = serde_json::json!([-t, t]);
    }
    let x = serde_json::json!({ "name": "A", "direction": [1.0, 0.0, 0.0], "travel": [-225.0, 45.0], "turnsPart": true });
    RotaryTurns::BOuter(Box::new(Chain::from_rotaries(&serde_json::json!([x, y]))))
}

/// The radial axis `deg` degrees round from +Y toward +Z.
fn radial(deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [0.0, c, s]
}

fn path_of(x: f64, axes: &[[f64; 3]]) -> Toolpath {
    let at = |a: &[f64; 3]| Point3::new(x, 4.03 * a[1], 4.03 * a[2]);
    let mut moves = Vec::new();
    let mut from = at(&axes[0]);
    for a in axes {
        moves.push(Move { rotary: None, kind: MoveKind::Feed, from, to: at(a), feed: Some(300.0), arc: None, axis: Some(*a) });
        from = at(a);
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

/// The ring through `axes` on the shaft, the ball 0.03 mm off it at the
/// ends of each step (its chord keeps clear) and its side `gap` mm short
/// of the flange's wall, at a 0.01 mm budget.
fn ring(turns: &RotaryTurns, flute: f64, gap: f64, axes: &[[f64; 3]]) -> Vec<Warning> {
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    both(turns, &path_of(3.0 - gap, axes), &x_axis, (None, &flanged()), &tool(flute), 0.01)
}

/// One step of 11.25 degrees that ends on +Y in float dust: the
/// letters read B 0, then B 180.
fn onto_y() -> [[f64; 3]; 2] {
    let axes = [radial(11.25), [0.0, 1.0, -std::f64::consts::TAU.sin().abs()]];
    assert_eq!(axes.map(|a| axis_to_angles(a)[1]), [0.0, 180.0], "the fixture holds the jump");
    axes
}

#[test]
fn a_flute_beside_a_wall_is_read_by_the_words_the_machine_turns() {
    // 0.1 mm short of the wall all the way round while A alone turns.
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let w = ring(&turns, 10.0, 0.1, &onto_y());
        assert!(w.is_empty(), "{turns:?} turns A alone: {w:?}");
    }
    // B outer (or not known): the control swings B through 180 degrees
    // and leans the flute 5.6 degrees, 0.78 mm into the wall.
    assert_eq!(ring(&RotaryTurns::Letters, 10.0, 0.1, &onto_y()), vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_shank_finding_of_the_letters_stands_on_every_chain() {
    // 5 mm of flute: the shank stands beside the wall. The field law reads
    // the letters on each machine, and nothing takes its finding away: not
    // 0.5 mm of clear air on the posted words, and not 0.05 mm of shank in
    // the wall that those words miss between two rays (#7667).
    for turns in [RotaryTurns::LoneA, a_outer(), RotaryTurns::Letters] {
        for gap in [-0.05, 0.1, 0.5] {
            let w = ring(&turns, 5.0, gap, &onto_y());
            assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 1, part: true, .. }]), "{turns:?} {gap}: {w:?}");
        }
    }
}

#[test]
fn a_flute_really_in_the_wall_is_a_gouge_on_every_chain() {
    for turns in [RotaryTurns::LoneA, a_outer(), RotaryTurns::Letters] {
        let w = ring(&turns, 10.0, -0.3, &onto_y());
        assert!(w.contains(&Warning::Gouge { at: 1 }), "{turns:?}: {w:?}");
    }
}

#[test]
fn a_step_that_crosses_y_in_its_middle_is_read_the_same_way() {
    // Neither end on Y: B 0 before it, 180 after it.
    let axes = [radial(5.0), radial(-6.25)];
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let w = ring(&turns, 10.0, 0.1, &axes);
        assert!(w.is_empty(), "{turns:?}: {w:?}");
    }
    assert_eq!(ring(&RotaryTurns::Letters, 10.0, 0.1, &axes), vec![Warning::Gouge { at: 1 }]);
}

/// The [A, B] words after each step.
fn words(turns: &RotaryTurns, axes: &[[f64; 3]]) -> Vec<Option<[f64; 2]>> {
    let p = path_of(0.0, axes);
    let mut t = Track::new(turns, p.moves.first());
    p.moves.iter().map(|m| { t.step(m); t.words() }).collect()
}

#[test]
fn a_lone_a_counts_on_through_a_whole_turn_the_short_way() {
    // Twice round in 45 degree steps: A counts on, never back at 180.
    let axes: Vec<_> = (0..=16).map(|k| radial(90.0 - 45.0 * f64::from(k))).collect();
    let got = words(&RotaryTurns::LoneA, &axes);
    for (k, w) in got.iter().enumerate() {
        let a = w.expect("reached")[0];
        assert!((a.abs() - 45.0 * k as f64).abs() < 1e-3, "step {k}: A {a}");
    }
}

/// The shaft, and a block 3 mm thick 9 mm out from the axis, straight
/// under it (`side` -1) or over it (1), beside the shaft's free end.
fn block(side: f64) -> Vec<Triangle> {
    let mut f = round(4.0, -4.0, 10.0);
    let p = |k: usize| {
        let on = |b: usize, lo: f64, hi: f64| if k & b == 0 { lo } else { hi };
        Point3::new(on(1, -12.0, -6.0), on(2, -1.0, 1.0), side * on(4, 9.0, 12.0))
    };
    for [a, b, c, d] in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
        f.extend([Triangle::new(p(a), p(b), p(c)), Triangle::new(p(a), p(c), p(d))]);
    }
    f
}

/// Turns through `axes` with the tip standing 8 mm out from the axis on
/// the far side of the block, all of them feeds.
fn turn_beside(side: f64, axes: &[[f64; 3]]) -> Toolpath {
    let mut p = path_of(0.0, axes);
    for m in &mut p.moves {
        (m.from, m.to) = (Point3::new(-9.0, 0.0, -8.0 * side), Point3::new(-9.0, 0.0, -8.0 * side));
    }
    p
}

fn beside(turns: &RotaryTurns, side: f64, axes: &[[f64; 3]]) -> Vec<Warning> {
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    both(turns, &turn_beside(side, axes), &x_axis, (None, &block(side)), &tool(30.0), 0.01)
}

#[test]
fn a_half_turn_of_a_lone_a_is_read_on_both_sides() {
    // From +Y to -Y in one move: one post writes A-90 then A90 and turns
    // over the top, another rounds to A-270 and turns underneath.
    let axes = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    // Back again the count goes over the top by itself.
    for (axes, turns) in [axes, [axes[1], axes[0]]].iter().flat_map(|a| [(a, RotaryTurns::LoneA), (a, a_outer())]) {
        for side in [-1.0, 1.0] {
            assert_eq!(beside(&turns, side, axes), vec![Warning::Gouge { at: 1 }], "{turns:?} {side} {axes:?}");
        }
    }
    // The letters still stand first, and the count goes on from the end.
    let p = path_of(0.0, &[axes[0], axes[1], radial(225.0)]);
    let mut t = Track::new(&RotaryTurns::LoneA, p.moves.first());
    t.step(&p.moves[0]);
    let half = t.step(&p.moves[1]);
    assert_eq!(half.first, Swing::Letters(axis_to_angles(axes[0]), axis_to_angles(axes[1])));
    let next = t.step(&p.moves[2]);
    assert!((next.first.widest() - 45.0).abs() < 1e-3 && next.also.is_empty(), "{next:?}");
    // Just short of the half turn there is one way again.
    let near = path_of(0.0, &[radial(90.0), radial(-89.0)]);
    let mut t = Track::new(&RotaryTurns::LoneA, near.moves.first());
    let near = t.step(&near.moves[1]);
    assert!((near.first.widest() - 179.0).abs() < 1e-3 && near.also.is_empty(), "{near:?}");
}

#[test]
fn a_cut_from_150_to_minus_150_turns_underneath_on_each_chain() {
    let tilt = |t: f64| [0.0, -t.to_radians().sin(), t.to_radians().cos()];
    let axes = [tilt(150.0), tilt(-150.0)];
    for turns in [RotaryTurns::LoneA, a_outer()] {
        assert_eq!(beside(&turns, -1.0, &axes), vec![Warning::Gouge { at: 1 }], "{turns:?}");
        assert_eq!(beside(&turns, 1.0, &axes), vec![], "{turns:?}");
    }
}

#[test]
fn where_the_joints_of_a_pair_change_branch_the_one_angle_is_read_too() {
    // Round and round in 10 degree steps: 200 degrees of travel end, and
    // the joints turn B by 180 in one block. A post that writes one angle
    // about X turns 10 degrees there.
    let axes: Vec<_> = (0..=72).map(|k| radial(90.0 - 10.0 * f64::from(k))).collect();
    let p = path_of(0.0, &axes);
    let turns = a_outer();
    let mut t = Track::new(&turns, p.moves.first());
    let far: Vec<_> = p.moves.iter().map(|m| t.step(m)).filter(|w| w.first.widest() > 90.0).collect();
    assert!(!far.is_empty(), "the travel ends inside two turns");
    for w in &far {
        assert_eq!(w.also.len(), 1, "{w:?}");
        assert!((w.also[0].widest() - 10.0).abs() < 1e-3, "{w:?}");
    }
}

#[test]
fn a_c_axis_move_leaves_no_known_words() {
    // The post writes C alone there: that move and the next one are read
    // by their letters, then the words are known again.
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let mut p = path_of(0.0, &[radial(80.0), radial(70.0), radial(60.0), radial(50.0)]);
        p.moves[1].rotary = Some(30.0);
        let mut t = Track::new(&turns, p.moves.first());
        let known: Vec<_> = p.moves.iter().map(|m| { t.step(m); t.words().is_some() }).collect();
        assert_eq!(known, [true, false, true, true], "{turns:?}");
    }
    // The jump of B in the C-axis move itself stays a finding.
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let mut p = path_of(2.9, &onto_y());
    p.moves[1].rotary = Some(0.0);
    let w = both(&RotaryTurns::LoneA, &p, &x_axis, (None, &flanged()), &tool(10.0), 0.01);
    assert_eq!(w, vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_verdict_holds_on_every_chain_only_where_each_turns_the_same_arc() {
    let all = [RotaryTurns::Letters, RotaryTurns::LoneA, a_outer()];
    let matter = |axes: &[[f64; 3]]| all.each_ref().map(|t| rotary_turns_matter(t, &path_of(0.0, axes)));
    // Over the top with B 0 on both sides, and a held lean along X.
    assert_eq!(matter(&[radial(20.0), radial(60.0), radial(150.0)]), [false; 3]);
    let lean = [0.5, 0.0, 0.75f64.sqrt()];
    assert_eq!(matter(&[lean, lean]), [false; 3]);
    // The jump of B at Y, the way round underneath, a half turn, a turn
    // about Y, and a lean that A turns.
    assert_eq!(matter(&onto_y()), [true; 3]);
    assert_eq!(matter(&[radial(10.0), radial(-10.0)]), [true; 3]);
    assert_eq!(matter(&[radial(0.0), radial(180.0)]), [true; 3]);
    assert_eq!(matter(&[[0.0, 0.0, 1.0], lean]), [true; 3]);
    let s = 0.5f64.sqrt();
    assert_eq!(matter(&[lean, [0.5, -s, 0.5]]), [true; 3]);
    let mut c = path_of(0.0, &[radial(20.0), radial(60.0)]);
    c.moves[1].rotary = Some(5.0);
    assert!(all.iter().all(|t| rotary_turns_matter(t, &c)));
}

#[test]
fn a_move_the_post_refuses_is_read_by_its_letters() {
    // A lean along X is out of a lone A's reach.
    let lean = [0.5, 0.0, 0.75f64.sqrt()];
    assert_eq!(words(&RotaryTurns::LoneA, &[radial(80.0), lean])[1], None);
    // A pair whose A travel ends before the pose, and a cut that has no
    // continuous branch across A 180 (both refused by the post).
    let short = RotaryTurns::AOuter(Box::new(pair("A", 60.0)));
    assert_eq!(words(&short, &[radial(80.0), radial(11.25)])[1], None);
    let across = [radial(-85.0), radial(-95.0)];
    let got = words(&a_outer(), &across);
    assert!(got[0].is_some() && got[1].is_none(), "{got:?}");
    // Then the jump of B is a finding again.
    assert_eq!(ring(&RotaryTurns::AOuter(Box::new(pair("A", 60.0))), 10.0, 0.1, &onto_y()), vec![Warning::Gouge { at: 1 }]);
}

/// The axis `deg` degrees round from +Z toward +X: a bar along Y.
fn about_y(deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [s, 0.0, c]
}

#[test]
fn a_b_without_end_counts_on_through_three_turns_and_back() {
    let turn: Vec<i32> = (0..=24).chain((0..24).rev()).collect();
    let axes: Vec<_> = turn.iter().map(|&k| about_y(45.0 * f64::from(k))).collect();
    let got = words(&b_outer(None), &axes);
    for (&k, w) in turn.iter().zip(&got) {
        let [a, b] = w.expect("reached");
        assert!(a == 0.0 && (b - 45.0 * f64::from(k)).abs() < 1e-3, "45 x {k}: A {a} B {b}");
    }
    // A stated travel: the post writes the letters, and B jumps.
    let got = words(&b_outer(Some(720.0)), &axes);
    assert_eq!((got[4], got[5]), (Some([0.0, 180.0]), Some([0.0, -135.0])));
}

#[test]
fn a_cut_across_b_180_is_read_by_the_turn_that_the_machine_makes() {
    // A ball on a shaft along Y, 0.03 mm off it, 8 degrees round under it:
    // B 176 to 184, or B 176 back to -176 with the flute through the shaft.
    let bar: Vec<_> = round(4.0, -4.0, 4.0).iter().map(|t| {
        let y = |p: Point3| Point3::new(p.z, p.x, p.y);
        Triangle::new(y(t.a), y(t.b), y(t.c))
    }).collect();
    let mut p = path_of(0.0, &[about_y(176.0), about_y(184.0)]);
    for m in &mut p.moves {
        let onto = |q: Point3, a: [f64; 3]| Point3::new(4.03 * a[0], q.x, 4.03 * a[2]);
        let from = if m.from == m.to { m.axis } else { Some(about_y(176.0)) };
        (m.from, m.to) = (onto(m.from, from.expect("stated")), onto(m.to, m.axis.expect("stated")));
    }
    p.moves[0].from = p.moves[0].to;
    let y_axis = RotaryAxis { origin: Point3::ZERO, dir: [0.0, 1.0, 0.0] };
    let read = |turns: &RotaryTurns| both(turns, &p, &y_axis, (None, &bar), &tool(10.0), 0.01);
    let w = read(&b_outer(None));
    assert!(w.is_empty(), "B counts on: {w:?}");
    for turns in [b_outer(Some(720.0)), RotaryTurns::Letters] {
        assert_eq!(read(&turns), vec![Warning::Gouge { at: 1 }], "{turns:?}");
    }
    // The words of one machine say nothing about the other.
    assert!(rotary_turns_matter(&b_outer(None), &p) && rotary_turns_matter(&b_outer(Some(720.0)), &p));
}

#[path = "rotary_pose_known_tests.rs"]
mod known;
