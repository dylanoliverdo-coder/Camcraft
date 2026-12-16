//! #6755 (as #6704 for Mazak) and #7041: a protected probe move (`GUARD`)
//! that moves no axis. The tool already stands at its target after the
//! move to its start, so there is nothing to protect. The Fanuc, Doosan
//! and Haas posts wrote a G31 skip block and then left out every per-axis
//! check (each axis holds still), so the skip had no check after it; the
//! Sinumerik post wrote a measuring move of no length. None is written
//! now, and a note says why. A guard that moves one axis keeps its skip
//! and its check.
//! Provenance: our own synthetic stream; the rule of #6704/#6722.
//! Gate map: covers assets/posts fanuc.cps, doosan-dnm.cps, sinumerik.cps
//! and haas.cps (onProbeGuard), camcraft_post::post::engine.

use camcraft_post::post::engine;
use serde_json::Value;

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const DOOSAN: &str = include_str!("../../../../assets/posts/doosan-dnm.cps");
const SINUMERIK: &str = include_str!("../../../../assets/posts/sinumerik.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");

const NOTE: &str = "PROTECTED PROBE MOVE OF NO LENGTH - NOT WRITTEN";

/// A probe section that stands at X0 Y0 Z5 and then posts `guard`.
fn stream(guard: &str) -> String {
    format!(
        "; HSMW-CNC v1
PARAM OperationName Probe1
PARAM SpindleSpeed 0.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
TOOL 7 PROBE-4
SECTION
Rapid X 0 Y 0 Z 20000
Rapid X 0 Y 0 Z 5000
{guard}
Rapid X 5000 Y 5000 Z 20000
ENDSECTION"
    )
}

/// The lines of `program` that hold the word `word`.
fn count_word(program: &str, word: &str) -> usize {
    program.lines().filter(|l| l.split_whitespace().any(|w| w == word)).count()
}

/// `skip` is the word that starts the guard's skip move, `check` a text
/// only its check writes.
fn assert_no_length_guard_is_not_written(src: &str, post: &str, skip: &str, check: &str) {
    let run = |guard: &str| engine::run_with(src, &Value::Null, &stream(guard), &Value::Null).expect("post engine");
    let still = run("GUARD 0 0 5000 F 300000");
    assert!(still.warnings.is_empty(), "{post}: nothing is refused: {:?}", still.warnings);
    let p = &still.program;
    assert_eq!(count_word(p, skip), 0, "{post}: no {skip} for a move of no length:\n{p}");
    assert!(!p.contains(check), "{post}: and no check:\n{p}");
    assert!(p.contains(NOTE), "{post}: a note says why:\n{p}");
    let one = run("GUARD 0 0 1000 F 300000");
    assert!(one.warnings.is_empty(), "{post}: {:?}", one.warnings);
    let q = &one.program;
    assert_eq!(count_word(q, skip), 1, "{post}: a guard that moves Z keeps its {skip}:\n{q}");
    assert_eq!(q.matches(check).count(), 1, "{post}: and its one check:\n{q}");
    assert!(!q.contains("NO LENGTH"), "{post}: no note for a move with length:\n{q}");
}

#[test]
fn fanuc_guard_that_moves_no_axis_writes_no_g31() {
    assert_no_length_guard_is_not_written(FANUC, "fanuc", "G31", "PROBE HIT ON POSITIONING");
}

#[test]
fn doosan_guard_that_moves_no_axis_writes_no_g31() {
    assert_no_length_guard_is_not_written(DOOSAN, "doosan-dnm", "G31", "PROBE HIT ON POSITIONING");
}

#[test]
fn sinumerik_guard_that_moves_no_axis_writes_no_measuring_move() {
    assert_no_length_guard_is_not_written(SINUMERIK, "sinumerik", "MEAS=1", "PROBE HIT ON POSITIONING");
}

/// #7041: the Haas post, default `probeSkipAlarm` position. A guard that
/// moves no axis wrote `G31` and then no check. Same rule as #6755.
#[test]
fn haas_guard_that_moves_no_axis_writes_no_g31() {
    assert_no_length_guard_is_not_written(HAAS, "haas", "G31", "PROBE HIT ON POSITIONING");
}
