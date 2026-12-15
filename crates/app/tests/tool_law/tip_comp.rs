//! #3372: control cutter compensation with a tip-formed tool - a chamfer
//! mill with a flat or ball tip, or a form mill - is refused by name
//! before the post. The control applies one radius from its table, and
//! that radius is not the one that cuts the contour. Wear compensation
//! has no such refusal (it meets only the tool's own doors).
//!
//! Provenance: our own fixture (control_comp.rs's box and contour).
//!
//! Gate map (#3372): covers app::operation::tool_gate (the control
//! compensation refusal), tools::tip_post, app::posting (the post gate).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::ToolDef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{TaperTip, Tool, catalog};

const EM: &str = "EM-0600-4FL";

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).unwrap_or_else(|| panic!("catalog {name}"))
}

fn contour(comp: Compensation) -> OpParams {
    OpParams::Contour {
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Perpendicular { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { approach: Approach { compensation: comp, ..Approach::DEFAULT }, ..Links::PLANAR },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

/// A generated contour of the 10 x 10 x 5 box with the 6 mm end mill,
/// whose tool is then edited in the document into `tool` (as a loaded
/// file or an edit after the operation exists would leave it).
fn world_cut_with(comp: Compensation, tool: Tool) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, AddTool::new(&world, EM, catalog_tool(EM)).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let op = CreateOperation::new(&world, "Contour1", EM, SrcRef::Entity("part".into()), contour(comp));
    h.execute(&world, op.expect("create contour"));
    h.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    let op = model::find_by_name(&world, "Contour1").expect("op");
    assert!(model::toolpath_of(&world, &op).is_some_and(|c| !c.path.moves.is_empty()), "{comp:?}: generated");
    let e = model::find_by_name(&world, EM).expect("tool entity");
    e.entity_view(&world).set(ToolDef { tool, number: None });
    world
}

fn post_err(world: &World, tag: &str) -> String {
    let mut path = std::env::temp_dir();
    path.push(format!("camcraft_tip_comp_{tag}_{}.nc", std::process::id()));
    let fanuc = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/fanuc.cps"),
    )
    .expect("post script");
    let err = posting::post_script(world, &path, &fanuc).expect_err("the gate blocks");
    assert!(!path.exists(), "{tag}: a blocked post writes nothing");
    err
}

fn tipped() -> [(&'static str, Tool); 3] {
    let sharp = catalog_tool("CM-0600-90");
    [
        ("flat tip", Tool { tip_form: TaperTip::Flat, tip_diameter: 1.0, ..sharp.clone() }),
        ("ball tip", Tool { tip_form: TaperTip::Ball, corner_r: 0.5, ..sharp }),
        ("is a form mill", catalog_tool("FM-RO-R6")),
    ]
}

#[test]
fn control_compensation_with_a_tip_formed_tool_is_refused_by_name_before_the_post() {
    for (what, tool) in tipped() {
        let world = world_cut_with(Compensation::Control, tool);
        let err = post_err(&world, "control");
        assert!(err.contains(&format!("Contour1's tool '{EM}'")) && err.contains(what), "{what}: {err}");
        assert!(err.contains("control cutter compensation applies one radius from the tool table"), "{what}: {err}");
        assert!(err.contains("fix the tool before posting"), "{what}: {err}");
    }
}

#[test]
fn wear_compensation_meets_no_compensation_refusal() {
    for (what, tool) in tipped() {
        let world = world_cut_with(Compensation::Wear, tool);
        let err = post_err(&world, "wear");
        // Still refused - a 2D Contour cuts with a flat mill - but never
        // for the compensation.
        assert!(!err.contains("cutter compensation"), "{what}: {err}");
        assert!(err.contains(&format!("Contour1's tool '{EM}'")), "{what}: {err}");
    }
}
