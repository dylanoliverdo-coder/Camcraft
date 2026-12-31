//! #8432 audit on a stock without continuous history: the boundary scan
//! returns at once, so the column lines and the rectangles between them
//! are the whole defence, and a recorded mesh error keeps the box (the
//! mesh judge cannot see a wall between the column lines there). The
//! flipped-hat world lives in `carried_fixture_mesh_error`, the warning's
//! channels in `carried_fixture_mesh_judged_warning`. Provenance: our own
//! geometry and our own design (issues #8432, #8467); no vendor text or
//! asset copied.
//!
//! Gate map (#8432, #8467): covers app::fixture_carried
//! (carried_fixture_problems), app::fixture_carried_mesh
//! (mesh_penetration_within), app::model_fidelity (set, UNKNOWN_MM),
//! app::posting (verification_gate), app::stock_sim (incoming_body),
//! app::commands (AlignPartToSetup, SetStockSourceOnly, TagFixture).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, SetStock, SetStockSourceOnly, TagFixture,
};
use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED, carried_fixture_problems};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::incoming_body;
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

/// The hat again, but the stock is a model: a 56 x 56 x 10 cube one side
/// facet short, marked source-only. Without continuous stock history the
/// boundary scan returns at once, so the column lines and the rectangles
/// between them are the whole defence (#8432 audit).
fn open_stock_hat() -> (World, History) {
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
    let mut blank = cube(
        Point3::new(-28.0, -28.0, 0.0),
        Point3::new(28.0, 28.0, 10.0),
    );
    let mut facets: Vec<Triangle> = blank.facets.iter().copied().collect();
    facets.pop(); // one side facet short: an open mesh, no continuous history
    blank.facets = facets.into();
    h.execute(&world, ImportModel::from_mesh("blank", blank));
    let at = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        ..Default::default()
    };
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel {
                source: "blank".into(),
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
    h.execute(
        &world,
        SetStockSourceOnly::new(&world, true).expect("source only"),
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

/// The middle between four column centres of Setup2's carried grid,
/// near `(x, y)`: as far from every column line as the grid allows.
fn between_columns(world: &World, x: f64, y: f64) -> (f64, f64) {
    let body = incoming_body(world, "Setup2").expect("carried");
    let d = &body.dex;
    let ix = ((x - d.x0) / d.cell).floor().clamp(0.0, (d.nx - 2) as f64) as usize;
    let iy = ((y - d.y0) / d.cell).floor().clamp(0.0, (d.ny - 2) as f64) as usize;
    let c = d.center(ix, iy);
    (c.x + d.cell * 0.5, c.y + d.cell * 0.5)
}

fn refusals(world: &World) -> Vec<String> {
    let p = carried_fixture_problems(world);
    let gate: Vec<String> = posting::verification_gate(world)
        .into_iter()
        .filter(|l| l.contains(FIXTURE_IN_CARRIED) || l.contains(FIXTURE_HOLD_NOT_JUDGED))
        .collect();
    assert_eq!(gate, p, "the post gate reads the same clause");
    p
}

/// #8432 audit, the BLOCKER of its first review: a lip on a column's
/// line, 0.21 mm wide (the widest the widened sideways allowance let
/// slip: the side lines stood at +-0.11 with the 0.1 mm error). The
/// judge keeps the standard tolerance at every recorded error, so with
/// no error the lip is refused at its depth on the column line. On this
/// source-only stock a recorded error keeps the box (#8467's review:
/// the mesh judge cannot see a wall between the column lines there),
/// so 0.1 mm refuses at the box's 5.00 mm as 0.11 mm does - the rows
/// of the second review's table.
#[test]
fn a_lip_on_a_column_line_is_refused_whatever_the_recorded_mesh_error() {
    for (error, depth) in [
        (None, "4.00 mm deep"),
        (Some(0.1), "5.00 mm deep"),
        (Some(0.11), "5.00 mm deep"),
    ] {
        let (world, mut h) = open_stock_hat();
        let body = incoming_body(&world, "Setup2").expect("carried");
        let (x, _) = between_columns(&world, 10.0, 0.0);
        let x = x + body.dex.cell * 0.5; // the next column's centre: a column line
        let lip = (
            Point3::new(x - 0.105, -24.0, 0.0),
            Point3::new(x + 0.105, 24.0, 4.0),
        );
        add_jaws(&world, &mut h, soft_jaws_mesh(25.05, 0.0, &[lip]));
        if error.is_some() {
            let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
            model_fidelity::set(&world, &e, error);
        }
        let r = refusals(&world);
        assert!(
            r.len() == 1 && r[0].contains("fixture 'Soft jaws'") && r[0].contains(depth),
            "recorded error {error:?}: {r:?}"
        );
    }
}

/// The other half of the audit, after the port into main's gate.rs
/// (the ORDER of 2026-12-25: keep every refusal of main and every
/// refusal of the PR; where both speak, the stricter one wins). On this
/// source-only stock a recorded error keeps the box (the mesh judge
/// cannot see a wall between the column lines there), so the box
/// refuses the clear nest with the 0.1 mm error, with 0.11 mm and with
/// an unknown one; each refusal names what was judged (#8432: "the
/// refusal says what was judged and what helps"). With no recorded
/// error the mesh acquits the nest, but main's open-stock law (#8503)
/// holds the post: the stricter of the two speaks, and the no-error
/// column of the second review's table is closed by the port.
#[test]
fn the_clear_nest_on_open_stock_is_held_by_the_open_stock_law_and_by_the_box() {
    let (world, mut h) = open_stock_hat();
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains(FIXTURE_HOLD_NOT_JUDGED)
            && r[0].contains("the post is held"),
        "main's open-stock law holds the clear nest with no recorded error: {r:?}"
    );
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains("5.00 mm deep")
            && r[0].contains("the box was judged"),
        "the recorded error keeps the box on stock without history: {r:?}"
    );
    model_fidelity::set(&world, &e, Some(0.11));
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains("5.00 mm deep")
            && r[0].contains("the box was judged"),
        "above the limit the box refuses and names the error: {r:?}"
    );
    model_fidelity::set(&world, &e, Some(model_fidelity::UNKNOWN_MM));
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains("the box was judged")
            && r[0].contains("nobody knows"),
        "an unknown error keeps the box and says so: {r:?}"
    );
}

/// #8467's BLOCKER pin (the second review of 08e783992b), after the
/// port into main's gate.rs: a side wall that stands in the part by
/// 0.05 to 0.175 mm, on no column's line, on source-only stock. The
/// mesh judge cannot see it there - the boundary scan returns at once -
/// so the recorded error keeps the box and the wall is refused at the
/// box's depth. With no recorded error the wall no longer posts:
/// main's open-stock law (#8503) holds the post where the degenerate
/// scan sees nothing, and the stricter of the two speaks (the ORDER
/// of 2026-12-25).
#[test]
fn a_side_wall_in_the_part_on_open_stock_is_refused_with_or_without_a_recorded_error() {
    for (bite, error) in [
        (0.05, None),
        (0.10, None),
        (0.15, None),
        (0.175, None),
        (0.05, Some(0.1)),
        (0.10, Some(0.1)),
        (0.15, Some(0.1)),
        (0.175, Some(0.1)),
    ] {
        let (world, mut h) = open_stock_hat();
        soft_jaws(&world, &mut h, 25.0 - bite, 0.0); // the nest walls stand `bite` into the section's sides
        if let Some(err) = error {
            let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
            model_fidelity::set(&world, &e, Some(err));
        }
        let r = refusals(&world);
        let (marker, judged) = match error {
            Some(_) => ("5.00 mm deep", "the box was judged"),
            None => (FIXTURE_HOLD_NOT_JUDGED, "the post is held"),
        };
        assert!(
            r.len() == 1
                && r[0].contains("fixture 'Soft jaws'")
                && r[0].contains(marker)
                && r[0].contains(judged),
            "a wall {bite} mm in the part, recorded error {error:?}: {r:?}"
        );
    }
}
