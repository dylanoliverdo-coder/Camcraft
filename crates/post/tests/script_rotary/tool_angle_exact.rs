//! #4604: `toolAngle` in 4-axis A posts (`tormach.cps`, `haas.cps`) must not
//! pass exact A-only moves (`B == 0`, `C == 0`, or `B == +-180`) through
//! platform `Math.sin`/`Math.cos`/`Math.atan2` where 1e-13 deg noise flips
//! odd-sum milli-degree turning midpoints across hosts.
//!
//! Provenance: original CL streams over our shipped posts and machines.
//! Gate map (M4.4): covers assets/posts/tormach.cps, assets/posts/haas.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, machine};
use serde_json::json;

const TORMACH_POST: &str = include_str!("../../../../assets/posts/tormach.cps");
const HAAS_POST: &str = include_str!("../../../../assets/posts/haas.cps");
const MICROARC: &str = include_str!("../../../../assets/machines/tormach-770mx-microarc4.mch");
const HRT210: &str = include_str!("../../../../assets/machines/haas-vf2-hrt210.mch");

fn mv(kind: MoveKind, a: f64, b: f64, z: f64) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x: 0.0,
        y: 0.0,
        z,
        feed: (kind != MoveKind::Rapid).then_some(800.0),
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: Some([a, b, 0.0]),
    })
}

fn stream_pair(a_start: f64, a_end: f64) -> String {
    let recs = vec![
        cnc::Record::Param { name: "OperationName".into(), value: json!("HalfTie") },
        cnc::Record::Param { name: "OperationKind".into(), value: json!("Rotary Parallel") },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) },
        cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!("G54") },
        cnc::Record::Tool { number: 1, name: "BN".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, a_start, 0.0, 40.0),
        mv(MoveKind::Feed, a_start, 0.0, 25.0),
        mv(MoveKind::Feed, a_end, 0.0, 25.0),
        cnc::Record::Section { begin: false },
    ];
    cnc::serialize(&recs)
}

fn a_words(program: &str) -> Vec<String> {
    program
        .lines()
        .filter(|l| l.starts_with("G1 ") || l.starts_with("G93 "))
        .filter_map(|l| l.split_whitespace().find(|w| w.starts_with('A')).map(str::to_owned))
        .collect()
}

#[test]
fn odd_sum_millidegree_turning_midpoints_match_exact_ieee754_in_both_directions() {
    let tormach_mch = machine::mirror(&parse_mch(MICROARC).expect("microarc parses"));
    let haas_mch = machine::mirror(&parse_mch(HRT210).expect("hrt210 parses"));
    // Exact odd-sum milli-degree pairs whose u=0.5 midpoints land on .0005 ties.
    let cases = [
        (128.859, 133.302, 131.081),
        (34.410, 37.775, 36.093),
        (-21.950, -25.459, -23.704),
        (146.754, 143.735, 145.245),
        (138.407, 130.000, 134.204),
        (-138.407, -130.000, -134.204),
    ];
    for (post_name, post, mch, sign) in [
        ("tormach", TORMACH_POST, &tormach_mch, 1.0_f64),
        ("haas", HAAS_POST, &haas_mch, -1.0_f64),
    ] {
        for (a0, a1, mid_deg) in cases {
            let mid_want = format!("A{}", sign * mid_deg);
            let fwd = engine::run_with(post, mch, &stream_pair(a0, a1), &json!({"Units": "mm"}))
                .expect("forward post");
            let rev = engine::run_with(post, mch, &stream_pair(a1, a0), &json!({"Units": "mm"}))
                .expect("reverse post");
            assert!(fwd.warnings.is_empty(), "{post_name} fwd: {:?}", fwd.warnings);
            assert!(rev.warnings.is_empty(), "{post_name} rev: {:?}", rev.warnings);
            let fwd_a = a_words(&fwd.program);
            let rev_a = a_words(&rev.program);
            assert!(
                fwd_a.contains(&mid_want),
                "{post_name} ({a0}->{a1}) expected {mid_want}, got {fwd_a:?}"
            );
            assert!(
                rev_a.contains(&mid_want),
                "{post_name} ({a1}->{a0}) expected {mid_want}, got {rev_a:?}"
            );
        }
    }
}

#[test]
fn b_180_face_underneath_posts_as_a180_without_trig_drift() {
    let tormach_mch = machine::mirror(&parse_mch(MICROARC).expect("microarc parses"));
    let haas_mch = machine::mirror(&parse_mch(HRT210).expect("hrt210 parses"));
    let recs = vec![
        cnc::Record::Param { name: "OperationName".into(), value: json!("Under") },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) },
        cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!("G54") },
        cnc::Record::Tool { number: 1, name: "EM".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 180.0, 20.0),
        mv(MoveKind::Plunge, 0.0, 180.0, 0.0),
        cnc::Record::Section { begin: false },
    ];
    let stream = cnc::serialize(&recs);
    for (post_name, post, mch) in [
        ("tormach", TORMACH_POST, &tormach_mch),
        ("haas", HAAS_POST, &haas_mch),
    ] {
        let out = engine::run_with(post, mch, &stream, &json!({"Units": "mm"})).expect("post runs");
        assert!(out.warnings.is_empty(), "{post_name}: {:?}", out.warnings);
        assert!(
            out.program.contains("A180") || out.program.contains("A-180"),
            "{post_name}:\n{}",
            out.program
        );
    }
}
