//! #3491 item 1: a short arc through a `.cl` dump. The CLI posts a `.cl`
//! file (`cl::text::to_text`, then `from_text`, then the stream). The
//! `.cl` record has no start: after the reader, the start and the end of
//! an arc under one micrometre are the same point, and the stream and
//! every post read it as a full turn. The `.cl` writer now takes the
//! arc floor of the cl crate (`cl::arc_floor`, the stream writer's law of
//! #3442 plus the one-micrometre chord), so the arc posts as the straight
//! move it is by both routes.
//!
//! Provenance: our own invariants; the reproduction is the one that
//! mkinney gave on #3491 (centre X10 Y5, R5, a 0.3 um chord). The arc
//! reader is the #3442 one (our own code).
//!
//! Gate map (M4.4): covers camcraft_cl::cl::text, camcraft_cl::cl::arc_floor,
//! camcraft_post::post::cnc, assets/posts/fanuc.cps.

use camcraft_post::cl::text::{from_text, to_text};
use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::cnc;
use camcraft_post::post::{dump, engine, Dump};
use serde_json::json;
use std::path::Path;

use crate::reader;
use reader::arc_blocks;

fn fanuc(stream: &str) -> String {
    let rel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/fanuc.cps");
    let cps = std::fs::read_to_string(&rel).unwrap_or_else(|e| panic!("{}: {e}", rel.display()));
    let machine = json!({"name": "ARC MILL", "spindleMax": 12000, "safeRetractZ": 0});
    match engine::run_with(&cps, &machine, stream, &json!({ "Units": "mm" })) {
        Ok(out) => out.program,
        Err(e) => panic!("fanuc: {e}"),
    }
}

fn stream(t: &Toolpath) -> String {
    let d = Dump {
        op_name: "Short arc",
        tool_number: 1,
        tool_name: "EM-0400-2FL",
        tool_kind: "Flat end mill",
        tool_diameter: 4.0,
        rpm: 6000.0,
        clearance_z: 18.0,
        retract_z: 18.0,
        top_z: 6.0,
        stock: [-20.0, 40.0, -20.0, 40.0],
        stock_top_z: 6.0,
        stock_bottom_z: Some(-10.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(t, &d))
}

/// A feed to (10, 0), the CCW arc about (10, 5), R5, through 6e-5 rad (a
/// 0.3 um chord), then a feed to (20, 0). The arc is a recorded move, as a
/// read or a transformed path holds it.
fn path() -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let t: f64 = 6e-5;
    let end = p(10.0 + 5.0 * t.sin(), 5.0 - 5.0 * t.cos());
    Toolpath::new(vec![
        Move::new(MoveKind::Feed, p(0.0, 0.0), p(10.0, 0.0), Some(800.0)),
        Move::new(MoveKind::Feed, p(10.0, 0.0), end, Some(800.0)).with_arc(Point2::new(10.0, 5.0), true),
        Move::new(MoveKind::Feed, end, p(20.0, 0.0), Some(800.0)),
    ])
}

#[test]
fn a_sub_micrometre_arc_through_a_cl_dump_posts_no_full_circle_on_fanuc() {
    let t = path();
    assert_eq!(t.arc_count(), 1, "the fixture holds the arc");
    let direct = fanuc(&stream(&t));
    assert!(arc_blocks(&direct, false).is_empty(), "direct: the short arc posts as a line: {direct}");
    let text = to_text(&t).expect("finite");
    let read = from_text(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let via_cl = fanuc(&stream(&read));
    assert!(arc_blocks(&via_cl, false).is_empty(), "#3491: via the .cl text the arc posts a full circle: {text}\n{via_cl}");
}
