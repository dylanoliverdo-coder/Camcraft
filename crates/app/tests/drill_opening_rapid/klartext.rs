//! The fixtures of the Klartext row (#9923 review fix, round 5): the
//! qualified machine value the post reads, and one native job on that
//! machine at the stated clearance. The shared fixtures live in
//! `support.rs`, the tap fixtures in `tap.rs`, the tests in the parent
//! file.
//!
//! Provenance: our own tests over our own posts and stream format; the
//! machine facts from the shipped Fehlmann Picomax 55 (iTNC 530) file.

use camcraft_app::commands::{History, LoadMachine};
use camcraft_app::drilling::{drill, BreakThroughFrom, CycleChoice, CycleParams, Hole, THROUGH_CLEAR};
use camcraft_app::geo2d::Point2;
use camcraft_app::post::{cnc, dump, engine};
use camcraft_app::posting;
use camcraft_app::schema::PostOptions;
use camcraft_app::tools::Tool;
use camcraft_app::world::new_world;

use super::support::{issue_dump, read, FLOOR, STOCK_TOP};

/// The machine value the Klartext post reads - the qualified Picomax,
/// mounted the way the app mounts it, so the post's profile checks read
/// the machine's own facts (iTNC 530 NC 340490-03, manual-retract-top,
/// verified quill).
pub(crate) fn klartext_machine() -> serde_json::Value {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Fehlmann Picomax 55 (iTNC 530)").expect("Picomax mounts"),
    );
    posting::machine_value(&world)
}

/// One native Klartext job on the qualified machine at the stated
/// clearance. The chain is the generator's own (`drilling::drill`, the
/// route of `issue_chain`), the hole carries the tool's own diameter, and
/// the dump states the tool the stream carries. The peck kinds state the
/// whole travel as their peck, so their chain is one plunge: the native
/// cycle 200, not a peck chain.
///
/// The stock top stands 10 mm below the R plane (`STOCK_TOP`): the post's
/// standing law refuses a clearance plane at or below the stock top
/// ("the operation must start at or above ClearancePlane, above the
/// stock"), and the review's scenario is a clearance at or below R with
/// the stock below it. The hole's entry surface is that stock top; the
/// cycle cuts from the R plane to the floor, and the peck kinds state the
/// whole R-to-floor travel as their peck (one plunge, the native cycle).
pub(crate) fn post_klartext(
    cycle: CycleChoice,
    tool: &Tool,
    tool_kind: &str,
    clearance_z: f64,
) -> Result<String, String> {
    let stock_top = STOCK_TOP - 10.0;
    let hole = Hole {
        xy: Point2::new(0.0, 0.0),
        radius: tool.diameter * 0.5,
        entry_z: stock_top,
        floor_z: FLOOR,
        through: false,
        stepped: false,
    };
    let peck = if matches!(cycle, CycleChoice::Peck | CycleChoice::Deep) {
        STOCK_TOP - FLOOR
    } else {
        4.0
    };
    let params = CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z,
        r_z: STOCK_TOP,
        hop_z: None,
        bottom_z: Some(FLOOR),
        cycle,
        peck,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        tool,
        holes: &[hole],
        deep: None,
    };
    let chain = drill(&params).expect("the generator makes the chain of the row");
    let mut d = issue_dump(clearance_z, "T1", tool_kind, tool.diameter, tool.rpm);
    d.stock_top_z = stock_top;
    let stream = cnc::serialize(&dump(&chain, &d));
    let cps = read("assets/posts/heidenhain-klartext.cps");
    let machine = klartext_machine();
    let options = posting::options_value(PostOptions::default());
    engine::run_with(&cps, &machine, &stream, &options)
        .map(|out| out.program)
        .map_err(|e| format!("{e}"))
}
