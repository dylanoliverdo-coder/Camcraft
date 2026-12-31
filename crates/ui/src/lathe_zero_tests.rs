//! A lathe setup proposes its work zero on the part's axis, and places
//! nothing by itself. Provenance: our own tests over our own sample part.
//! Gate map: covers ui::lathe_zero.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, Triangle, cylinder};
use camcraft_app::{model, operation, setup};

use super::*;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.settle();
}

fn turned_part() -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::NewDocument);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/spline_revolved.step");
    run(&mut state, CommandKind::ImportFile(file));
    state
}

#[test]
fn a_lathe_proposes_the_front_face_on_the_axis_and_places_it_on_the_click_only() {
    let mut state = turned_part();
    let ctx = Some("Setup1");
    assert!(proposal(&state, ctx).is_none(), "no machine yet: {}", *state.status);
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state.follow_with_proposed_stock();
    let p = proposal(&state, ctx).unwrap_or_else(|| panic!("no proposal: {}", *state.status));
    assert!(setup::wcs_entity(&state.world, ctx).is_none(), "a proposal places nothing");
    let part = camcraft_app::stock_fit::part_bounds(&state.world, ctx).expect("the part");
    assert!((p.x - 0.5 * (part.min.x + part.max.x)).abs() < 0.01 && (p.y - 0.5 * (part.min.y + part.max.y)).abs() < 0.01, "on the axis: {p:?}");
    assert!((p.z - part.max.z).abs() < 1e-3, "at the front face: {p:?}");

    let steps = state.history.done_len();
    place(&mut state, p);
    state.settle();
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    let e = setup::wcs_entity(&state.world, ctx).expect("placed");
    let at = model::transform_of(&state.world, &e).expect("a place").pos;
    // This part reads as no revolve: its bar is what turns.
    let b = camcraft_app::stock_fit::part_bounds(&state.world, ctx).expect("the part");
    assert!((at.x - 0.5 * (b.min.x + b.max.x)).abs() < 1e-3, "{at:?}");
    assert!(proposal(&state, ctx).is_none(), "a placed zero needs no proposal");
    assert_eq!(placed_words(&state, ctx), Some("spindle axis, front face"), "the page says where it stands");
    // A zero moved off the axis is no longer that place, and the page does not say so.
    run(&mut state, CommandKind::SetWcs { pos: [at.x + 5.0, at.y, at.z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert_eq!(placed_words(&state, ctx), None, "5 mm off the axis");
    run(&mut state, CommandKind::SetWcs { pos: [at.x + 0.0008, at.y, at.z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert_eq!(placed_words(&state, ctx), None, "0.0008 mm is over the 0.0005 mm of the turning law");
}

/// A turned part that stands off the model origin: the turning kinds take the
/// proposed zero, and refuse the model origin.
#[test]
fn the_proposed_zero_passes_the_spindle_law() {
    let mut state = State::new();
    run(&mut state, CommandKind::NewDocument);
    let mut mesh = cylinder(30.0, 40.0, 72);
    let off = |p: Point3| Point3::new(p.x + 30.0, p.y, p.z);
    mesh.facets = mesh.facets.iter().map(|t| Triangle { a: off(t.a), b: off(t.b), c: off(t.c) }).collect();
    state.history.execute(&state.world, ImportModel::from_mesh("bar", mesh));
    state.doc_version += 1;
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    let p = proposal(&state, Some("Setup1")).expect("a proposal");
    assert!((p.x - 30.0).abs() < 1e-3 && p.y.abs() < 1e-3, "{p:?}");
    let (_, body) = model::model_entities(&state.world).into_iter().next().expect("the part");
    let facets = model::world_facets(&state.world, &body).expect("facets");
    let worst = |at: [f64; 3]| operation::spindle_reading(&facets, at).expect("an axis").worst();
    assert!(worst([p.x, p.y, p.z]) <= operation::SPINDLE_TOL && worst([0.0; 3]) > 1.0);
}

#[test]
fn a_mill_proposes_no_spindle_zero() {
    let mut state = turned_part();
    run(&mut state, CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    assert!(proposal(&state, Some("Setup1")).is_none());
}

fn turned_bar(state: &mut State, at: f64) {
    let mut mesh = cylinder(30.0, 40.0, 72);
    let off = |p: Point3| Point3::new(p.x + at, p.y, p.z);
    mesh.facets = mesh.facets.iter().map(|t| Triangle { a: off(t.a), b: off(t.b), c: off(t.c) }).collect();
    state.history.execute(&state.world, ImportModel::from_mesh("bar", mesh));
    state.doc_version += 1;
}

fn lathe_with_bar(at: f64) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::NewDocument);
    turned_bar(&mut state, at);
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state
}

fn truth(state: &State, ctx: Option<&str>) -> Option<Point3> {
    camcraft_app::operation::spindle_zero(&state.world, ctx)
}

/// The answer is kept for the version of the document: a part that moved by
/// a command has its own answer.
#[test]
fn the_proposal_follows_a_part_that_moves() {
    let mut state = lathe_with_bar(30.0);
    let first = proposal(&state, Some("Setup1")).expect("a proposal");
    let moved = CommandKind::MoveModel { name: "bar".into(), pos: [10.0, 0.0, 5.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 };
    run(&mut state, moved);
    let now = proposal(&state, Some("Setup1")).expect("a proposal");
    assert_eq!(Some(now), truth(&state, Some("Setup1")), "the answer of the new document");
    assert!((now.x - first.x).abs() > 1.0 || (now.z - first.z).abs() > 1.0, "the part moved: {first:?} then {now:?}");
}

/// Two setups at one version: each has the answer of its own machine.
#[test]
fn each_setup_has_its_own_answer() {
    let mut state = lathe_with_bar(30.0);
    run(&mut state, CommandKind::AddSetup { carry: false });
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    run(&mut state, CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    let version = state.doc_version;
    assert!(truth(&state, Some("Setup1")).is_some() && truth(&state, Some("Setup2")).is_none(), "setup 2 is a mill");
    for _ in 0..2 {
        assert!(proposal(&state, Some("Setup1")).is_some(), "the lathe setup");
        assert!(proposal(&state, Some("Setup2")).is_none(), "the mill setup");
    }
    assert_eq!(state.doc_version, version, "no command in between");
}

/// Two documents at one version number: the answer of one is not the other's,
/// and an answer that said "none" does not outlive the change that gives one.
#[test]
fn each_document_has_its_own_answer_and_none_does_not_stay() {
    let mut state = State::new();
    run(&mut state, CommandKind::NewDocument);
    turned_bar(&mut state, 30.0);
    run(&mut state, CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    assert!(proposal(&state, Some("Setup1")).is_none(), "a mill: the answer is none");
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    let a = proposal(&state, Some("Setup1")).expect("the lathe has a proposal now");
    let (first, version) = (state.document_id(), state.doc_version);
    state.new_document();
    turned_bar(&mut state, -20.0);
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state.doc_version = version;
    let b = proposal(&state, Some("Setup1")).expect("a proposal");
    assert_eq!(Some(b), truth(&state, Some("Setup1")));
    assert!((a.x - b.x).abs() > 10.0, "two parts: {a:?} and {b:?}");
    assert!(state.activate_document(first));
    state.doc_version = version;
    assert_eq!(proposal(&state, Some("Setup1")), Some(a), "back in the first document");
}
