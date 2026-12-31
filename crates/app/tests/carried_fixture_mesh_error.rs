//! #8432/#8467: the recorded mesh error of a carried fixture's mesh
//! chooses its judge - the real faces at or below the limit, the box
//! above it - and the refusal then says what was judged and what helps.
//! These tests run on the flipped hat world with a soft-jaw nest; the
//! source-only stock world lives in `carried_fixture_mesh_open_stock`
//! and the warning's channels in `carried_fixture_mesh_judged_warning`.
//! Provenance: our own geometry and our own design (issues #8432,
//! #8467); no vendor text or asset copied.
//!
//! Gate map (#8432, #8467): covers app::fixture_carried
//! (carried_fixture_verdicts, carried_fixture_problems),
//! app::fixture_carried_mesh (mesh_penetration_within),
//! app::model_fidelity (set, set_with_reason, advice_with_tolerance,
//! CoarseCause), app::posting (verification_gate), app::commands
//! (AlignPartToSetup, TagFixture).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, SetStock, TagFixture,
};
use camcraft_app::fixture_carried::{
    FIXTURE_IN_CARRIED, carried_fixture_problems, carried_fixture_verdicts,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{CoarseCause, Location};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_fidelity};

const TOOL: &str = "EM-0600-4FL";

fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(4.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The hat, flipped: Setup2 is entered with the 50 x 50 section at
/// Z 0..6 and the 56 x 56 brim at Z 6..10, and faces the brim side.
fn flipped_hat() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(
                Point3::new(-25.0, -25.0, 0.0),
                Point3::new(25.0, 25.0, 10.0),
            ),
        ),
    );
    let at = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        ..Default::default()
    };
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 56.0,
                dy: 56.0,
                dz: 10.0,
            },
            at,
        )
        .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("materialize Setup1"),
    );
    let op = CreateOperation::new(
        &world,
        "Sides",
        TOOL,
        SrcRef::Entity("part".into()),
        contour(),
    )
    .expect("create");
    h.execute(&world, op);
    h.execute(
        &world,
        GenerateOperation::new(&world, "Sides").expect("generate"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"),
    );
    h.execute(
        &world,
        AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Brim", TOOL, SrcRef::Stock, face(10.0)).expect("create"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Brim").expect("generate"),
    );
    (world, h)
}

fn mesh_of(boxes: &[(Point3, Point3)]) -> Mesh {
    let tris: Vec<Triangle> = boxes
        .iter()
        .flat_map(|(a, b)| cube(*a, *b).facets.iter().copied().collect::<Vec<_>>())
        .collect();
    Mesh::from_facets(tris)
}

/// One-piece soft jaws (80 x 80, Z -10..5) with a square nest pocket
/// `half` from the centre each way and its floor at `floor`, plus any
/// `extra` blocks.
fn soft_jaws_mesh(half: f64, floor: f64, extra: &[(Point3, Point3)]) -> Mesh {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut boxes = vec![
        (p(-40.0, -40.0, -10.0), p(40.0, 40.0, floor)),
        (p(-40.0, -40.0, floor), p(-half, 40.0, 5.0)),
        (p(half, -40.0, floor), p(40.0, 40.0, 5.0)),
        (p(-half, -40.0, floor), p(half, -half, 5.0)),
        (p(-half, half, floor), p(half, 40.0, 5.0)),
    ];
    boxes.extend_from_slice(extra);
    mesh_of(&boxes)
}

fn add_jaws(world: &World, h: &mut History, m: Mesh) {
    h.execute(world, ImportModel::from_mesh("Soft jaws", m));
    h.execute(
        world,
        TagFixture::new(world, "Soft jaws", Some("Setup2")).expect("tag jaws"),
    );
}

fn soft_jaws(world: &World, h: &mut History, half: f64, floor: f64) {
    add_jaws(world, h, soft_jaws_mesh(half, floor, &[]));
}

fn refusals(world: &World) -> Vec<String> {
    let p = carried_fixture_problems(world);
    let gate: Vec<String> = posting::verification_gate(world)
        .into_iter()
        .filter(|l| l.contains(FIXTURE_IN_CARRIED))
        .collect();
    assert_eq!(gate, p, "the post gate reads the same clause");
    p
}

#[test]
fn a_known_mesh_error_within_the_limit_judges_the_real_faces_and_holds_the_correct_job() {
    // #8432: a fixture imported as one closed mesh with a known mesh error
    // (reduced fidelity) of not more than 0.1 mm is judged by its real faces,
    // not the box round it. A vise that holds the part correctly - the clear
    // nest - posts even with the recorded error: the box round the jaws no
    // longer fills the space between them.
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    assert!(
        refusals(&world).is_empty(),
        "at full fidelity the nest is held"
    );
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let r = refusals(&world);
    assert!(
        r.is_empty(),
        "the correct job posts with a known 0.1 mm error: {r:?}"
    );
}

/// The same nest with no recorded error: the mesh judges it, but no error
/// is recorded to name, so the post warns nothing (#8467: the warning
/// names the recorded error).
#[test]
fn the_full_fidelity_nest_warns_no_mesh_error() {
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let v = carried_fixture_verdicts(&world);
    assert!(
        v.problems.is_empty(),
        "the part sits in the nest: {:?}",
        v.problems
    );
    assert!(
        v.mesh_judged.is_empty(),
        "no recorded error names nothing: {:#?}",
        v.mesh_judged
    );
}

#[test]
fn a_nest_0_15_mm_into_the_stock_is_refused_past_the_mesh_error() {
    // #8432: the real-face judgement is no pass at any depth. The nest
    // floor stands 0.15 mm into the part's bottom face; the recorded
    // 0.1 mm error only chooses the judge, every verdict keeps 0.01 mm,
    // so this is refused even with the error.
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.15); // floor 0.15 into the part's bottom at Z 0
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let r = refusals(&world);
    assert!(
        r.len() == 1 && r[0].contains("fixture 'Soft jaws'") && r[0].contains("mm deep"),
        "{r:?}"
    );
}

#[test]
fn a_nest_3_mm_into_the_stock_is_refused() {
    // #8432: a deep bite is always refused, with or without a mesh error.
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 22.0, 0.0); // faces +-22: 3 mm into the +-25 section
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let r = refusals(&world);
    assert!(
        r.len() == 1 && r[0].contains("fixture 'Soft jaws'") && r[0].contains("mm deep"),
        "{r:?}"
    );
}

/// #8467's review: the refusal of a fixture whose recorded error is
/// past the limit says what was judged, the error to three decimals,
/// and the advice of its recorded cause (#4670, #6546): a face at the
/// refinement evaluation cap names the re-export, and the file's own
/// stated tolerance does not move that advice.
#[test]
fn the_box_refusal_names_the_recorded_cause_and_its_advice() {
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set_with_reason(&world, &e, Some(0.101), true, CoarseCause::EvalCap);
    let r = refusals(&world);
    assert!(
        r.len() == 1,
        "the clear nest is refused once the error is past the limit: {r:?}"
    );
    assert!(
        r[0].contains("the box was judged")
            && r[0].contains("0.101 mm")
            && r[0].contains("the real faces are judged with"),
        "the refusal names the judge and the error: {}",
        r[0]
    );
    assert!(
        r[0].contains("refinement evaluation cap")
            && r[0].contains("re-export the model or import an STL"),
        "the refusal carries the advice of the recorded cause: {}",
        r[0]
    );
}

/// #8467's review (m3-jay, point 3): a fixture with a recorded error
/// within the limit, on a stock with history, whose mesh `FixtureMesh::build`
/// refuses (an open mesh) keeps the box verdict, and the refusal names that
/// the box was judged - the text never falls back to empty by mistake.
#[test]
fn an_open_mesh_fixture_is_refused_naming_the_box() {
    let (world, mut h) = flipped_hat();
    let closed = soft_jaws_mesh(25.05, 0.15, &[]);
    let mut tris: Vec<Triangle> = closed.facets.to_vec();
    tris.pop(); // one facet short: open boundary edges, build refuses it
    add_jaws(&world, &mut h, Mesh::from_facets(tris));
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let r = refusals(&world);
    assert!(
        r.len() == 1 && r[0].contains("mm deep"),
        "the open-mesh nest is refused by the box: {r:?}"
    );
    assert!(
        r[0].contains("the box was judged"),
        "the refusal names what was judged: {}",
        r[0]
    );
}
