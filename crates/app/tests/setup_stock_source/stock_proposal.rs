//! A proposed stock (`stock_proposal`, flow slice 6): it starts no cut until
//! a person states the stock, and no copy, undo or project file turns it into
//! a stated one.
//! Provenance: our own fixtures; no vendor material.
//! Gate map: covers app::stock_proposal, app::commands (SetStock, CreateSetup,
//! DeleteEntity, GenerateOperation), app::project (stock_proposed).

use super::*;
use camcraft_app::commands::{DeleteEntity, LoadMachine};
use camcraft_app::machine::Machine;
use camcraft_app::stock_proposal::{of_setup, problem, propose};
use camcraft_app::{model, setup};

fn part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    (world, h)
}

fn proposed() -> (World, History) {
    let (world, mut h) = part();
    h.execute(&world, propose(&world, 2.0).expect("a proposal"));
    (world, h)
}

fn stated(world: &World) -> SetStock {
    let e = setup::stock_entity(world, None).expect("a stock");
    let shape = model::stock_def_of(world, &e).expect("its shape");
    SetStock::new(world, shape, model::transform_of(world, &e).expect("its place")).expect("the same stock")
}

fn with_face(world: &World, h: &mut History, src: SrcRef) {
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    h.execute(world, AddTool::new(world, TOOL, em).expect("tool"));
    let face = CreateOperation::new(world, "Face1", TOOL, src, face(16.0)).expect("Face1");
    h.execute(world, face);
}

#[test]
fn a_proposal_is_a_block_around_the_part() {
    let (world, mut h) = proposed();
    let e = setup::stock_entity(&world, None).expect("a stock");
    assert_eq!(model::stock_def_of(&world, &e), Some(StockShape::Box { dx: 64.0, dy: 64.0, dz: 20.0 }));
    assert!(of_setup(&world, None));
    assert!(h.undo(&world));
    assert!(setup::stock_entity(&world, None).is_none(), "one step");
}

/// The setup had no stock before, and its operations did not generate. With
/// a proposal they do not either: the refusal says what to do, and is no
/// failure of the operation.
#[test]
fn no_operation_generates_from_a_proposal() {
    let (world, mut h) = proposed();
    with_face(&world, &mut h, SrcRef::Stock);
    let err = GenerateOperation::new(&world, "Face1").err().expect("refused");
    let why = problem(&world, None).expect("the reason");
    assert!(err.to_string().contains(&why), "{err}");
    let steps = h.done_len();
    assert!(!camcraft_app::commands::record_refusal(&world, &mut h, "Face1", &err, camcraft_app::commands::GenRead::Now));
    assert_eq!(h.done_len(), steps, "nothing is recorded on the operation");

    // The user accepts it as it is: one step, and undo asks again.
    let same = stated(&world);
    h.execute(&world, same);
    assert!(!of_setup(&world, None));
    GenerateOperation::new(&world, "Face1").expect("a stated stock generates");
    assert!(h.undo(&world));
    assert!(of_setup(&world, None), "undo gives the proposal back");
    assert!(GenerateOperation::new(&world, "Face1").is_err());
}

/// Nothing is proposed where it would change what a job has, or where a
/// block around the part is no answer.
#[test]
fn a_proposal_never_replaces_or_changes_a_job() {
    let empty = new_world();
    assert!(propose(&empty, 2.0).is_none(), "no part");
    let (world, mut h) = proposed();
    assert!(propose(&world, 2.0).is_none(), "the setup has a stock");
    let same = stated(&world);
    h.execute(&world, same);
    assert!(propose(&world, 2.0).is_none(), "also a stated one");

    let (world, mut h) = part();
    with_face(&world, &mut h, SrcRef::Entity("part".into()));
    assert!(propose(&world, 2.0).is_none(), "the job has an operation");

    let (world, mut h) = part();
    let sinker = Machine { model: "S".into(), kind: Some("sinker_edm".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "s.mch".into(), Some(sinker)).expect("sinker"));
    assert!(propose(&world, 2.0).is_none(), "no proposal for a machine kind without a rule");
    assert!(propose(&part().0, f64::NAN).is_none(), "a bad margin proposes nothing");
}

/// Provisional, 23 Dec: a lathe turns a bar, so its proposal is a round bar
/// about the part, never the block of a mill.
#[test]
fn a_lathe_is_proposed_a_round_bar() {
    let (world, mut h) = part();
    let lathe = Machine { model: "L".into(), kind: Some("lathe".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "l.mch".into(), Some(lathe)).expect("lathe"));
    h.execute(&world, propose(&world, 2.0).expect("a bar"));
    let e = setup::stock_entity(&world, None).expect("the stock");
    // 2 mm round it and in front, and 25 mm more at the chuck side (owner, 23 Dec).
    assert!(matches!(camcraft_app::model::stock_def_of(&world, &e), Some(camcraft_app::stock::StockShape::Cylinder { .. })));
    let (bar, part) = (camcraft_app::model::stock_world_aabb_for(&world, None).expect("bar"), camcraft_app::stock_fit::part_bounds(&world, None).expect("part"));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(bar.max.z - part.max.z, 2.0) && near(part.min.z - bar.min.z, 27.0), "{bar:?} about {part:?}");
    assert_eq!(camcraft_app::stock_fit::bar(&world, None), Some((2.0, 25.0)), "the Stock group reads both back");
    assert!(of_setup(&world, None), "nobody confirmed it");
}

/// The mark rides the copies of the stock and comes back with an undo.
#[test]
fn a_copy_or_an_undo_keeps_the_proposal() {
    let (world, mut h) = proposed();
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2 with the datum"));
    assert!(of_setup(&world, Some("Setup2")), "the copied stock is a proposal too");
    let stock = setup::stock_entity_name(&world, Some("Setup1"));
    h.execute(&world, DeleteEntity::new(&world, &stock).expect("delete"));
    assert!(h.undo(&world));
    assert!(of_setup(&world, Some("Setup1")));
}

/// A project keeps the mark, and its version makes an older build refuse the
/// file. The step ends with the proposal.
#[test]
fn a_project_keeps_the_proposal_and_steps_its_version() {
    let (world, mut h) = proposed();
    let text = project::save_text(&world).expect("text");
    let version = |t: &str| serde_json::from_str::<serde_json::Value>(t).expect("json")["version"].as_u64();
    assert_eq!(version(&text), Some(u64::from(project::PROPOSED_STOCK_PROJECT_VERSION)));
    let back = new_world();
    project::open_noted(&back, &text).expect("the project opens");
    assert!(of_setup(&back, None), "still a proposal");
    assert_eq!(project::save_text(&back).expect("text"), text);

    let same = stated(&world);
    h.execute(&world, same);
    let text = project::save_text(&world).expect("text");
    assert_eq!(version(&text), Some(u64::from(project::PROJECT_VERSION)));
    assert!(!text.contains("stock_proposed"));
}

/// A file can carry a path that was cut from a stated stock, and a proposal
/// mark on that stock (made by hand, or by another build). The program of it
/// is not posted: no path starts from a stock that nobody stated, also not one
/// that is already cached in the file.
#[test]
fn a_file_with_a_proposal_and_a_cached_path_does_not_post() {
    let (world, mut h) = proposed();
    let same = stated(&world);
    h.execute(&world, same);
    with_face(&world, &mut h, SrcRef::Stock);
    h.execute(&world, camcraft_app::commands::RegenerateProgram::new(&world));
    camcraft_app::posting::post_setup_unwritten(&world).expect("a stated stock posts");

    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("text")).expect("json");
    file["version"] = serde_json::json!(project::PROPOSED_STOCK_PROJECT_VERSION);
    let stock = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| !e["stock"].is_null()).expect("the stock");
    stock["stock_proposed"] = serde_json::json!(true);
    let back = new_world();
    project::open_noted(&back, &file.to_string()).expect("the project opens");
    assert!(of_setup(&back, None), "the mark is read");
    let why = camcraft_app::posting::post_setup_unwritten(&back).expect_err("a proposal holds the post");
    assert!(why.contains("only proposed"), "{why}");
}

/// Setup2 takes what Setup1 leaves: the stock that feeds it is the proposal of
/// Setup1, however far back the chain goes. It does not generate, its program
/// does not post, and stating the stock of Setup1 lets both go.
#[test]
fn a_setup_that_carries_a_proposal_does_not_generate_or_post() {
    use camcraft_app::operation::HeightReference;
    let (world, mut h) = proposed();
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, TOOL, em).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Op2"), None).expect("Op2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Op2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, CreateSetup::new(&world, Some("Op3"), None).expect("Op3"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Op3", AlignPreset::TurnZ90).expect("turn"));
    for setup_name in ["Op2", "Op3"] {
        assert!(camcraft_app::model::stock_world_aabb_for(&world, Some(setup_name)).is_none(), "{setup_name} has no stock of its own");
    }
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height { reference: HeightReference::TopOfStock, offset: 10.0 },
        cut_z: Height::fixed(10.0),
        top_z: Some(Height { reference: HeightReference::TopOfStock, offset: 0.0 }),
        stepdown: Some(1.0),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face3", TOOL, SrcRef::Stock, params).expect("Face3"));
    let err = GenerateOperation::new(&world, "Face3").err().expect("refused on the carried proposal");
    assert!(err.to_string().contains("only proposed") && err.to_string().contains("Setup1"), "{err}");
    assert!(!camcraft_app::stock_proposal::program_problems(&world).is_empty(), "the post is held");
    // The user states the stock of Setup1: the chain stands on a stated block.
    let e = setup::stock_entity(&world, Some("Setup1")).expect("the block of Setup1");
    let shape = model::stock_def_of(&world, &e).expect("its shape");
    h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let same = SetStock::new(&world, shape, model::transform_of(&world, &e).expect("its place")).expect("stated");
    h.execute(&world, same);
    GenerateOperation::new(&world, "Face3").expect("a stated stock generates down the chain");
    assert!(camcraft_app::stock_proposal::program_problems(&world).is_empty());
}

/// The same bounds with another radius: a part that is replaced by one with
/// the same box but a larger turned radius needs a larger bar.
#[test]
fn a_replaced_part_with_the_same_bounds_refits_the_bar() {
    use camcraft_app::geometry::cylinder;
    use camcraft_app::stock::StockShape;
    use camcraft_app::stock_proposal::{fitted, follow};
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let lathe = Machine { model: "L".into(), kind: Some("lathe".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "l.mch".into(), Some(lathe)).expect("lathe"));
    h.execute(&world, ImportModel::from_mesh("part", cylinder(40.0, 10.0, 8)));
    h.execute(&world, propose(&world, 2.0).expect("a bar"));
    let before = fitted(&world, None).expect("a fit");
    let box_before = camcraft_app::stock_fit::part_bounds(&world, None).expect("bounds");
    h.execute(&world, DeleteEntity::new(&world, "part").expect("delete"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    let box_after = camcraft_app::stock_fit::part_bounds(&world, None).expect("bounds");
    assert!(
        (0..3).all(|i| [box_before.min.x, box_before.min.y, box_before.min.z][i].abs() - [box_after.min.x, box_after.min.y, box_after.min.z][i].abs() < 1e-6)
            && (box_before.max.x - box_after.max.x).abs() < 1e-6
            && (box_before.max.y - box_after.max.y).abs() < 1e-6,
        "the same box: {box_before:?} and {box_after:?}"
    );
    assert!(follow(&world, None, &before), "the radius changed, the box did not");
    let e = setup::stock_entity(&world, None).expect("the stock");
    let Some(StockShape::Cylinder { diameter, .. }) = model::stock_def_of(&world, &e) else { panic!("a bar") };
    assert!(diameter >= 2.0 * 20.0 * 2f64.sqrt() + 4.0 - 1e-6, "the corners of the square are inside: {diameter}");
}

/// Regenerate all on a proposed stock asks the user; it writes no failure on
/// the operation, which would stay after the stock is accepted unchanged.
#[test]
fn regenerate_all_on_a_proposal_records_no_failure() {
    let (world, mut h) = proposed();
    with_face(&world, &mut h, SrcRef::Stock);
    let steps = h.done_len();
    h.execute(&world, camcraft_app::commands::RegenerateProgram::new(&world));
    let e = model::find_by_name(&world, "Face1").expect("Face1");
    assert!(camcraft_app::operation::failure_of(&world, &e).is_none(), "no failure is recorded");
    let _ = steps;
    let same = stated(&world);
    h.execute(&world, same);
    GenerateOperation::new(&world, "Face1").expect("the stated stock generates");
}
