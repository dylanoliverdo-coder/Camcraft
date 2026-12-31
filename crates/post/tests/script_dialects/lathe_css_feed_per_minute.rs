//! #9661: a lathe section with a constant surface speed (G96) turns at the
//! rpm of each diameter. The stream states its feed in mm/min for one rpm,
//! so a feed per minute (G98) cuts at a wrong feed for each turn. The two
//! posts that offer G98 for turning refuse that pair by name. The posts
//! without that option write the same section in feed per revolution.
//!
//! Provenance: the arithmetic rpm = 1000 Vc / (pi D) and our own stream
//! contract (`FeedRate` in mm/min at `SpindleSpeed`); no control manual text.
//!
//! Gate map (M4.4): covers assets/posts/haas-lathe.cps,
//! assets/posts/doosan-puma-lathe.cps, assets/posts/fanuc-lathe.cps,
//! assets/posts/centroid-lathe.cps, assets/posts/tormach-lathe.cps.
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{cnc, engine};
use serde_json::{Value, json};

/// One post: its name and its script.
type Post = (&'static str, &'static str);

const HAAS: Post = ("haas-lathe", include_str!("../../../../assets/posts/haas-lathe.cps"));
const PUMA: Post = ("doosan-puma-lathe", include_str!("../../../../assets/posts/doosan-puma-lathe.cps"));

const FANUC: Post = ("fanuc-lathe", include_str!("../../../../assets/posts/fanuc-lathe.cps"));
const CENTROID: Post = ("centroid-lathe", include_str!("../../../../assets/posts/centroid-lathe.cps"));
const TORMACH: Post = ("tormach-lathe", include_str!("../../../../assets/posts/tormach-lathe.cps"));

const NAMED: &str = "G96 constant surface speed cannot be used with G98 feed per minute - use G99 feed per revolution";

fn run(post: Post, spindle_max: Option<f64>, feed_mode: Option<&str>, records: &[cnc::Record]) -> engine::PostOutput {
    let mch = camcraft_post::post::machine::mirror(&Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max,
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    });
    // The machine facts that the Puma post asks for; the Haas post takes its defaults.
    let mut opts = if post.0 == PUMA.0 {
        json!({
            "gcodeSystem": "A", "machineUnits": "mm", "dpiMode": "0", "leastInputIncrement": "0.001mm",
            "tWordDigits": "4", "spindlePWord": "none", "extendedOffsets": "48", "rigidTapOption": "enabled",
            "g76Format": "two-block", "g83PeckMode": "full-retract"
        })
    } else {
        json!({})
    };
    if let Some(mode) = feed_mode {
        opts["feedMode"] = json!(mode);
    }
    engine::run_with(post.1, &mch, &cnc::serialize(records), &opts).expect("the script runs")
}

fn param(name: &str, value: Value) -> cnc::Record {
    cnc::Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, y: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec { kind, x: 0.0, y, z, feed, center: None, ccw: false, plane: Default::default(), abc: None })
}

/// The facing of the issue: a 30 mm bar, S6000, 900 mm/min (0.15 mm for each
/// turn), with a surface speed of 200 m/min when `css` is true.
fn facing(css: bool) -> Vec<cnc::Record> {
    let mut r = vec![
        param("StockXYLeft", json!(-15.0)),
        param("StockXYRight", json!(15.0)),
        param("StockXYFront", json!(-15.0)),
        param("StockXYBack", json!(15.0)),
        param("StockZTop", json!(79.0)),
        param("SpindleSpeed", json!(6000.0)),
        param("WorkOffset", json!(1)),
    ];
    if css {
        r.push(param("SurfaceSpeed", json!(200.0)));
    }
    r.extend([
        cnc::Record::Tool { number: 1, name: "OD".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 17.0, 78.5, None),
        mv(MoveKind::Feed, 15.0, 78.5, Some(900.0)),
        mv(MoveKind::Feed, -0.8, 78.5, Some(900.0)),
        mv(MoveKind::Rapid, -0.8, 82.0, None),
        mv(MoveKind::Rapid, 17.0, 82.0, None),
        cnc::Record::Section { begin: false },
    ]);
    r
}

#[test]
fn feed_per_minute_with_a_constant_surface_speed_is_refused_by_name() {
    for post in [HAAS, PUMA] {
        let out = run(post, Some(12000.0), Some("G98"), &facing(true));
        let named = out.warnings.iter().filter(|w| w.contains(NAMED)).count();
        assert_eq!(named, 1, "{}: {:?}\n{}", post.0, out.warnings, out.program);
        assert!(!out.program.contains("G96"), "{}: no surface speed under G98:\n{}", post.0, out.program);
    }
}

#[test]
fn a_later_surface_speed_section_is_refused_after_a_constant_rpm_section() {
    for post in [HAAS, PUMA] {
        let mut r = facing(false);
        r.extend(facing(true));
        let out = run(post, Some(12000.0), Some("G98"), &r);
        assert!(out.warnings.iter().any(|w| w.contains(NAMED)), "{}: {:?}\n{}", post.0, out.warnings, out.program);
    }
}

#[test]
fn the_refusal_names_the_feed_mode_also_when_no_spindle_maximum_is_stated() {
    for post in [HAAS, PUMA] {
        let out = run(post, None, Some("G98"), &facing(true));
        assert!(out.warnings.iter().any(|w| w.contains(NAMED)), "{}: {:?}", post.0, out.warnings);
    }
}

#[test]
fn feed_per_revolution_with_a_constant_surface_speed_still_posts() {
    for post in [HAAS, PUMA] {
        for mode in [None, Some("G99")] {
            let out = run(post, Some(12000.0), mode, &facing(true));
            assert!(out.warnings.is_empty(), "{} {mode:?}: {:?}", post.0, out.warnings);
            assert!(out.program.contains("G96 S200"), "{} {mode:?}:\n{}", post.0, out.program);
            assert!(out.program.contains("F0.15"), "{} {mode:?}:\n{}", post.0, out.program);
        }
    }
}

#[test]
fn feed_per_minute_at_a_constant_rpm_still_posts() {
    for post in [HAAS, PUMA] {
        let out = run(post, Some(12000.0), Some("G98"), &facing(false));
        assert!(out.warnings.is_empty(), "{}: {:?}", post.0, out.warnings);
        assert!(out.program.contains("G97 S6000"), "{}:\n{}", post.0, out.program);
        assert!(out.program.contains("G98") && out.program.contains("F900."), "{}:\n{}", post.0, out.program);
    }
}

#[test]
fn the_posts_without_a_feed_mode_option_write_feed_per_revolution() {
    for (post, per_rev, per_minute) in [(FANUC, "G99", "G98"), (CENTROID, "G99", "G98"), (TORMACH, "G95", "G94")] {
        let out = run(post, Some(12000.0), None, &facing(true));
        assert!(out.warnings.is_empty(), "{}: {:?}", post.0, out.warnings);
        assert!(out.program.contains("G96 ") && out.program.contains(per_rev), "{}:\n{}", post.0, out.program);
        assert!(!out.program.contains(per_minute), "{}:\n{}", post.0, out.program);
        assert!(out.program.contains("F0.15") && !out.program.contains("F900"), "{}:\n{}", post.0, out.program);
    }
}
