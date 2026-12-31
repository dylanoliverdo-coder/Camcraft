//! #2223: the Fanuc golden `golden/nc/contour_control_comp.nc` (G41 D01) expanded by
//! camcraft-gcode to the cutter centre removes the same dexel stock as the centre path
//! that CamCraft itself generated for that op (the moves that carry no compensation).
//!
//! Fixture: the control-comp fixture of `tests/control_comp.rs` - a 10 x 10 x 5 part box
//! at the origin, a 6 mm end mill (r = 3), one climb Contour in control mode with a 6 mm
//! perpendicular lead. The dexel block is 40 x 40 mm around the part, top at Z 5.

use camcraft_app::cl::Move;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{simulate, Dexel, SimOp};
use camcraft_gcode::{parse_with, CutterRadii, ParseOptions};

const TOOL: &str = "EM-0600-4FL";
const RADIUS: f64 = 3.0;
/// The last line of the second level (`G00 Z10.` after the second G40): the G28 homing
/// blocks after it go to a machine position this fixture does not state.
const LAST_CUT_LINE: usize = 32;

fn control_contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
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
        links: Links { approach: Approach { compensation: Compensation::Control, ..Approach::DEFAULT }, ..Links::PLANAR },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// The centre moves CamCraft generated for the control-comp fixture.
fn generated_centre_path() -> Vec<Move> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, super::catalog_tool(TOOL)).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let op = CreateOperation::new(&world, "Contour1", TOOL, SrcRef::Entity("part".into()), control_contour());
    h.execute(&world, op.expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    let e = model::find_by_name(&world, "Contour1").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("cache");
    assert_eq!(cache.path.comps.len(), 2, "the fixture has two compensated levels");
    cache.path.moves.clone()
}

/// The golden program expanded to the cutter centre, up to [`LAST_CUT_LINE`].
fn expanded_golden() -> Vec<Move> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/nc/contour_control_comp.nc");
    let text = std::fs::read_to_string(path).expect("the golden");
    let mut opts = ParseOptions {
        cutter_radii: CutterRadii { d_registers: vec![(1, RADIUS)], tool_radii: Vec::new() },
        ..Default::default()
    };
    // The program starts on the clearance plane over the origin.
    opts.dialect.initial_position = Point3::new(0.0, 0.0, 10.0);
    opts.references = camcraft_gcode::ReferencePositions::zero();
    let parsed = parse_with(&text, &opts).expect("the golden parses under G41");
    let mut out = Vec::new();
    for s in &parsed.sections {
        for (m, line) in s.toolpath.moves.iter().zip(&s.move_lines) {
            if *line <= LAST_CUT_LINE {
                out.push(*m);
            }
        }
    }
    out
}

fn cut(moves: &[Move]) -> Dexel {
    let mut dex = Dexel::block(-15.0, -15.0, 25.0, 25.0, 5.0, 0.2).expect("dexel block");
    let op = SimOp { moves, radius: RADIUS, ball: false, cone: None, corner: None };
    simulate(&mut dex, &[op]).expect("simulates");
    dex
}

#[test]
fn the_expanded_g41_golden_removes_the_stock_of_the_generated_centre_path() {
    let generated = cut(&generated_centre_path());
    let expanded = cut(&expanded_golden());
    let cells = generated.nx * generated.ny;
    assert_eq!((expanded.nx, expanded.ny), (generated.nx, generated.ny));
    let mut differ = Vec::new();
    let mut cut_cells = 0;
    for k in 0..cells {
        let (a, b) = (generated.top_at(k), expanded.top_at(k));
        if a < 5.0 - 1e-9 {
            cut_cells += 1;
        }
        if (a - b).abs() > 1e-6 {
            differ.push((generated.center(k % generated.nx, k / generated.nx), a, b));
        }
    }
    assert!(cut_cells > 100, "the generated path cuts the block: {cut_cells} cells");
    assert!(differ.is_empty(), "{} of {cells} cells differ, first: {:?}", differ.len(), differ.first());
}
