//! #4735 through the operation layer: a 2D Chamfer on an open edge run
//! that ends at a wall is refused by name at generation. Before, the run
//! generated with no finding, the tool body cut the wall, and only the
//! program gate saw the gouge.
//!
//! Gate map (#4735): covers app::operation (generate, the chamfer dispatch),
//! motion::machining2d (chamfer_open, chamfer_body).
//!
//! Provenance: our own fixture (a stepped block, common::solid_part); no
//! vendor material consulted.

use super::area_support::*;
use super::common::solid_part::{cap, rect, walls};
use camcraft_app::geometry::Mesh;

/// The 6 mm, 90-degree chamfer mill: 3 mm of body radius.
const CONE: &str = "CM-0600-90";

/// A block 40 x 30: a shelf at Z10 over X0..20, a higher part to Z12
/// over X20..40. The riser at X20 is the wall the front shelf edge
/// (Y0, Z10) runs into. The wall is 2 mm high, inside the cone's own
/// height, so no shank or holder law reads this fixture. Every edge is
/// shared by two facets.
fn stepped() -> Mesh {
    let mut f = Vec::new();
    let lower = [(0.0, 0.0), (20.0, 0.0), (40.0, 0.0), (40.0, 30.0), (20.0, 30.0), (0.0, 30.0)];
    walls(&lower, 0.0, 10.0, true, &mut f);
    walls(&rect(20.0, 0.0, 40.0, 30.0), 10.0, 12.0, true, &mut f);
    cap(&rect(0.0, 0.0, 20.0, 30.0), None, 0.0, false, &mut f);
    cap(&rect(20.0, 0.0, 40.0, 30.0), None, 0.0, false, &mut f);
    cap(&rect(0.0, 0.0, 20.0, 30.0), None, 10.0, true, &mut f);
    cap(&rect(20.0, 0.0, 40.0, 30.0), None, 12.0, true, &mut f);
    Mesh::from_facets(f)
}

/// A shelf with a 2 mm riser parallel to its front edge, `gap` mm behind it.
fn parallel_riser(gap: f64) -> Mesh {
    let mut f = Vec::new();
    let lower = [(0.0, 0.0), (40.0, 0.0), (40.0, gap), (40.0, 30.0), (0.0, 30.0), (0.0, gap)];
    walls(&lower, 0.0, 10.0, true, &mut f);
    walls(&rect(0.0, gap, 40.0, 30.0), 10.0, 12.0, true, &mut f);
    cap(&rect(0.0, 0.0, 40.0, gap), None, 0.0, false, &mut f);
    cap(&rect(0.0, gap, 40.0, 30.0), None, 0.0, false, &mut f);
    cap(&rect(0.0, 0.0, 40.0, gap), None, 10.0, true, &mut f);
    cap(&rect(0.0, gap, 40.0, 30.0), None, 12.0, true, &mut f);
    Mesh::from_facets(f)
}

fn world() -> World {
    world_with_mesh(stepped())
}

fn world_with_mesh(mesh: Mesh) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::FromModel { source: "part".into() }, Default::default()).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(name, _)| *name == CONE).map(|(_, tool)| tool).expect("catalog cone");
    h.execute(&world, AddTool::new(&world, CONE, tool).expect("tool"));
    world
}

fn params() -> OpParams {
    OpParams::Chamfer2D {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(10.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    }
}

/// The path and its warnings as text, or the refusal.
fn chamfer(w: &World, edge: FeatureSel) -> Result<(Toolpath, Vec<String>), String> {
    let mut o = op(sel("part", edge), params(), AreaControls::default());
    o.tool = CONE.into();
    operation::generate(w, &o, "")
        .map(|(path, warnings)| (path, warnings.iter().map(|x| format!("{x:?}")).collect()))
        .map_err(|e| e.to_string())
}

#[test]
fn an_open_chamfer_run_that_ends_at_a_wall_refuses_by_name() {
    let w = world();
    // The front shelf edge: open at X0, and it ends at the riser at X20.
    let front = rim_edge(&w, |q| q[1].abs() < 1e-9 && q[0] < 20.0 + 1e-9);
    let why = match chamfer(&w, front) {
        Ok((path, warnings)) => panic!(
            "the run into the wall generated {} move(s) with warnings {warnings:?}; it must refuse",
            path.moves.len()
        ),
        Err(why) => why,
    };
    assert!(why.contains("ends at a wall"), "{why}");
    assert!(why.contains("chamfer tool"), "{why}");
    assert!(why.contains("smaller tool"), "{why}");
}

#[test]
fn an_open_chamfer_run_clear_of_the_wall_still_generates() {
    let w = world();
    // The left shelf edge (X0): open at both ends, the riser 20 mm away.
    let left = rim_edge(&w, |q| q[0].abs() < 1e-9);
    let (path, warnings) = chamfer(&w, left).expect("the run in air generates");
    assert!(warnings.is_empty(), "the clear run is clean: {warnings:?}");
    assert_eq!(path.breaks.len(), 1, "one selected edge, one break");
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 9.0).abs() < 1e-9),
        "the cone rides the corner depth"
    );
}

/// [`params`] with Top Z 2 mm over the shelf edge (#5621).
fn lifted() -> OpParams {
    let mut p = params();
    if let OpParams::Chamfer2D { top_z, .. } = &mut p {
        *top_z = Height::fixed(12.0);
    }
    p
}

#[test]
fn a_lifted_open_chamfer_run_that_ends_at_a_wall_still_refuses() {
    // #5621: the wall of a lifted run is read under its picked edge. The
    // tip then rides at Z11, in the riser's band, and the tool is read
    // from the edge up: the run into the riser must not generate.
    let w = world();
    let front = rim_edge(&w, |q| q[1].abs() < 1e-9 && q[0] < 20.0 + 1e-9);
    let mut o = op(sel("part", front), lifted(), AreaControls::default());
    o.tool = CONE.into();
    let why = match operation::generate(&w, &o, "") {
        Ok((path, _)) => panic!("the lifted run into the wall generated {} move(s); it must refuse", path.moves.len()),
        Err(why) => why.to_string(),
    };
    assert!(why.contains("ends at a wall"), "{why}");
    // The left shelf edge is 20 mm from the riser: lifted, it generates.
    let left = rim_edge(&w, |q| q[0].abs() < 1e-9);
    let mut o = op(sel("part", left), lifted(), AreaControls::default());
    o.tool = CONE.into();
    let (path, _) = operation::generate(&w, &o, "").expect("the lifted run in air generates");
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 11.0).abs() < 1e-9),
        "the cone rides 2 mm higher"
    );
}

#[test]
fn a_parallel_riser_at_two_mm_refuses_with_the_full_tool_radius() {
    let w = world_with_mesh(parallel_riser(2.0));
    let front = rim_edge(&w, |q| q[1].abs() < 1e-9);
    let why = match chamfer(&w, front) {
        Ok((path, warnings)) => panic!(
            "the run 2 mm from the riser generated {} move(s) with warnings {warnings:?}; it must refuse",
            path.moves.len()
        ),
        Err(why) => why,
    };
    assert!(why.contains("chamfer tool"), "{why}");
    assert!(why.contains("within the tool's 3.000 mm radius"), "{why}");
    assert!(why.contains("smaller tool"), "{why}");
}

#[test]
fn a_parallel_riser_at_four_mm_still_generates() {
    let w = world_with_mesh(parallel_riser(4.0));
    let front = rim_edge(&w, |q| q[1].abs() < 1e-9);
    let (path, warnings) = chamfer(&w, front).expect("the run 4 mm from the riser generates");
    assert!(warnings.is_empty(), "the clear run is clean: {warnings:?}");
    assert_eq!(path.breaks.len(), 1, "one selected edge, one break");
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 9.0).abs() < 1e-9),
        "the cone rides the corner depth"
    );
}
