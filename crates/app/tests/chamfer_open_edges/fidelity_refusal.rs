//! #6546: a 2D Chamfer (a cone ride) is refused on a reduced-fidelity model,
//! and the refusal names the one action that raises the fidelity for the
//! cause: a tolerance the FILE states does not move with the STEP facet
//! budget, so only a tighter export does. The refusal itself stays (#1053:
//! no law holds the ride to the model, so it cannot be verified).
//!
//! Gate map (#6546): covers app::model_fidelity (op_problem, advice_with_tolerance, facts_with_reason).
//!
//! Provenance: our own fixtures over our own laws; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::operation::{retype_params, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::schema::CoarseCause;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_fidelity};

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(),
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        cut_z: Height::of(HeightReference::TopOfStock, 0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    }
}

/// The refusal text of an op of `ty` on a plate-sized brick imported at
/// `chord` mm with the given cause record.
fn refusal(ty: OpType, chord: f64, file_tolerance: bool, cause: CoarseCause) -> Option<String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 10.0))));
    let part = model::find_by_name(&world, "plate").expect("plate");
    model_fidelity::set_with_reason(&world, &part, Some(chord), file_tolerance, cause);
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "BASE", "EM-1000-4FL", SrcRef::Entity("plate".into()), face()).expect("create"));
    let base = model::operation_of(&world, &model::find_by_name(&world, "BASE").expect("op")).expect("an op to copy");
    let op = camcraft_app::schema::Operation { params: retype_params(&face(), ty.ordinal()), ..base };
    model_fidelity::op_problem(&world, "OP", &op)
}

#[test]
fn a_chamfer_on_a_file_tolerance_model_names_only_the_tighter_export() {
    for ty in [OpType::Chamfer2D, OpType::Deburr] {
        let why = refusal(ty, 0.02, true, CoarseCause::General).unwrap_or_else(|| panic!("{ty:?} stays refused"));
        assert!(why.contains("this kind of operation cannot be verified against it"), "{why}");
        assert!(why.contains("within 0.020 mm"), "{why}");
        assert!(why.contains("export the file again with a tighter tolerance"), "{why}");
        // The target is the importer's own cap, not a guess.
        assert!(why.contains("a chord of 0.005 mm or less"), "{why}");
        assert!((camcraft_app::geometry::import::step::CHORD_CAP - 0.005).abs() < 1e-12);
        // The budget is no lever here: it is named only to say so.
        assert!(why.contains("a larger STEP facet budget does not raise"), "{why}");
        assert!(!why.contains("re-import with a larger STEP facet budget"), "{why}");
    }
}

#[test]
fn a_chamfer_on_a_budget_model_keeps_both_levers() {
    let why = refusal(OpType::Chamfer2D, 0.02, false, CoarseCause::General).expect("stays refused");
    assert!(why.contains("re-import with a larger STEP facet budget, or export the file again with a tighter tolerance"), "{why}");
}

#[test]
fn the_model_note_gives_the_same_advice_as_the_refusal() {
    let world = new_world();
    let tol = model_fidelity::facts_with_reason(&world, 0.02, true, CoarseCause::General)["note"].as_str().expect("note").to_owned();
    assert!(tol.contains("a chord of 0.005 mm or less") && !tol.contains("Re-import with a larger"), "{tol}");
    let budget = model_fidelity::facts_with_reason(&world, 0.02, false, CoarseCause::General)["note"].as_str().expect("note").to_owned();
    assert!(budget.contains("Re-import with a larger STEP facet budget"), "{budget}");
}

#[test]
fn the_other_causes_keep_their_own_advice_on_a_file_tolerance_model() {
    let why = refusal(OpType::Chamfer2D, 0.02, true, CoarseCause::EvalCap).expect("stays refused");
    assert!(why.contains("evaluation cap") && !why.contains("facet budget"), "{why}");
    let why = refusal(OpType::Chamfer2D, 0.02, true, CoarseCause::Unmeasured).expect("stays refused");
    assert!(why.contains("could not be measured") && !why.contains("facet budget"), "{why}");
}
