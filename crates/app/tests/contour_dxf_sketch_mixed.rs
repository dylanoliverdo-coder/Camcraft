//! #1864 review: 2D Contour on DXF sketches - a mixed closed and open pick
//! under Boundary edits is refused by name, and loops from separate sketches
//! keep their Auto side when only Reverse changes. #5653 review: the mixed
//! pick's tab note is read from what its closed chain cut.
//!
//! Gate map (M4.4): covers app::operation (contour_sketch, contour_sketch_pick,
//! generate, tab_stock), app::commands (EditOperationParams).
//! Provenance: our own fixtures over our own commands; DXF geometry uses
//! public Autodesk ASCII DXF group codes.

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, Command, CommandError, CreateOperation, DxfOptions, EditOperationParams,
    GenerateOperation, History, ImportDxf, SetStock,
};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::machining2d::Lead;
use camcraft_app::model;
use camcraft_app::operation::{
    self, AreaControls, ChainOverride, FeatureSel, GeoSel, Height, HeightReference, OpParams,
    OpType, SrcRef,
};
use camcraft_app::schema::Location;
use camcraft_app::sketch;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL"; // 4 mm endmill -> tool radius 2 mm

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-1864-mixed-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

const HEAD: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
const TAIL: &str = "0\nENDSEC\n0\nEOF\n";

/// The profile `mixed`, a closed R8 circle at (25, 55), and the profile `line`, the open line
/// (20, 10) -> (100, 10). In one drawing the line would take the Auto side of the circle (#9675).
fn mixed_dxfs() -> [(&'static str, String); 2] {
    [
        ("mixed.dxf", format!("{HEAD}0\nCIRCLE\n8\nholes\n10\n25\n20\n55\n40\n8\n{TAIL}")),
        ("line.dxf", format!("{HEAD}0\nLINE\n8\nopen\n10\n20\n20\n10\n11\n100\n21\n10\n{TAIL}")),
    ]
}

/// The pick of the circle (`holes`) or of the line (`open`).
fn mixed_pick(world: &World, layer: &str) -> GeoSel {
    let entity = if layer == "open" { "line" } else { "mixed" };
    GeoSel { entity: entity.into(), feature: FeatureSel::SketchChain(chain_on_layer(world, entity, layer)) }
}

/// Closed rectangle 0..120 x 0..80.
fn rect_dxf() -> String {
    format!(
        "{HEAD}0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n{TAIL}"
    )
}

/// Closed R10 circle at (60, 40): inside the rectangle when both sit on the stock.
fn ring_dxf() -> String {
    format!("{HEAD}0\nCIRCLE\n8\nring\n10\n60\n20\n40\n40\n10\n{TAIL}")
}

fn run(world: &World, history: &mut History, cmd: Result<impl Command + 'static, CommandError>, what: &str) {
    history.execute(world, cmd.unwrap_or_else(|e| panic!("{what}: {e}")));
}

fn sheet_world(tag: &str, dxfs: &[(&str, String)]) -> (PathBuf, World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "sheet stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    for (name, text) in dxfs {
        let path = write_dxf(&dir, name, text);
        run(&world, &mut history, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "import dxf");
    }
    (dir, world, history)
}

fn write_dxf(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write dxf");
    path
}

fn contour_params() -> OpParams {
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, lead, tolerance, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Height::of(HeightReference::TopOfStock, 5.0);
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -2.0);
        *stepdown = 2.0;
        *lead = Lead::None;
        *tolerance = 0.005;
    }
    params
}

fn only_chain(world: &World, sketch_name: &str) -> ChainId {
    let (_, sk) = sketch::find(world, sketch_name).unwrap_or_else(|| panic!("sketch '{sketch_name}'"));
    let ids: Vec<ChainId> = sk.data.chains().all().map(|c| c.id()).collect();
    assert_eq!(ids.len(), 1, "one chain in '{sketch_name}'");
    ids[0]
}

fn chain_on_layer(world: &World, sketch_name: &str, layer: &str) -> ChainId {
    let (_, sk) = sketch::find(world, sketch_name).unwrap_or_else(|| panic!("sketch '{sketch_name}'"));
    let on = sk.data.chains().by_layer(layer);
    assert_eq!(on.len(), 1, "one chain on layer '{layer}'");
    on[0].id()
}

/// The CL arc radii whose centre is near `(cx, cy)`.
fn arc_radii_at(world: &World, op: &str, cx: f64, cy: f64) -> Vec<f64> {
    let e = model::find_by_name(world, op).expect("op");
    let cache = model::toolpath_of(world, &e).expect("cached toolpath");
    cache
        .path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| m.arc.map(|a| (a, a.radius_sweep(m.from, m.to).0)))
        .filter(|(a, _)| (a.center.x - cx).abs() < 0.02 && (a.center.y - cy).abs() < 0.02)
        .map(|(_, r)| r)
        .collect()
}

#[test]
fn mixed_closed_and_open_sketch_pick_with_boundary_edits_is_refused_by_name() {
    let (_dir, world, mut history) = sheet_world("mixed", &mixed_dxfs());
    let picks = vec![mixed_pick(&world, "holes"), mixed_pick(&world, "open")];
    let params = contour_params();
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), params.clone()), "create");
    // Without Boundary edits the mix is legal: the circle and the line both cut.
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate without boundary edits");

    // A Boundary edit shapes the closed region only; the open line would ride
    // straight through what the edit keeps out. It must be refused by name.
    let area = AreaControls { offset: 1.0, ..AreaControls::default() };
    run(&world, &mut history, EditOperationParams::with_area(&world, "Cut", params, area), "boundary edit");
    let err = GenerateOperation::new(&world, "Cut")
        .err()
        .expect("a mixed closed + open sketch pick with Boundary edits must be refused");
    let msg = err.to_string();
    assert!(msg.contains("Boundary settings"), "{msg}");
    assert!(msg.contains("open sketch chain") && msg.contains("line"), "names the open chain: {msg}");
}

#[test]
fn nested_loops_from_separate_sketches_keep_their_side_when_only_reverse_changes() {
    let (_dir, world, mut history) =
        sheet_world("nested", &[("rect.dxf", rect_dxf()), ("ring.dxf", ring_dxf())]);
    let rect = only_chain(&world, "rect");
    let ring = only_chain(&world, "ring");
    let picks = vec![
        GeoSel { entity: "rect".into(), feature: FeatureSel::SketchChain(rect) },
        GeoSel { entity: "ring".into(), feature: FeatureSel::SketchChain(ring) },
    ];
    let params = contour_params();
    run(&world, &mut history, CreateOperation::new(&world, "Plain", TOOL, SrcRef::Selection(picks.clone()), params.clone()), "create plain");
    run(&world, &mut history, GenerateOperation::new(&world, "Plain"), "generate plain");

    let mut reversed = params;
    if let OpParams::Contour { chain_overrides, .. } = &mut reversed {
        *chain_overrides = vec![ChainOverride { entity: "ring".into(), chain: ring, side: None, reverse: true }];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Reversed", TOOL, SrcRef::Selection(picks), reversed), "create reversed");
    run(&world, &mut history, GenerateOperation::new(&world, "Reversed"), "generate reversed");

    // The ring is an outer loop in its own sketch: Auto cuts it Outside, at
    // R10 + 2 = 12, whatever its direction.
    for op in ["Plain", "Reversed"] {
        let radii = arc_radii_at(&world, op, 60.0, 40.0);
        assert!(!radii.is_empty(), "{op}: ring arcs present");
        assert!(radii.iter().all(|r| (r - 12.0).abs() < 0.02), "{op}: ring cut Outside at R12, got {radii:?}");
    }
}

/// The mixed pick (the circle, if `circle`, and the line), with four tabs 3 wide and 1.5 high, cut 1 mm under the
/// sheet's bottom: a path with tabs there says where their tops are (`tab_stock::note`). With `guard`, a box over
/// the circle and the D4 riding round it is "Do not touch" at 0.5: it blocks the circle at every level, and the
/// line at Y10 stays clear.
fn tabbed(tag: &str, circle: bool, guard: bool) -> camcraft_app::cl::Toolpath {
    let (dir, world, mut history) = sheet_world(tag, &mixed_dxfs());
    let chain = |layer| mixed_pick(&world, layer);
    let picks = if circle { vec![chain("holes"), chain("open")] } else { vec![chain("open")] };
    let mut params = contour_params();
    if let OpParams::Contour { bottom_z, tab_count, tab_width, tab_height, .. } = &mut params {
        *bottom_z = Height::of(HeightReference::TopOfStock, -11.0);
        (*tab_count, *tab_width, *tab_height) = (4, 3.0, 1.5);
    }
    let mut op = camcraft_app::schema::Operation {
        tool: TOOL.into(),
        src: SrcRef::Selection(picks),
        params,
        stamp: None,
        setup: None,
        area: AreaControls::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    if guard {
        use camcraft_app::geometry::{Point3, cube};
        let guard_box = cube(Point3::new(13.0, 43.0, -30.0), Point3::new(37.0, 67.0, 30.0));
        history.execute(&world, camcraft_app::commands::ImportModel::from_mesh("guard", guard_box));
        let g = model::find_by_name(&world, "guard").expect("guard");
        let face = |id| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(id) };
        let picks = model::features_of(&world, &g).expect("guard faces").faces.iter().map(|f| face(f.id)).collect();
        op.area.do_not_touch = operation::DoNotTouch { clearance: 0.5, picks };
    }
    let (t, _) = operation::generate(&world, &op, "Tabs").expect("the mixed pick generates");
    std::fs::remove_dir_all(dir).expect("remove fixture");
    t
}

/// The circle is skipped as blocked and only the line is cut: the path names no tab, and says that none is cut.
/// The line alone says the same, and the circle cut whole carries its tabs and says where their tops are.
#[test]
fn a_closed_chain_skipped_as_blocked_cuts_no_tab_and_the_path_says_so() {
    let says = |t: &camcraft_app::cl::Toolpath, what: &str| t.notes.iter().any(|n| n.contains(what));
    let skipped = tabbed("tabs-skipped", true, true);
    assert!(says(&skipped, "skipped closed sketch loops blocked on every level"), "{:?}", skipped.notes);
    assert!(skipped.moves.iter().any(|m| m.kind == MoveKind::Feed), "the line is cut");
    for (t, what) in [(&skipped, "circle skipped"), (&tabbed("tabs-line", false, false), "the line alone")] {
        assert!(!says(t, "each tab's top is at"), "{what}: {:?}", t.notes);
        assert!(t.notes.iter().any(|n| n.starts_with("tabs: none are cut") && n.contains("Tab count 4")), "{what}: {:?}", t.notes);
    }
    let cut = tabbed("tabs-cut", true, false);
    assert!(says(&cut, "each tab's top is at") && !says(&cut, "tabs: none are cut"), "{:?}", cut.notes);
}

/// #8648: the lift beside the tabbed levels is for the rapids of the closed loop.
/// The line has no tab: the tool goes back over it at the retract plane.
#[test]
fn the_rapids_of_an_open_chain_stay_where_a_closed_one_has_tabs() {
    let (_dir, world, mut history) = sheet_world("tab-lift", &mixed_dxfs());
    let sel = |layer: &str| mixed_pick(&world, layer);
    let mut params = contour_params();
    if let OpParams::Contour { retract_z, bottom_z, stepdown, tab_count, tab_width, tab_height, links, .. } = &mut params {
        (*retract_z, *bottom_z) = (Height::of(HeightReference::TopOfStock, 2.0), Height::of(HeightReference::TopOfStock, -9.0));
        (*stepdown, *tab_count, *tab_width, *tab_height) = (3.0, 2, 4.0, 9.0);
        links.level = camcraft_app::links::Link::Retract;
        links.approach.plunge_height = 5.0;
    }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(vec![sel("holes"), sel("open")]), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate");
    let e = model::find_by_name(&world, "Cut").expect("op");
    let path = model::toolpath_of(&world, &e).expect("path").path;
    let across = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6);
    let (line, ring): (Vec<&camcraft_app::cl::Move>, Vec<_>) = across.filter(|m| m.to.z < 19.0).partition(|m| m.from.y < 20.0 && m.to.y < 20.0);
    assert!(!line.is_empty() && line.iter().all(|m| m.to.z == 12.0), "back over the line: {line:?}");
    assert!(ring.iter().any(|m| m.to.z == 15.0), "the hops between the tall tabs rise: {ring:?}");
}
