//! #10196: a machine with an A and a B rotary, one of them with a line that
//! the joint solver cannot read (no `axis`, or a line off X or Y). The pose
//! letters are not the joint angles there, so a pose that turns such a rotary
//! is refused by name, by the post and by the machine check.
//!
//! Gate map: covers cl::tilt_unread, cl::tilt_chain, post::tilt_chain (the
//! prelude `chainAngles`), machine::tilt_chain, machine::judge,
//! assets/posts/fanuc.cps, assets/posts/doosan-dnm.cps.

use super::tilt_chain_joints::{POSTS, pose_axis, posted_angles, read};
use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{Machine, MachineCheck, parse_mch, tilt_chain};
use camcraft_post::post::{engine, machine::mirror};

const LEVEL_45: [f64; 3] = [0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];
const X: Option<[f64; 3]> = Some([1.0, 0.0, 0.0]);
const Y: Option<[f64; 3]> = Some([0.0, 1.0, 0.0]);
const Z: Option<[f64; 3]> = Some([0.0, 0.0, 1.0]);

/// An A table under a B head, with the two lines as the file states them.
fn table_under_head(a_line: Option<[f64; 3]>, b_line: Option<[f64; 3]>) -> Machine {
    let mut m = parse_mch(&read("assets/machines/tilthead.mch")).expect("tilthead parses");
    for (name, line, turns_part) in [("A", a_line, true), ("B", b_line, false)] {
        let r = m.axes.iter_mut().find(|x| x.rotary && x.name == name).expect("the rotary");
        r.axis = line;
        r.turns_part = Some(turns_part);
        r.parent = None;
    }
    m
}

/// A trunnion: a table A that carries a table B.
fn trunnion(a_line: Option<[f64; 3]>, b_line: Option<[f64; 3]>) -> Machine {
    let mut m = table_under_head(a_line, b_line);
    let b = m.axes.iter_mut().find(|x| x.rotary && x.name == "B").expect("the B");
    b.turns_part = Some(true);
    b.parent = Some("A".to_owned());
    m
}

/// One rapid and one feed at the held pose A `a` B `b`.
fn posted(cps: &str, m: &Machine, a: f64, b: f64) -> engine::PostOutput {
    let (a, b) = ((a * 1000.0).round(), (b * 1000.0).round());
    let stream = format!(
        "PARAM ClearancePlane 20\nTOOL 1 T1\nPARAM SpindleSpeed 6000\nSECTION\n\
         Rapid X 0 Y 0 Z 20000 A {a} B {b} C 0\nFeed X 10000 Y 0 Z 0 F 300000 A {a} B {b} C 0\nENDSECTION\n"
    );
    engine::run_with(&read(cps), &mirror(m), &stream, &serde_json::json!({ "rotaryBrake": true })).expect("post")
}

/// The problems of the machine check for one feed at the pose A `a` B `b`.
fn checked(m: &Machine, a: f64, b: f64) -> Vec<String> {
    let at = |x| Point3 { x, y: 0.0, z: 0.0 };
    let path = Toolpath::new(vec![Move::new(MoveKind::Feed, at(0.0), at(10.0), Some(100.0)).with_axis(pose_axis(a, b))]);
    let mut out = MachineCheck::default();
    out.check_path(m, None, &path, [0.0; 3], [false; 3], false);
    out.problems
}

/// Each post and the machine check refuse the pose one time, with `what`,
/// and the program has no angle word of it.
fn refused(m: &Machine, (a, b): (f64, f64), what: &str) {
    for cps in POSTS {
        let out = posted(cps, m, a, b);
        assert_eq!(out.warnings.len(), 1, "{cps}: {:?}\n{}", out.warnings, out.program);
        assert!(out.warnings[0].contains(what), "{cps}: {:?}", out.warnings);
        assert!(posted_angles(&out.program).is_empty(), "{cps}: {}", out.program);
    }
    let problems = checked(m, a, b);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains(what), "{problems:?}");
}

/// Each post writes the angles `want`, and the machine check says nothing.
fn holds(m: &Machine, (a, b): (f64, f64), want: (f64, f64)) {
    for cps in POSTS {
        let out = posted(cps, m, a, b);
        assert!(out.warnings.is_empty(), "{cps}: {:?}\n{}", out.warnings, out.program);
        let got = posted_angles(&out.program);
        assert!(!got.is_empty(), "{cps}: {}", out.program);
        for (ja, jb) in got {
            assert!((ja - want.0).abs() < 1.5e-3 && (jb - want.1).abs() < 1.5e-3, "{cps}: A{ja} B{jb}, not {want:?}");
        }
    }
    let problems = checked(m, a, b);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_rotary_with_no_axis_refuses_the_pose_that_turns_it() {
    refused(&table_under_head(None, Y), (60.0, 20.0), "turns rotary A - the machine file states no axis for it");
    refused(&table_under_head(X, None), (60.0, 20.0), "turns rotary B - the machine file states no axis for it");
    // One angle alone is enough.
    refused(&table_under_head(None, Y), (60.0, 0.0), "turns rotary A - the machine file states no axis for it");
    refused(&table_under_head(X, None), (0.0, 20.0), "turns rotary B - the machine file states no axis for it");
}

#[test]
fn a_rotary_off_its_axis_refuses_the_pose_that_turns_it() {
    refused(&table_under_head(X, Some(LEVEL_45)), (0.0, 60.0), "turns rotary B - the machine file states its axis as [0, 0.7071, 0.7071], not along Y");
    refused(&table_under_head(Some([1.0, 0.1, 0.0]), Y), (60.0, 0.0), "turns rotary A - the machine file states its axis as [1, 0.1, 0], not along X");
}

#[test]
fn the_same_machine_with_the_two_lines_stated_posts_the_joints() {
    let m = table_under_head(X, Y);
    let j = tilt_chain::joint_angles(&m, [60.0, 20.0, 0.0]).expect("solved");
    assert!((j[0] - 60.0).abs() > 1.0, "the joints are not the letters: {j:?}");
    holds(&m, (60.0, 20.0), (j[0], j[1]));
}

#[test]
fn a_pose_that_turns_only_the_rotary_that_can_be_read_posts() {
    // The other one stands at zero, so the letter is the joint in each nest.
    holds(&table_under_head(X, None), (60.0, 0.0), (60.0, 0.0));
    holds(&table_under_head(X, Some(LEVEL_45)), (60.0, 0.0), (60.0, 0.0));
    holds(&table_under_head(None, Y), (0.0, 20.0), (0.0, 20.0));
}

#[test]
fn a_reversed_line_beside_a_rotary_that_cannot_be_read_is_refused() {
    refused(&table_under_head(Some([-1.0, 0.0, 0.0]), None), (60.0, 0.0), "turns rotary A, stated along -X");
    refused(&table_under_head(None, Some([0.0, -1.0, 0.0])), (0.0, 20.0), "turns rotary B, stated along -Y");
}

#[test]
fn a_platter_about_z_is_left_to_the_post_that_solves_it() {
    // An A trunnion with a B platter about Z: the Haas post solves it by
    // itself, so the machine check does not refuse the pose for its lines.
    let m = trunnion(X, Z);
    let problems = checked(&m, 60.0, 20.0);
    assert!(problems.is_empty(), "{problems:?}");
    // A post that writes the angles of the joint solver has no answer there.
    for cps in POSTS {
        let out = posted(cps, &m, 60.0, 20.0);
        assert_eq!(out.warnings.len(), 1, "{cps}: {:?}\n{}", out.warnings, out.program);
        assert!(out.warnings[0].contains("turns rotary B - the machine file states its axis as [0, 0, 1], not along Y"), "{cps}: {:?}", out.warnings);
        assert!(posted_angles(&out.program).is_empty(), "{cps}: {}", out.program);
    }
    // A head on a line about Z is no such trunnion.
    refused(&table_under_head(X, Z), (60.0, 20.0), "turns rotary B");
}
