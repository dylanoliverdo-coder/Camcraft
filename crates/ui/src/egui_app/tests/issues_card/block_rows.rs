//! #9357: an operation that comes in under the block of an earlier setup with no
//! operation has one row in Issues. The row is a note: it does not stop the post,
//! and it goes when the block goes.
//! Gate map: covers ui::egui_app::issues_card (block_rows, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::egui_app::issues_card::rows::{self, Fix, IssueRow, Level};
use crate::state::State;

const TOOL: &str = "EM-1000-4FL";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 6.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(14.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn block(st: &mut State, side: f64, high: f64) {
    let cmd = SetStock::new(&st.world, StockShape::Box { dx: side, dy: side, dz: high }, Location::default()).expect("stock");
    st.history.execute(&st.world, cmd);
}

/// Setup1 has a block of 60 and no operation. Setup2 faces its own block of 15.
fn job() -> State {
    let mut st = State::new();
    st.history.execute(&st.world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 14.0))));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    st.history.execute(&st.world, AddTool::new(&st.world, TOOL, tool).expect("tool"));
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup1"), None).expect("Setup1"));
    block(&mut st, 60.0, 60.0);
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup2")).expect("activate"));
    block(&mut st, 40.0, 15.0);
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Face2", TOOL, SrcRef::Stock, face()).expect("op"));
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Face2").expect("generate"));
    st.doc_version += 1;
    st
}

fn about(st: &State) -> Vec<IssueRow> {
    rows::collect(st).into_iter().filter(|r| r.cause.contains("has a stock block and no operation")).collect()
}

#[test]
fn the_block_of_an_empty_setup_has_a_note_that_does_not_stop_the_post() {
    let mut st = job();
    let found = about(&st);
    assert_eq!(found.len(), 1, "{found:?}");
    let row = &found[0];
    assert!(row.level == Level::Note && !row.say.stops, "{row:?}");
    assert!(row.cause.starts_with("Face2: setup 'Setup1'") && row.cause.contains("Z 60 mm") && row.cause.contains("Z 25 mm"), "{row:?}");
    assert_eq!(row.fix, Fix::Open("Face2".into()));

    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup1")).expect("activate"));
    block(&mut st, 60.0, 15.0);
    st.doc_version += 1;
    assert!(about(&st).is_empty(), "{:?}", about(&st));
}
