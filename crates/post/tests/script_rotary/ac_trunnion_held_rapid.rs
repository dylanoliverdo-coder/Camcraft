//! A rapid that holds A and C under a turned table, in the non-RTCP
//! trunnion pass (joint mode, #6273). A control without tool-tip control
//! runs a G0 on its own machine axes, each at its own speed (a dogleg):
//! under a turned table that path leaves the part-frame box of the move's
//! two ends, which the swarf rapid proof (#6264) covers. The pass proves
//! the dogleg in that box, times the rapid as a straight G93 move when the
//! script asks (`trunnionTimedTurns`), or refuses it by name.
//!
//! Provenance: our own synthetic AC trunnion and stream (the AC pass
//! tests'), and the RS-274 G0 / G93 semantics.
//!
//! Gate map: covers post::trunnion_ik, post::trunnion_dogleg, post::engine,
//! haas.cps (solvedMove).

use crate::ac_trunnion_pass::{lines, mirror, reference, Line, OPT_IN};
use camcraft_post::kinematics::{forward_part, MachinePose};
use camcraft_post::post::engine;
use serde_json::Value;

/// A swarf-like section under the stream pose `abc` (A B C letters, deg):
/// position, feed down, a rapid straight up the part's Z, a rapid across
/// at that height, feed down. Both rapids hold the pose.
fn held(abc: [f64; 3]) -> String {
    let w = |p: [f64; 3]| {
        let m = |v: f64| (v * 1000.0).round() as i64;
        format!("X {} Y {} Z {} A {} B {} C {}", m(p[0]), m(p[1]), m(p[2]), m(abc[0]), m(abc[1]), m(abc[2]))
    };
    format!(
        "; HSMW-CNC v1\nPARAM OperationName Swarf1\nPARAM SectionMode simultaneous 5-axis\nTOOL 1 BALL6\nSECTION\n\
         Rapid {}\nFeed {} F 500000\nRapid {}\nRapid {}\nFeed {} F 500000\nENDSECTION\n",
        w([10.0, 5.0, 30.0]),
        w([10.0, 5.0, 2.0]),
        w([10.0, 5.0, 30.0]),
        w([30.0, 0.0, 30.0]),
        w([30.0, 0.0, 2.0])
    )
}

const TILTED: [f64; 3] = [0.0, 20.0, 0.0];

fn timed() -> String {
    format!("{OPT_IN}var trunnionTimedTurns = true;\n")
}

fn tip(l: &Line) -> [f64; 3] {
    forward_part(&reference(), MachinePose { xyz: l.xyz, a_deg: l.a, c_deg: l.c }).expect("forward").tip
}

/// The posted rapids between the two feeds (the section's first
/// positioning block left out).
fn rapids(program: &str) -> Vec<Line> {
    let all = lines(program);
    let first = all.iter().position(|l| l.kind == 'L').expect("a feed");
    let next = first + 1 + all[first + 1..].iter().position(|l| l.kind == 'L').expect("a second feed");
    all.into_iter().skip(first + 1).take(next - first - 1).collect()
}

#[test]
fn a_held_rapid_under_a_turned_table_is_refused_by_name_when_the_script_times_no_rapid() {
    let err = engine::run_with(OPT_IN, &mirror(Some(false)), &held(TILTED), &Value::Null)
        .expect_err("a G0 dogleg outside the part-frame box is refused, never posted");
    let msg = err.to_string();
    for want in ["Swarf1", "holds A", "dogleg", "part-frame box", "trunnionTimedTurns"] {
        assert!(msg.contains(want), "{want:?} not in: {msg}");
    }
}

#[test]
fn a_held_rapid_under_a_turned_table_is_timed_on_its_straight_line_when_asked() {
    let out = engine::run_with(&timed(), &mirror(Some(false)), &held(TILTED), &Value::Null).expect("posts");
    let posted = lines(&out.program);
    let feed = posted.iter().position(|l| l.kind == 'L').expect("a feed");
    let r = rapids(&out.program);
    assert_eq!(r.len(), 2, "one block per held rapid: {}", out.program);
    // The test machine's rates: X Y 4000, Z 3000 mm/min.
    let rate = [4000.0, 4000.0, 3000.0];
    let mut from = &posted[feed];
    for (l, want) in r.iter().zip([[10.0, 5.0, 30.0], [30.0, 0.0, 30.0]]) {
        assert!((l.a - from.a).abs() < 1e-9 && (l.c - from.c).abs() < 1e-9, "held: {}", out.program);
        let moved = (0..3).filter(|&k| (l.xyz[k] - from.xyz[k]).abs() > 1e-6).count();
        assert!(moved >= 2, "the table is turned: the rapid moves two machine axes or more\n{}", out.program);
        let dt = (0..3).map(|k| (l.xyz[k] - from.xyz[k]).abs() / rate[k]).fold(0.0, f64::max);
        let fi = l.fi.unwrap_or_else(|| panic!("timed, not a G0: {}", out.program));
        assert!((fi * dt - 1.0).abs() < 1e-9, "FI {fi} for dt {dt}\n{}", out.program);
        let t = tip(l);
        assert!(t.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{t:?} != {want:?}");
        from = l;
    }
}

#[test]
fn a_held_rapid_on_an_untilted_table_stays_a_rapid() {
    // A0 C0: the machine axes are the part's, so the dogleg stays in the
    // part-frame box of the move's ends - proved, posted as a G0.
    for script in [OPT_IN.to_owned(), timed()] {
        let out = engine::run_with(&script, &mirror(Some(false)), &held([0.0; 3]), &Value::Null).expect("posts");
        let r = rapids(&out.program);
        assert_eq!(r.len(), 2, "{}", out.program);
        assert!(r.iter().all(|l| l.fi.is_none()), "an untimed G0: {}", out.program);
    }
}
