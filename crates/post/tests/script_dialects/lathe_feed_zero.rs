//! #9631: a feed that a lathe post can only write as F0 is refused by name, in
//! each post, in mm and inch, per turn and per minute. Centroid and Tormach
//! wrote F0 without a word.
//!
//! Gate map: covers assets/posts/tormach-lathe.cps, centroid-lathe.cps,
//! fanuc-lathe.cps, haas-lathe.cps, doosan-puma-lathe.cps, sinumerik-lathe.cps
//! (the F word), camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

const POSTS: [(&str, &[&str]); 6] = [
    ("tormach-lathe", &["G95"]),
    ("centroid-lathe", &["G99"]),
    ("fanuc-lathe", &["G99"]),
    ("haas-lathe", &["G99", "G98"]),
    ("doosan-puma-lathe", &["G99", "G98"]),
    ("sinumerik-lathe", &["g95", "g94"]),
];

fn options(units: &str, mode: &str) -> Value {
    let step = if units == "inch" { "0.0001in" } else { "0.001mm" };
    json!({
        "Units": units, "feedMode": mode,
        // What the Doosan post asks of its control.
        "gcodeSystem": "A", "machineUnits": units, "dpiMode": "0", "leastInputIncrement": step, "tWordDigits": "4",
        "spindlePWord": "none", "extendedOffsets": "0", "rigidTapOption": "disabled", "g76Format": "two-block",
    })
}

/// A cut (a line, an arc or a drill cycle) at `feed` mm/min and `rpm`.
fn post(name: &str, opts: &Value, what: &str, rpm: f64, feed: f64) -> engine::PostOutput {
    let mv = |kind, x, z, feed, center| Record::Move(MoveRec { kind, x, y: 0.0, z, feed, center, ccw: center.is_some(), plane: ArcPlane::Xz, abc: None });
    let mut stream = vec![
        Record::Param { name: "OperationName".into(), value: json!("CUT") },
        Record::Param { name: "SpindleSpeed".into(), value: json!(rpm) },
    ];
    // The block and the clearance, which Tormach needs for its G30.
    for (name, value) in [("ClearancePlane", 5.0), ("StockXYLeft", -15.0), ("StockXYRight", 15.0), ("StockXYFront", -15.0), ("StockXYBack", 15.0), ("StockZTop", 0.0)] {
        stream.push(Record::Param { name: name.into(), value: json!(value) });
    }
    stream.extend([Record::Tool { number: 1, name: "T1".into() }, Record::Section { begin: true }]);
    match what {
        "drill" => {
            stream.push(mv(MoveKind::Rapid, 0.0, 5.0, None, None));
            stream.push(Record::Cycle(CycleRec { kind: CycleKind::Drill, x: 0.0, y: 0.0, r_z: 2.0, bottom_z: -10.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(feed) }));
        }
        "arc" => {
            stream.push(mv(MoveKind::Rapid, 10.0, 0.0, None, None));
            stream.push(mv(MoveKind::Feed, 20.0, -10.0, Some(feed), Some((10.0, -10.0))));
        }
        _ => {
            stream.push(mv(MoveKind::Rapid, 20.0, 2.0, None, None));
            stream.push(mv(MoveKind::Feed, 10.0, 0.0, Some(feed), None));
        }
    }
    stream.push(Record::Section { begin: false });
    let cps = std::fs::read_to_string(recorded::repo().join(format!("assets/posts/{name}.cps"))).expect("post");
    let machine = json!({ "name": "LATHE", "spindleMax": 6000.0, "coolants": [{ "name": "Flood", "mCode": "M8" }] });
    engine::run_with(&cps, &machine, &cnc::serialize(&stream), opts).expect("runs")
}

fn f_words(program: &str) -> Vec<f64> {
    program.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()).collect()
}

#[test]
fn a_feed_under_the_step_of_the_f_word_is_refused_and_never_f0() {
    for (name, modes) in POSTS {
        for units in ["mm", "inch"] {
            for mode in modes {
                let opts = options(units, mode);
                // The Tormach lathe has no drill cycle: it drills in lines.
                let cuts: &[&str] = if name == "tormach-lathe" { &["line", "arc"] } else { &["line", "arc", "drill"] };
                for what in cuts {
                    // The stream has thousandths of a mm/min: 0.001 is its least feed.
                    let per_minute = mode.ends_with("98") || mode.ends_with("94");
                    let rpm = if per_minute { 1.0 } else { 6000.0 };
                    let low = post(name, &opts, what, rpm, 0.001);
                    let id = format!("{name}, {units}, {mode}, {what}");
                    let f = f_words(&low.program);
                    assert!(!f.contains(&0.0), "{id}: {f:?}\n{}", low.program);
                    let refused = low.warnings.iter().any(|w| w.contains("F0") || w.contains("outside control F range"));
                    // Haas and Doosan can write F0.001 in mm.
                    assert!(refused || f.contains(&0.001), "{id}: {:?}", low.warnings);
                    let cut = post(name, &opts, what, 1000.0, 200.0);
                    assert!(!cut.warnings.iter().any(|w| w.contains("F0") || w.contains("F range")), "{id}: {:?}", cut.warnings);
                    assert!(f_words(&cut.program).iter().any(|f| *f > 0.0), "{id}: {:?} {}", cut.warnings, cut.program);
                }
            }
        }
    }
}

/// The last feed that Tormach and Centroid write, and the first one that they refuse.
#[test]
fn the_step_of_the_f_word_is_the_limit() {
    for (name, units, written, lost) in [
        ("tormach-lathe", "mm", 0.06, 0.04),
        ("tormach-lathe", "inch", 0.14, 0.12),
        ("centroid-lathe", "mm", 0.06, 0.04),
        ("centroid-lathe", "inch", 1.3, 1.2),
    ] {
        let opts = options(units, "G99");
        let refused = |feed: f64| post(name, &opts, "line", 1000.0, feed).warnings.iter().any(|w| w.contains("least increment (F0)"));
        assert!(!refused(written) && refused(lost), "{name}, {units}");
    }
}
