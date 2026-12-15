//! The pose-composition proofs for the machine-frame view (#4266):
//! the work turns about the line and the tool stands upright; the
//! fallback (no line, or a pose that will not stand upright) draws
//! exactly what the playback drew before. Provenance: our own gate
//! math mirrored (`verify::posed_steel`); no vendor material consulted.

use super::*;
use crate::sim::WorkTurn;

/// An A rotary about +X through the WCS origin, the reporter's mill-turn.
fn line() -> WorkTurn {
    WorkTurn { origin: [0.0, 0.0, 0.0], dir: [1.0, 0.0, 0.0] }
}

/// A pose pointing along -Y: the tipped state the issue reports.
fn tipped() -> [f64; 3] {
    [0.0, -1.0, 0.0]
}

#[test]
fn upright_turn_stands_a_tipped_pose_vertical() {
    let t = upright_turn(line().dir, tipped()).expect("a level line and a pose in its plane stand upright");
    // The gate's own sign: -Y stands upright under the minus quarter
    // turn about +X (`posed_steel::upright_turn` reads the same).
    assert!((t + std::f64::consts::FRAC_PI_2).abs() < 1e-12, "{t}");
    // And the turn does stand the pose onto machine +Z.
    let stood = turn_point([0.0; 3], line().dir, tipped(), t);
    assert!(stood[0].abs() < 1e-12 && stood[1].abs() < 1e-12 && (stood[2] - 1.0).abs() < 1e-12, "{stood:?}");
}

#[test]
fn upright_turn_refuses_what_the_rotary_cannot_stand() {
    // A vertical (C) line never tilts a pose.
    assert_eq!(upright_turn([0.0, 0.0, 1.0], tipped()), None);
    // A pose already along the line.
    assert_eq!(upright_turn(line().dir, [1.0, 0.0, 0.0]), None);
    // A degenerate direction.
    assert_eq!(upright_turn([0.0, 0.0, 0.0], tipped()), None);
    // A vertical pose is home: zero turn.
    let t = upright_turn(line().dir, [0.0, 0.0, 1.0]).expect("vertical stands upright");
    assert!(t.abs() < 1e-12, "{t}");
}

#[test]
fn the_work_turn_rotates_points_about_the_line() {
    let t = std::f64::consts::FRAC_PI_2;
    // A point on the line does not move.
    let p = turn_point(line().origin, line().dir, [3.0, 0.0, 0.0], t);
    assert!((p[0] - 3.0).abs() < 1e-12 && p[1].abs() < 1e-12 && p[2].abs() < 1e-12, "{p:?}");
    // +Y goes to +Z under the quarter turn about +X; the radius holds.
    let p = turn_point(line().origin, line().dir, [0.0, 5.0, 0.0], t);
    assert!(p[0].abs() < 1e-12 && p[1].abs() < 1e-12 && (p[2] - 5.0).abs() < 1e-12, "{p:?}");
    // An off-origin line carries the point rigidly with it.
    let moved = WorkTurn { origin: [0.0, 0.0, 10.0], dir: [1.0, 0.0, 0.0] };
    let p = turn_point(moved.origin, moved.dir, [0.0, 5.0, 10.0], t);
    assert!(p[0].abs() < 1e-12 && p[1].abs() < 1e-12 && (p[2] - 15.0).abs() < 1e-12, "{p:?}");
}

#[test]
fn the_tool_stands_upright_at_its_carried_station() {
    // The issue's picture: a tool tipped to -Y at a tip on the work.
    let tip = [0.0, 5.0, 0.0];
    let (tip2, axis2) = posed_tool(tip, tipped(), &line()).expect("the tipped pose stands upright");
    assert_eq!(axis2, [0.0, 0.0, 1.0], "the spindle is vertical - the work turned, not the head");
    let t = upright_turn(line().dir, tipped()).unwrap();
    let want = turn_point(line().origin, line().dir, tip, t);
    assert!((tip2[0] - want[0]).abs() < 1e-12 && (tip2[1] - want[1]).abs() < 1e-12 && (tip2[2] - want[2]).abs() < 1e-12);
    // The tip rides rigidly with the work: turning the tip's own pose
    // by the same turn about the same line is where the tool stands.
    assert!((tip2[0] - 0.0).abs() < 1e-12 && (tip2[1] - 0.0).abs() < 1e-12 && (tip2[2] + 5.0).abs() < 1e-12);
}

#[test]
fn the_fallback_draws_what_the_playback_drew_before() {
    let tip = [1.0, 2.0, 3.0];
    // No line, or a pose the rotary cannot stand: unchanged.
    assert_eq!(frame_turn(&WorkTurn { origin: [0.0; 3], dir: [0.0, 0.0, 1.0] }, tipped()), None);
    assert_eq!(posed_tool(tip, tipped(), &WorkTurn { origin: [0.0; 3], dir: [0.0, 0.0, 1.0] }), None);
    assert_eq!(posed_tool(tip, tipped(), &WorkTurn { origin: [0.0; 3], dir: [0.0; 3] }), None);
}

#[test]
fn work_vertices_turn_about_the_line_in_place() {
    let mut verts: Vec<[f32; 3]> = vec![[0.0, 5.0, 0.0], [3.0, 0.0, 0.0]];
    turn_verts(&mut verts, [0.0; 3], [1.0, 0.0, 0.0], std::f64::consts::FRAC_PI_2);
    let (a, b) = (verts[0], verts[1]);
    assert!(a[0].abs() < 1e-4 && a[1].abs() < 1e-4 && (a[2] - 5.0).abs() < 1e-4, "{a:?}");
    assert!((b[0] - 3.0).abs() < 1e-4 && b[1].abs() < 1e-4 && b[2].abs() < 1e-4, "{b:?}");
    // A degenerate direction turns nothing (the fallback draw).
    let mut same: Vec<[f32; 3]> = vec![[1.0, 2.0, 3.0]];
    turn_verts(&mut same, [0.0; 3], [0.0; 3], 1.0);
    assert_eq!(same[0], [1.0, 2.0, 3.0]);
}

#[test]
fn frame_turn_reads_the_playhead_angle_off_the_frame_axis() {
    let w = line();
    assert!((frame_turn(&w, tipped()).unwrap() + std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert!(frame_turn(&w, [0.0, 0.0, 1.0]).unwrap().abs() < 1e-12);
}

/// #6327: a Rotary Flow opening on a work-turning A rotary about +X - a
/// rapid to the start (no stated axis), then feeds whose radial poses
/// walk round the work from below the line (`az < 0`) back up. Every
/// pose lies square to the line, so the machine reaches each by turning
/// A alone.
fn flow_opening() -> (crate::sim::Script, WorkTurn) {
    (radial_walk(&[150.0, 120.0, 90.0, 60.0, 30.0, 0.0, -30.0]), line())
}

/// A walk of radial poses (degrees about +X from +Z) on the A rotary of
/// [`line`]: an approach rapid that states the first pose, then one
/// feed to each pose in turn (the first a zero-length feed).
fn radial_walk(degs: &[f64]) -> crate::sim::Script {
    use crate::cl::{Move, MoveKind, Toolpath};
    use crate::geometry::Point3;
    use crate::sim::{RotRate, Traverse, script};
    let radial = |deg: f64| {
        let r = deg.to_radians();
        [0.0, -r.sin(), r.cos()]
    };
    let at = |x: f64, deg: f64| {
        let [_, y, z] = radial(deg);
        Point3::new(x, 10.0 * y, 10.0 * z)
    };
    let rate = RotRate { normal: Some(360.0), rapid: Some(3600.0) };
    let tr = Traverse { rot: [rate, rate, rate], ..Default::default() };
    let mut t = Toolpath::default();
    // The approach states the first pose: #5013's walk turns on it, the
    // canonical law holds home through it - the fix must stand on both.
    t.moves.push(Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 50.0), at(0.0, degs[0]), None).with_axis(radial(degs[0])));
    let mut prev = at(0.0, degs[0]);
    for (i, &deg) in degs.iter().enumerate() {
        let to = at(i as f64, deg);
        t.moves.push(Move::new(MoveKind::Feed, prev, to, Some(600.0)).with_axis(radial(deg)));
        prev = to;
    }
    let mut sc = script([("flow", &t)], &tr);
    for s in &mut sc.segs {
        s.work = Some(line());
    }
    sc
}

/// The turn at `t`, which must be a turn.
fn turned(sc: &crate::sim::Script, t: f64) -> f64 {
    match play_turn(sc, t) {
        Some(PlayTurn::Turned { angle, .. }) => angle,
        other => panic!("t={t}: {other:?}"),
    }
}

#[test]
fn every_frame_of_a_work_turning_opening_stands_the_tool_upright() {
    // #6327: the opening feed lerps the letters (0,0,0) -> (30,180,0)
    // and, on the canonical walk, the crossing (60,180) -> (90,0): both
    // leave the plane square to the line, so reading the frame's lerped
    // axis fell back to the tilted draw there. The machine's A turns
    // straight through.
    let (sc, w) = flow_opening();
    let n = 600;
    let mut prev = turned(&sc, 0.0);
    assert!(prev.abs() < 1e-12, "home stands at no turn: {prev}");
    for k in 1..=n {
        let t = sc.total * f64::from(k) / f64::from(n);
        let a = turned(&sc, t);
        let (_, axis) = turned_tool([0.0; 3], &w, a);
        assert_eq!(axis, [0.0, 0.0, 1.0]);
        // No jump past a segment's own A change (30 deg here).
        assert!((a - prev).abs() <= 30f64.to_radians() + 1e-9, "a jump at t={t}: {prev} -> {a}");
        prev = a;
    }
    // Continuous across every segment boundary, and each pose stood
    // upright where its move ends.
    for (i, &e) in sc.cum.iter().enumerate().take(sc.cum.len() - 1) {
        assert!((turned(&sc, e - 1e-9) - turned(&sc, e + 1e-9)).abs() < 1e-6, "a snap at boundary {i}");
        let end = crate::cl::angles_to_axis(sc.segs[i].abc.1).unwrap();
        let want = frame_turn(&w, end).unwrap();
        let got = turned(&sc, e - 1e-12);
        let d = (got - want + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        assert!(d.abs() < 1e-6, "seg {i} ends at {got}, its pose stands at {want}");
    }
}

#[test]
fn no_work_line_keeps_today_s_draw() {
    // No work-turning rotary (no rotary, or a head that tilts the tool):
    // the frames carry no line and the playback draws what it drew.
    let (mut sc, _) = flow_opening();
    for s in &mut sc.segs {
        s.work = None;
    }
    assert_eq!(play_turn(&sc, sc.total * 0.3), None);
    assert_eq!(play_turn(&crate::sim::Script::default(), 0.0), None);
}

#[test]
fn a_pose_along_the_line_is_named_not_drawn_tilted() {
    let (mut sc, _) = flow_opening();
    // The second feed's end pose leans 30 deg toward +X, along the line.
    let lean = [30f64.to_radians().sin(), 0.0, 30f64.to_radians().cos()];
    sc.segs[2].abc.1 = crate::cl::axis_to_angles(lean);
    let mid = (sc.cum[1] + sc.cum[2]) / 2.0;
    assert_eq!(play_turn(&sc, mid), Some(PlayTurn::Unreachable));
}

/// The signed difference `a - b`, wrapped to `[-pi, pi)`.
fn wrapped(a: f64, b: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    (a - b + PI).rem_euclid(TAU) - PI
}

#[test]
fn a_turn_across_the_seam_runs_the_short_way() {
    // 170 deg to -170 deg is a 20 deg turn through 180, not 340 deg
    // back through 0: the A an A-only machine makes. The opening's
    // half turn (150 to -30) cannot tell the two ways apart.
    let mut sc = radial_walk(&[170.0, -170.0]);
    let seam = sc.segs.len() - 1;
    // The rotary sets the pace, so the turn runs on the shared clock
    // and mid-segment is mid-turn.
    sc.segs[seam].rl = sc.segs[seam].secs;
    let (s0, s1) = (sc.cum[seam - 1], sc.cum[seam]);
    let start = turned(&sc, s0);
    let n = 600;
    let mut seen = 0;
    for k in 0..=n {
        let t = sc.total * f64::from(k) / f64::from(n);
        if t <= s0 || t > s1 {
            continue;
        }
        seen += 1;
        let a = turned(&sc, t);
        // Never further from the start turn than the 20 deg the seam
        // takes, and never back past the start.
        assert!((a - start).abs() <= 20f64.to_radians() + 1e-9, "t={t}: {start} -> {a}, the long way");
    }
    assert!(seen > 10, "the seam segment got {seen} frames");
    // Mid-segment the work stands at 180 deg (the long way: 0 deg).
    let mid = turned(&sc, (s0 + s1) / 2.0);
    assert!(wrapped(mid, std::f64::consts::PI).abs() < 1e-9, "mid-seam turn {mid}, not 180 deg");
    // And it ends on the -170 deg pose.
    let end = frame_turn(&line(), crate::cl::angles_to_axis(sc.segs[seam].abc.1).unwrap()).unwrap();
    assert!(wrapped(turned(&sc, s1), end).abs() < 1e-9);
}

#[test]
fn seg_at_walks_the_windows_as_script_at_does() {
    // mkinney's NIT on #6346: `seg_at` mirrors `Script::at`'s window
    // walk. Each seg carries distinct joint words, so the frame's `rot`
    // names both the seg `Script::at` chose and its rotary fraction; a
    // drift of either walk goes red here.
    let (mut sc, _) = flow_opening();
    for (i, s) in sc.segs.iter_mut().enumerate() {
        let i = i as f64;
        s.rot = Some(([i, 0.0, 0.0], [i + 1.0, 0.5, 0.0]));
    }
    // A dwell, and a zero-length (zero-secs) move with one.
    sc.segs[3].dwell = 0.25;
    sc.segs[5].secs = 0.0;
    sc.segs[5].pl = 0.0;
    sc.segs[5].rl = 0.0;
    sc.segs[5].dwell = 0.1;
    let mut cum = 0.0;
    for (i, s) in sc.segs.iter().enumerate() {
        cum += s.secs + s.dwell;
        sc.cum[i] = cum;
    }
    sc.total = cum;
    let mut ts: Vec<f64> = vec![-1.0, -0.0, 0.0, sc.total, sc.total + 1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for &e in &sc.cum {
        ts.extend([e - 1e-9, e, e + 1e-9, e - 0.05]);
    }
    let n = 2000;
    ts.extend((0..=n).map(|k| (sc.total + 0.2) * f64::from(k) / f64::from(n) - 0.1));
    for t in ts {
        let f = sc.at(t);
        let (s, g) = seg_at(&sc, t).expect("a script with segs");
        let (w0, w1) = s.rot.unwrap();
        let lerp = [w0[0] + (w1[0] - w0[0]) * g, w0[1] + (w1[1] - w0[1]) * g, w0[2] + (w1[2] - w0[2]) * g];
        assert_eq!(f.rot, Some(lerp), "t={t}: Script::at and seg_at disagree (seg {}, g {g})", w0[0]);
        assert_eq!(f.op, Some(s.op), "t={t}");
        assert_eq!(f.work, s.work, "t={t}");
    }
}
