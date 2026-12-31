//! #1984: the streams, the runs and the readers that the Haas 4th-axis
//! tests share (`haas_fourth_axis.rs`, `haas_fourth_axis_refusals.rs`).
//! Provenance: our own test helpers over our own machine file and post.
//!
//! Gate map (M4.4): covers post::post (haas.cps), post::machine (rotary
//! mirror), app::posting (MACHINES registry).

use camcraft_app::cl::MoveKind;
use camcraft_app::machine::{Machine, parse_mch};
use camcraft_app::post::{cnc, engine, machine};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) const HRT: &str = "Haas VF-2 + HRT210";
pub(super) const GOLDEN: &str = "crates/app/tests/machine/haas_fourth_axis/index_4face_hrt210.nc";

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

pub(super) fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub(super) fn shipped_text(name: &str) -> &'static str {
    camcraft_app::posting::builtin_machine_text(name).unwrap_or_else(|why| panic!("{name} is not a shipped machine: {why}"))
}

pub(super) fn shipped(name: &str) -> Machine {
    parse_mch(shipped_text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

pub(super) fn mirrored(name: &str) -> Value {
    machine::mirror(&shipped(name))
}

pub(super) fn run_with(mch: &Value, stream: &str, opts: &Value) -> engine::PostOutput {
    engine::run_with(&read("assets/posts/haas.cps"), mch, stream, opts).unwrap_or_else(|e| panic!("the engine runs: {e}"))
}

pub(super) fn run_opts(mch: &Value, stream: &str, brake: bool) -> engine::PostOutput {
    run_with(mch, stream, &json!({ "Units": "mm", "rotaryBrake": brake }))
}

pub(super) fn run(mch: &Value, stream: &str) -> engine::PostOutput {
    run_opts(mch, stream, true)
}

pub(super) fn mv(kind: MoveKind, p: [f64; 3], feed: Option<f64>, abc: Option<[f64; 3]>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x: p[0],
        y: p[1],
        z: p[2],
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc,
    })
}

pub(super) const ORIGIN: [f64; 3] = [5.0, 0.0, 0.0];

/// A point stated in the INDEXED frame (relative to the work offset, the
/// tool standing up Z), carried to the world the stream speaks: the part
/// turned by +a about X, `Rx(a)`, plus the offset - so the tool axis is
/// (0, -sin a, cos a), the pose law's A. Written here by hand, so the post
/// is checked against an independent rotation, not against itself.
pub(super) fn world(a: f64, l: [f64; 3]) -> [f64; 3] {
    let (s, c) = a.to_radians().sin_cos();
    [l[0] + ORIGIN[0], l[1] * c - l[2] * s + ORIGIN[1], l[1] * s + l[2] * c + ORIGIN[2]]
}

/// One face's square contour 22 mm from the A centerline, in the indexed
/// frame: approach, plunge, the square, retract.
pub(super) fn face_local() -> Vec<(MoveKind, [f64; 3], Option<f64>)> {
    vec![
        (MoveKind::Rapid, [0.0, -10.0, 40.0], None),
        (MoveKind::Rapid, [0.0, -10.0, 27.0], None),
        (MoveKind::Plunge, [0.0, -10.0, 22.0], Some(200.0)),
        (MoveKind::Feed, [30.0, -10.0, 22.0], Some(600.0)),
        (MoveKind::Feed, [30.0, 10.0, 22.0], Some(600.0)),
        (MoveKind::Feed, [0.0, 10.0, 22.0], Some(600.0)),
        (MoveKind::Feed, [0.0, -10.0, 22.0], Some(600.0)),
        (MoveKind::Rapid, [0.0, -10.0, 40.0], None),
    ]
}

/// The stream's opening: spindle, offset and its origin.
pub(super) fn head() -> Vec<cnc::Record> {
    vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) },
        cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!("G54") },
        cnc::Record::Param { name: "OriginX".into(), value: json!(ORIGIN[0]) },
        cnc::Record::Param { name: "OriginY".into(), value: json!(ORIGIN[1]) },
        cnc::Record::Param { name: "OriginZ".into(), value: json!(ORIGIN[2]) },
    ]
}

/// An operation's header as `post::dump` writes it: its parameters, then
/// its tool (every operation states its tool), then the section.
pub(super) fn open_section(recs: &mut Vec<cnc::Record>, name: &str) {
    recs.push(cnc::Record::Param { name: "OperationName".into(), value: json!(name) });
    recs.push(cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) });
    recs.push(cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) });
    recs.push(cnc::Record::Tool { number: 3, name: "6MM END MILL".into() });
    recs.push(cnc::Record::Section { begin: true });
}

/// One operation at tool angle `a` (0 = upright: no A words at all, the
/// way every prismatic dump reads).
pub(super) fn face_section(recs: &mut Vec<cnc::Record>, name: &str, a: f64) {
    open_section(recs, name);
    for (k, l, f) in face_local() {
        let abc = (a != 0.0).then_some([a, 0.0, 0.0]);
        recs.push(mv(k, world(a, l), f, abc));
    }
    recs.push(cnc::Record::Section { begin: false });
}

/// The 4-face job: the same square on the faces at A 0, 90, 180 and -90.
pub(super) const FACES: [(&str, f64); 4] = [("TOP", 0.0), ("FACE 90", 90.0), ("FACE 180", 180.0), ("FACE M90", -90.0)];

pub(super) fn four_face_stream() -> String {
    let mut recs = head();
    for (n, a) in FACES {
        face_section(&mut recs, n, a);
    }
    cnc::serialize(&recs)
}

/// A one-operation stream whose every move is at `abc`.
pub(super) fn tilted_stream(abc: [f64; 3]) -> String {
    let mut recs = head();
    open_section(&mut recs, "TILTED");
    for (k, l, f) in face_local() {
        recs.push(mv(k, world(abc[0], l), f, Some(abc)));
    }
    recs.push(cnc::Record::Section { begin: false });
    cnc::serialize(&recs)
}

pub(super) fn word(t: &str) -> Option<(char, f64)> {
    let mut c = t.chars();
    let l = c.next()?;
    let n: f64 = c.as_str().parse().ok()?;
    Some((l, n))
}

/// A line that writes an A word (comments and the program header aside).
pub(super) fn has_a(l: &str) -> bool {
    !l.contains('(') && l.split(' ').any(|t| matches!(word(t), Some(('A', _))))
}

pub(super) fn refused(mch: &Value, stream: &str, why: &str) {
    let out = run(mch, stream);
    assert!(out.warnings.iter().any(|w| w.contains(why)), "must refuse by name ({why}), got {:?}\n{}", out.warnings, out.program);
}
