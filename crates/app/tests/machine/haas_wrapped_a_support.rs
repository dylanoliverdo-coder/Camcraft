//! #5191: the streams, the runs and the readers that the Haas wrapped-A
//! tests share (`haas_wrapped_a.rs`, `haas_wrapped_a_refusals.rs`,
//! `haas_wrapped_a_limits.rs`).
//! Provenance: our own test helpers over our own machine file and post.
//!
//! Gate map (M4.4): covers post::post (haas.cps wrapped A), post::machine
//! (rotary speeds mirror), app::posting (MACHINES registry).

use camcraft_app::cl::MoveKind;
use camcraft_app::machine::parse_mch;
use camcraft_app::post::{cnc, engine, machine};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) const HRT: &str = "Haas VF-2 + HRT210";
pub(super) const A_RATE: f64 = 4500.0;
pub(super) const LINEAR_FEED: f64 = 16510.0;

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

pub(super) fn mirrored() -> Value {
    let text = camcraft_app::posting::builtin_machine_text(HRT).unwrap_or_else(|why| panic!("{HRT}: {why}"));
    machine::mirror(&parse_mch(text).unwrap_or_else(|e| panic!("{HRT}: {e}")))
}

pub(super) fn run_opts(mch: &Value, stream: &str, opts: &Value) -> engine::PostOutput {
    let cps = std::fs::read_to_string(repo("assets/posts/haas.cps")).expect("the post");
    engine::run_with(&cps, mch, stream, opts).unwrap_or_else(|e| panic!("the engine runs: {e}"))
}

/// A metric document with the brake codes off: the expected words are
/// plain mm and mm/min.
pub(super) fn run(mch: &Value, stream: &str) -> engine::PostOutput {
    run_opts(mch, stream, &json!({ "Units": "mm" }))
}

/// A point stated in the frame the tool stands up in at tool angle `a`
/// (the work offset is the world origin), carried to the world the
/// stream speaks: the part turned by +a about X - written by hand, so
/// the post is checked against an independent rotation.
pub(super) fn world(a: f64, l: [f64; 3]) -> [f64; 3] {
    let (s, c) = a.to_radians().sin_cos();
    [l[0], l[1] * c - l[2] * s, l[1] * s + l[2] * c]
}

pub(super) fn mv(kind: MoveKind, a: f64, l: [f64; 3], feed: Option<f64>) -> cnc::Record {
    let p = world(a, l);
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x: p[0],
        y: p[1],
        z: p[2],
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: Some([a, 0.0, 0.0]),
    })
}

pub(super) fn section(recs: &mut Vec<cnc::Record>, name: &str, moves: Vec<cnc::Record>) {
    recs.push(cnc::Record::Param { name: "OperationName".into(), value: json!(name) });
    recs.push(cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) });
    recs.push(cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) });
    recs.push(cnc::Record::Section { begin: true });
    recs.extend(moves);
    recs.push(cnc::Record::Section { begin: false });
}

pub(super) fn head() -> Vec<cnc::Record> {
    vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) },
        cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!("G54") },
        cnc::Record::Tool { number: 3, name: "6MM BALL".into() },
    ]
}

/// Approach on the A axis at A0: the tip on the centerline, so no
/// turning move bows and every F word below is the time law alone.
pub(super) fn approach() -> Vec<cnc::Record> {
    vec![
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 40.0], None),
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 5.0], None),
        mv(MoveKind::Plunge, 0.0, [0.0, 0.0, 0.0], Some(200.0)),
    ]
}

/// The pinned job: the feed-capped and the rate-capped G93 moves, an
/// XYZ-only feed (G94 back), A-only turns through 180 and 360 (G93 too),
/// a rapid away; then an upright operation (A back at the safe Z).
pub(super) fn wrap_stream(end_deg: f64) -> String {
    let mut recs = head();
    let mut w = approach();
    w.extend([
        // 50 mm of X while A turns 1 degree: the feed decides the time.
        mv(MoveKind::Feed, 1.0, [50.0, 0.0, 0.0], Some(600.0)),
        // 1 mm of X while A turns 90: the A rate decides.
        mv(MoveKind::Feed, 91.0, [51.0, 0.0, 0.0], Some(600.0)),
        // X alone: back to G94 at the programmed feed.
        mv(MoveKind::Feed, 91.0, [60.0, 0.0, 0.0], Some(600.0)),
        // A alone, on through 180 (the stream's -179 posts as 181) ...
        mv(MoveKind::Feed, 181.0, [60.0, 0.0, 0.0], Some(600.0)),
        mv(MoveKind::Feed, 271.0, [60.0, 0.0, 0.0], Some(600.0)),
        // ... and on through 360 (the stream's 1 posts as 361).
        mv(MoveKind::Feed, end_deg, [60.0, 0.0, 0.0], Some(600.0)),
        mv(MoveKind::Rapid, end_deg, [60.0, 0.0, 40.0], None),
    ]);
    section(&mut recs, "WRAP", w);
    section(
        &mut recs,
        "TOP",
        vec![
            mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 40.0], None),
            mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 5.0], None),
            mv(MoveKind::Plunge, 0.0, [0.0, 0.0, 0.0], Some(200.0)),
            mv(MoveKind::Rapid, 0.0, [0.0, 0.0, 40.0], None),
        ],
    );
    cnc::serialize(&recs)
}

pub(super) fn lines(nc: &str) -> Vec<&str> {
    nc.lines().collect()
}

pub(super) fn after<'a>(nc: &'a str, first: &str) -> Vec<&'a str> {
    let l = lines(nc);
    let i = l.iter().position(|x| *x == first).unwrap_or_else(|| panic!("no line {first}\n{nc}"));
    l[i..].to_vec()
}

pub(super) fn word(line: &str, c: char) -> f64 {
    line.split(' ')
        .find_map(|w| w.strip_prefix(c).and_then(|v| v.parse().ok()))
        .unwrap_or_else(|| panic!("no {c} on {line}"))
}

pub(super) fn f_of(line: &str) -> f64 {
    word(line, 'F')
}

/// The HRT210 is `table_rh` about +X: its A word is minus the tool angle.
pub(super) fn tool_angle(line: &str) -> f64 {
    -word(line, 'A')
}

/// The G93 word the time law gives: the longer of (path + one rounding
/// step of slack) / feed and the turn / the A rate, floored to 0.001.
pub(super) fn inverse_time(path_mm: f64, feed: f64, turn_deg: f64, rate: f64) -> f64 {
    let t = ((path_mm + 0.001 * 3f64.sqrt()) / feed).max(turn_deg / rate);
    (1.0 / t * 1000.0 + 1e-9).floor() / 1000.0
}

/// A point of the part held under the tool while A turns 10 degrees,
/// `r` off the axis: the tip's own path is nil, so the A rate alone
/// would time each block, while the printed Y and Z sweep a chord round
/// the axis.
pub(super) fn held_point_stream(r: f64) -> String {
    let (s, c) = 10f64.to_radians().sin_cos();
    let mut recs = head();
    let w = vec![
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, r + 40.0], None),
        mv(MoveKind::Rapid, 0.0, [0.0, 0.0, r + 5.0], None),
        mv(MoveKind::Plunge, 0.0, [0.0, 0.0, r], Some(200.0)),
        mv(MoveKind::Feed, 10.0, [0.0, r * s, r * c], Some(600.0)),
    ];
    section(&mut recs, "HELD", w);
    cnc::serialize(&recs)
}

/// The turning blocks after the plunge onto the held point.
pub(super) fn held_turns(nc: &str) -> Vec<&str> {
    let turns: Vec<&str> =
        after(nc, "G1 X0. Y0. Z335. F200.")[1..].iter().copied().take_while(|l| l.contains(" A")).collect();
    assert!(turns.len() >= 2 && turns[0].starts_with("G93 G1 "), "{turns:?}\n{nc}");
    turns
}
