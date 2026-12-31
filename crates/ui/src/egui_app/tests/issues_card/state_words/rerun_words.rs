//! #6387 slice 3: a stale row whose only moved input is the program ahead
//! has its own message (a check to rerun), and every other move keeps the
//! "stale" message. Both fix by generating the path again.
//! Gate map: covers ui::egui_app::issues_card (rows, edit_words, cache).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType};
use camcraft_app::tools::catalog;

use super::super::super::pane_fold::H;
use super::super::*;
use crate::state::State;

const ROUGH: &str = "Rough1";
const FINISH: &str = "Finish1";
const TOOL: &str = "EM-0400-2FL";

fn top_of(st: &State, body: &str) -> GeoSel {
    let ent = model::find_by_name(&st.world, body).expect("body");
    let feats = model::features_of(&st.world, &ent).expect("features");
    let top = feats.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

fn face_params(depth: f64) -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut params {
        *clearance_z = Height::fixed(30.0);
        *cut_z = Height::fixed(depth);
    }
    params
}

/// A rough and a finish Face, both generated and current.
fn two_faces() -> H {
    let mut h = super::super::super::pane_fold::harness();
    for body in ["a", "b"] {
        let mesh = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0));
        h.state_mut().state.land_import_for_test(format!("{body}.step").into(), ImportModel::from_mesh(body, mesh));
    }
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 1.0, shape: 0 });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("tool").1;
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: TOOL.into(), tool });
    h.run_steps(3);
    for (name, body, depth) in [(ROUGH, "a", 9.0), (FINISH, "b", 7.0)] {
        let src = SrcRef::Selection(vec![top_of(&h.state().state, body)]);
        h.state_mut().state.pending.push_back(CommandKind::CreateOperation { name: name.into(), tool: TOOL.into(), src, params: face_params(depth) });
        h.state_mut().state.pending.push_back(CommandKind::GenerateOperation(name.into()));
        h.run_steps(4);
    }
    h
}

fn row_of(h: &H, name: &str) -> Option<rows::IssueRow> {
    rows_of(h).into_iter().find(|r| r.level == Level::Stale && r.operation() == Some(name))
}

#[test]
fn a_new_path_ahead_reads_check_to_rerun_and_an_own_edit_reads_stale() {
    let mut h = two_faces();
    assert!(rows_of(&h).iter().all(|r| r.level != Level::Stale), "{:?}", rows_of(&h));

    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: ROUGH.into(), params: face_params(8.5) });
    h.run_steps(3);
    let own = row_of(&h, ROUGH).expect("the edited operation is stale");
    assert!(own.cause.contains("needs regenerate") && own.cause.contains("Generate it again"), "{}", own.cause);
    assert!(!own.cause.contains("only the earlier operations changed"), "{}", own.cause);
    assert!(row_of(&h, FINISH).is_none(), "no new path ahead yet");

    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation(ROUGH.into()));
    h.run_steps(4);
    assert!(row_of(&h, ROUGH).is_none(), "the rough path is current again");
    let row = row_of(&h, FINISH).expect("the finish check is out of date");
    assert_eq!(row.fix, Fix::Regenerate(FINISH.into()), "{row:?}");
    assert!(row.cause.contains("only the earlier operations changed"), "{}", row.cause);
    assert!(row.cause.contains("stock check is out of date"), "{}", row.cause);
    assert!(row.cause.contains("Typed heights stay as set: Z 30 mm, Z 7 mm"), "{}", row.cause);
    assert!(!row.cause.contains("needs regenerate"), "{}", row.cause);

    // Another input moves too: the word is the stricter "stale" again.
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: FINISH.into(), params: face_params(6.5) });
    h.run_steps(3);
    let row = row_of(&h, FINISH).expect("still stale");
    assert!(row.cause.contains("needs regenerate") && !row.cause.contains("only the earlier"), "{}", row.cause);

    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation(FINISH.into()));
    h.run_steps(4);
    assert!(rows_of(&h).iter().all(|r| r.level != Level::Stale), "generated again: {:?}", rows_of(&h));
}
