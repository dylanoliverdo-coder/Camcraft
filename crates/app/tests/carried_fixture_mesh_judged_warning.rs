//! #8467: the mesh-judged warning and its two channels. A fixture the
//! real faces judged with a recorded mesh error warns on the gate's
//! warning list and in the written post's warning channel, under the
//! one stable kind that both read (`fixture_carried::MESH_JUDGED_KIND`).
//! The verdicts themselves live in `carried_fixture_mesh_error` and
//! `carried_fixture_mesh_open_stock`. Provenance: our own design (issues
//! #8432, #8467); no vendor text or asset copied.
//!
//! Gate map (#8432, #8467): covers app::fixture_carried
//! (carried_fixture_verdicts, MESH_JUDGED_KIND),
//! app::fixture_carried_mesh (mesh_penetration_within),
//! app::model_fidelity (set), app::posting (verification_report,
//! post_setup_unwritten, PostWarningKind), app::commands
//! (AlignPartToSetup, TagFixture).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, MarkOperationReviewed, SetStock, TagFixture,
};
use camcraft_app::fixture_carried::{MESH_JUDGED_KIND, carried_fixture_verdicts};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_fidelity};

#[path = "common/moved_fixture.rs"]
mod moved_fixture;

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

/// #8467: the accepted post shows the warning the maintainer accepted -
/// it names the fixture and the recorded mesh error, and says real steel
/// can stand in the part by up to about that error. The gate report
/// carries the same line with its stable kind.
#[test]
fn the_accepted_mesh_judged_nest_warns_with_its_recorded_error() {
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let v = carried_fixture_verdicts(&world);
    assert!(
        v.problems.is_empty(),
        "the correct job posts: {:?}",
        v.problems
    );
    assert_eq!(
        v.mesh_judged.len(),
        1,
        "one warning for the one judged fixture: {:#?}",
        v.mesh_judged
    );
    let w = &v.mesh_judged[0];
    assert!(
        !w.op.is_empty(),
        "the warning names the first op of the setup: {}",
        w.op
    );
    assert!(w.text.contains("fixture 'Soft jaws'"), "{}", w.text);
    assert!(
        w.text.contains("0.100 mm"),
        "the warning names the recorded error: {}",
        w.text
    );
    assert!(
        w.text
            .contains("real steel can stand in the part by up to about that error"),
        "{}",
        w.text
    );
    // The gate report carries the same line, with the stable kind.
    let report = posting::verification_report(&world);
    assert!(
        report.mesh_judged.len() == 1 && report.mesh_judged[0].text == w.text,
        "the gate report reads the same verdict: {:#?}",
        report.mesh_judged
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|g| g.kind == MESH_JUDGED_KIND && g.message == w.text && g.op == w.op),
        "the gate warns with its stable kind: {:#?}",
        report.warnings
    );
}

/// #8467's end-to-end pin: the accepted post itself carries the
/// mesh-judged warning - through the written post's warning channel,
/// under the one stable kind that the gate report reads too (#8467's
/// review: the two channels must not drift apart).
#[test]
fn the_post_carries_the_mesh_judged_warning_with_its_stable_kind() {
    let (world, mut h) = flipped_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    // Setup2 is flipped, and the jaws have a share of the block. So their tag moves a
    // body that Brim can cut, and the user checks its places first (#8877).
    // The jaws also stand in the raw block that Sides cuts in Setup1 (#10060).
    h.execute(&world, MarkOperationReviewed::new(&world, "Sides").expect("review of the tag"));
    moved_fixture::confirm(&world, &mut h, "Brim");
    let posted =
        posting::post_setup_unwritten(&world).expect("the accepted post posts with its warning");
    let i = posted
        .warnings
        .iter()
        .position(|w| w.contains("judged by its real faces"))
        .unwrap_or_else(|| {
            panic!(
                "the post carries the mesh-judged warning: {:?}",
                posted.warnings
            )
        });
    assert!(
        posted.warnings[i].contains("fixture 'Soft jaws'")
            && posted.warnings[i].contains("0.100 mm"),
        "{}",
        posted.warnings[i]
    );
    assert_eq!(
        posted.warning_kind(i),
        Some(PostWarningKind::FixtureMeshError),
        "the warning keeps its kind in the post"
    );
    // The gate report and the post read the one stable kind name.
    assert_eq!(
        PostWarningKind::FixtureMeshError.name(),
        MESH_JUDGED_KIND,
        "one name for both channels"
    );
    let report = posting::verification_report(&world);
    let gate_kind = report
        .warnings
        .iter()
        .find(|g| g.message == posted.warnings[i])
        .map(|g| g.kind);
    assert_eq!(
        gate_kind,
        Some(MESH_JUDGED_KIND),
        "the gate warns the same line under the same kind: {:#?}",
        report.warnings
    );
}
