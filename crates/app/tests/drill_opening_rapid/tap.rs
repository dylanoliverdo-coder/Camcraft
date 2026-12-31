//! The tap row's fixtures (#10162 point 3): the catalog tap, the mill
//! machine value, the tap chain the generator states, and the tap matrix
//! every post reads. The app's own door refuses a tap on solid stock
//! without a pilot hole (#5180, the tap gate), so the tap row goes the
//! generator route - the route of `issue_chain` and the Klartext row.
//!
//! Provenance: our own tests over our own posts and stream format.

use camcraft_app::commands::{History, LoadMachine};
use camcraft_app::drilling::{drill, BreakThroughFrom, CycleChoice, CycleParams, Hole, THROUGH_CLEAR};
use camcraft_app::geo2d::Point2;
use camcraft_app::post::{cnc, dump, engine};
use camcraft_app::posting;
use camcraft_app::schema::PostOptions;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

use super::support::{issue_dump, read, FLOOR, STOCK_TOP, Row};

/// The catalog tap of the suite: pitch 1.0 mm/rev at 600 rpm, so the
/// tapping feed the generator states is `rpm * pitch` = 600 mm/min and the
/// tap validation (a positive pitch x rpm) passes. The Klartext row states
/// the pitch at its four-decimal resolution (600 / 600 = 1.0000).
pub(crate) fn tap_tool() -> Tool {
    let mut t = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TAP-M6")
        .map(|(_, t)| t)
        .expect("catalog tap TAP-M6");
    t.flute_len = 40.0;
    t
}

/// The machine value the matrix's mill posts read: the EMCO VMC-200, mounted
/// the way the comparison world mounts it.
fn mill_machine() -> serde_json::Value {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    posting::machine_value(&world)
}

/// #10162 point 3: the tap chain at the stated clearance, as the posts read
/// it. Built by `drilling::drill` (the route of `issue_chain`): the tap feed
/// is the tool's own pitch x rpm, and the app's command door stays out of
/// it because that door refuses a tap on solid stock without a pilot hole
/// (#5180). The dump states the catalog tap and the comparison world's
/// stock top, and the hole carries the tool's own diameter at the same
/// centre as the world route's hole.
fn tap_stream(clearance_z: f64) -> String {
    let tool = tap_tool();
    let hole = Hole {
        xy: Point2::new(20.0, 20.0),
        radius: tool.diameter * 0.5,
        entry_z: STOCK_TOP,
        floor_z: FLOOR,
        through: false,
        stepped: false,
    };
    let params = CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z,
        r_z: STOCK_TOP,
        hop_z: None,
        bottom_z: Some(FLOOR),
        cycle: CycleChoice::Tap,
        peck: 4.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        tool: &tool,
        holes: &[hole],
        deep: None,
    };
    let chain = drill(&params).expect("the generator makes the tap chain of the row");
    cnc::serialize(&dump(&chain, &issue_dump(clearance_z, "T1", "tap", tool.diameter, tool.rpm)))
}

/// The tap row of the matrix comparison: every post over the tap stream at
/// the stated clearance, in the shape `matrix` gives the world route.
pub(crate) fn tap_matrix(clearance_z: f64, posts: &[&str]) -> Vec<Row> {
    let stream = tap_stream(clearance_z);
    let machine = mill_machine();
    let options = posting::options_value(PostOptions::default());
    posts
        .iter()
        .map(|stem| {
            let cps = read(&format!("assets/posts/{stem}.cps"));
            let row = match engine::run_with(&cps, &machine, &stream, &options) {
                Ok(out) => Ok((out.program, out.warnings)),
                Err(e) => Err(format!("{e}")),
            };
            ((*stem).to_string(), row)
        })
        .collect()
}
