//! #5640: a boundary on a 2D Pocket limits the path in the operation's
//! own frame, upright, on a typical 3+2 index and on a compound one, or
//! it is refused by name. An include boundary is a union (`boundary`
//! step 4): one that lies wholly inside the area already machined adds
//! nothing and was accepted without effect - it now refuses and names
//! the control that does limit the area (the closed Boundary on the side
//! that holds the loop).
//!
//! Gate map (#5640): covers app::operation (boundary, boundary_include,
//! boundary_ctx, boundary_picks, picks, generate), cl::frame.
//! Provenance: our own fixtures; the turn is Shepperd's textbook
//! matrix-to-quaternion method.

use super::*;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::commands::SetOperationGeometry;
use camcraft_app::operation::Tilt;

/// The three frames of the issue: upright, `a` 90 (the tool axis along
/// -Y) and a compound `a` 30 / `b` 20.
fn tilts() -> [(&'static str, Option<Tilt>); 3] {
    [
        ("upright", None),
        ("a90", Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] })),
        ("a30b20", Some(Tilt { basis_version: 1, a_deg: 30.0, b_deg: 20.0, origin: [0.0; 3] })),
    ]
}

fn to_world(t: Option<Tilt>, p: Point3) -> Point3 {
    match t.and_then(|t| t.frame()) {
        Some(f) => f.to_world(p),
        None => p,
    }
}

fn to_local(t: Option<Tilt>, p: Point3) -> Point3 {
    match t.and_then(|t| t.frame()) {
        Some(f) => f.to_local(p),
        None => p,
    }
}

/// An axis-aligned box in the FRAME's coordinates, placed in the world.
fn local_box(t: Option<Tilt>, lo: Point3, hi: Point3) -> Mesh {
    let m = cube(lo, hi);
    Mesh::from_facets(
        m.facets.iter().map(|f| Triangle::new(to_world(t, f.a), to_world(t, f.b), to_world(t, f.c))).collect(),
    )
}

/// In the frame: a 60 x 40 x 10 block (the pocket's own area, no
/// stock), a 20 x 20 plate below it whose outline seen along the tool
/// axis lies inside the block, a plate reaching 20 past the block and
/// one reaching 0.02 past it.
fn scene(t: Option<Tilt>) -> World {
    let (world, mut h) = bare(t);
    h.execute(&world, ImportModel::from_mesh("part", local_box(t, Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("wide", local_box(t, Point3::new(50.0, 10.0, -31.0), Point3::new(80.0, 30.0, -30.0))));
    // Reaches 0.02 past the block's X 60 edge: a sliver of 0.4 mm^2.
    h.execute(&world, ImportModel::from_mesh("sliver", local_box(t, Point3::new(50.0, 10.0, -31.0), Point3::new(60.02, 30.0, -30.0))));
    world
}

/// The tool and the 20 x 20 plate, local X and Y 10..30, at local Z -31..-30.
fn bare(t: Option<Tilt>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("mark", local_box(t, Point3::new(10.0, 10.0, -31.0), Point3::new(30.0, 30.0, -30.0))));
    (world, h)
}

/// The plate inside a box stock laid along the frame: in the frame it is
/// the box -10..70 x -10..50 x -40..10, its top at local Z 10 (a
/// Stock-source pocket clears it).
fn stocked(t: Option<Tilt>) -> World {
    let (world, mut h) = bare(t);
    let loc = Location { pos: to_world(t, Point3::new(30.0, 20.0, -40.0)), rot: frame_quat(t) };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 50.0 }, loc).expect("stock"));
    world
}

/// The turn that takes the world axes onto the frame's u, v and tool
/// axis, stored (x, y, z, w) - Shepperd's method on the matrix whose
/// columns are u, v, axis.
fn frame_quat(t: Option<Tilt>) -> [f64; 4] {
    let Some(f) = t.and_then(|t| t.frame()) else { return Location::default().rot };
    let m = |r: usize, c: usize| [f.u, f.v, f.axis][c][r];
    let tr = m(0, 0) + m(1, 1) + m(2, 2);
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m(2, 1) - m(1, 2)) / s, (m(0, 2) - m(2, 0)) / s, (m(1, 0) - m(0, 1)) / s, 0.25 * s]
    } else if m(0, 0) > m(1, 1) && m(0, 0) > m(2, 2) {
        let s = (1.0 + m(0, 0) - m(1, 1) - m(2, 2)).sqrt() * 2.0;
        [0.25 * s, (m(0, 1) + m(1, 0)) / s, (m(0, 2) + m(2, 0)) / s, (m(2, 1) - m(1, 2)) / s]
    } else if m(1, 1) > m(2, 2) {
        let s = (1.0 + m(1, 1) - m(0, 0) - m(2, 2)).sqrt() * 2.0;
        [(m(0, 1) + m(1, 0)) / s, 0.25 * s, (m(1, 2) + m(2, 1)) / s, (m(0, 2) - m(2, 0)) / s]
    } else {
        let s = (1.0 + m(2, 2) - m(0, 0) - m(1, 1)).sqrt() * 2.0;
        [(m(0, 2) + m(2, 0)) / s, (m(1, 2) + m(2, 1)) / s, 0.25 * s, (m(1, 0) - m(0, 1)) / s]
    };
    // The frame's own door must agree with the turn: a local corner
    // lands where the quaternion puts it.
    let c = Point3::new(70.0, -10.0, 10.0);
    let (want, got) = (f.to_world(c) - f.to_world(Point3::new(0.0, 0.0, 0.0)), camcraft_app::geometry::quat_rotate_point(q, c));
    assert!((want.x - got.x).abs() + (want.y - got.y).abs() + (want.z - got.z).abs() < 1e-9, "the stock turn is the frame's: {want:?} vs {got:?}");
    q
}

/// A face of `name` whose normal is along (`along`) or square to the
/// tool axis.
fn face_of(world: &World, t: Option<Tilt>, name: &str, along: bool) -> Vec<GeoSel> {
    let axis = t.and_then(|t| t.frame()).map_or([0.0, 0.0, 1.0], |f| f.axis);
    let e = model::find_by_name(world, name).expect("model");
    let f = model::features_of(world, &e).expect("features");
    let face = f
        .faces
        .iter()
        .find(|face| {
            let d = (face.normal[0] * axis[0] + face.normal[1] * axis[1] + face.normal[2] * axis[2]).abs();
            if along { d > 0.999 } else { d < 1e-6 && face.area > 1.0 }
        })
        .expect("the face");
    pick(name, FeatureSel::Face(face.id))
}

fn tilted_pocket(t: Option<Tilt>) -> OpParams {
    let mut p = pocket(10.0, 5.0);
    if let OpParams::Pocket { tilt, clearance_z, retract_z, .. } = &mut p {
        *tilt = t;
        *clearance_z = Height::fixed(70.0);
        *retract_z = Some(Height::fixed(60.0));
    }
    p
}

fn include(picks: Vec<GeoSel>) -> AreaControls {
    AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Picks(picks) }], ..Default::default() }
}

/// The feed moves' extent in the frame: (min x, max x, min y, max y).
fn local_extent(t: Option<Tilt>, path: &Toolpath) -> (f64, f64, f64, f64) {
    let pts: Vec<Point3> = feeds(path).into_iter().map(|p| to_local(t, p)).collect();
    assert!(!pts.is_empty(), "the pocket feeds");
    (-max_by(&pts, |p| -p.x), max_by(&pts, |p| p.x), -max_by(&pts, |p| -p.y), max_by(&pts, |p| p.y))
}

#[test]
fn an_include_inside_the_machined_area_refuses_by_name_in_every_frame() {
    for (label, t) in tilts() {
        {
            let world = scene(t);
            let o = op(SrcRef::Entity("part".into()), tilted_pocket(t), include(face_of(&world, t, "mark", true)));
            let err = run(&world, &o).expect_err(label);
            assert!(err.contains(operation::INCLUDE_ADDS_NOTHING) && err.contains("include boundary 1"), "{label}: {err}");
            assert!(operation::region_of(&world, &o).is_none(), "{label}: the preview draws nothing it cannot cut");
        }
    }
}

/// The closed Boundary keeps the side its role names by the documented
/// rule: Side A the side holding more of the operation's area, Side B
/// (`outside`) the side holding less. The loop holds less of the stock
/// than its outside, so Side B keeps the pocket inside the loop.
#[test]
fn a_closed_boundary_on_side_b_keeps_the_pocket_in_the_loop_in_every_frame() {
    for (label, t) in tilts() {
        let world = stocked(t);
        let params = tilted_pocket(t);
        let (free, _) = run(&world, &op(SrcRef::Stock, params.clone(), AreaControls::default())).expect(label);
        let (fx0, fx1, _, _) = local_extent(t, &free);
        assert!(fx0 < 0.0 && fx1 > 60.0, "{label}: without a boundary the pocket clears the stock ({fx0}..{fx1})");
        let area = AreaControls {
            open: Some(OpenBoundary { picks: face_of(&world, t, "mark", true), side: ChainSide::Outside }),
            ..Default::default()
        };
        // The square loop leaves corner material a D10 cannot reach; the
        // pocket may say so, but nothing it reports blocks the post.
        // Under the compound tilt the stock is turned off every machine
        // axis, and the rapid check reads a turned stock by its world box
        // (here up to world Z 37): the rapids end 2 above the stock's own
        // top (local Z 12 over 10) and still read as in stock. That
        // verdict errs on the safe side and is the rapid check's, not the
        // boundary's, so it alone is let through there.
        let (path, warns) = operation::generate(&world, &op(SrcRef::Stock, params, area), "").expect(label);
        let world_box_rapid = |w: &dyn std::fmt::Debug| label == "a30b20" && format!("{w:?}").starts_with("RapidInStock");
        assert!(!warns.iter().any(|w| w.blocks_post() && !world_box_rapid(w)), "{label}: {warns:?}");
        let (x0, x1, y0, y1) = local_extent(t, &path);
        // The tool stays inside the 20 x 20 loop: its centre in 15..25.
        for (g, lo, hi) in [(x0, 15.0, 25.0), (x1, 15.0, 25.0), (y0, 15.0, 25.0), (y1, 15.0, 25.0)] {
            assert!(g >= lo - EPS && g <= hi + EPS, "{label}: the path leaves the boundary ({x0}..{x1}, {y0}..{y1})");
        }
    }
}

#[test]
fn an_include_that_adds_area_still_grows_the_pocket_in_every_frame() {
    for (label, t) in tilts() {
        let world = scene(t);
        let o = op(SrcRef::Entity("part".into()), tilted_pocket(t), include(face_of(&world, t, "wide", true)));
        let (path, _) = run(&world, &o).expect(label);
        let (_, x1, _, _) = local_extent(t, &path);
        assert!((x1 - (80.0 - R)).abs() < 0.05, "{label}: the include reaches the plate's far edge ({x1})");
    }
}

#[test]
fn a_sliver_include_past_the_edge_is_accepted_and_widens_the_path_in_every_frame() {
    for (label, t) in tilts() {
        let world = scene(t);
        let o = op(SrcRef::Entity("part".into()), tilted_pocket(t), include(face_of(&world, t, "sliver", true)));
        let (path, _) = run(&world, &o).expect(label);
        let (_, x1, _, _) = local_extent(t, &path);
        assert!(x1 > 55.01 && x1 < 55.05, "{label}: the 0.02 sliver moves the path's far edge ({x1})");
    }
}

#[test]
fn a_second_include_inside_the_first_names_the_first_in_every_frame() {
    for (label, t) in tilts() {
        let world = scene(t);
        let mut area = include(face_of(&world, t, "wide", true));
        area.extra.push(ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Picks(face_of(&world, t, "wide", true)) });
        let err = run(&world, &op(SrcRef::Entity("part".into()), tilted_pocket(t), area)).expect_err(label);
        assert!(
            err.contains("include boundary 2 lies wholly inside the area already machined or added by include boundary 1")
                && err.contains(operation::INCLUDE_ADDS_NOTHING),
            "{label}: {err}"
        );
    }
}

#[test]
fn a_boundary_edge_on_to_the_tool_axis_refuses_by_name_at_the_door_and_at_generation() {
    for (label, t) in tilts() {
        let world = scene(t);
        let params = tilted_pocket(t);
        let edge = include(face_of(&world, t, "mark", false));
        let err = run(&world, &op(SrcRef::Entity("part".into()), params.clone(), edge.clone())).expect_err(label);
        assert!(err.contains("bounds no area"), "{label}: {err}");
        let mut h = History::default();
        h.execute(&world, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Entity("part".into()), params.clone()).expect("create"));
        let door = EditOperationParams::with_area(&world, "Cut", params.clone(), edge).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(door.contains("boundary 1 (Include) is seen edge-on along the operation's tool axis"), "{label}: {door}");
        let open = AreaControls {
            open: Some(OpenBoundary { picks: face_of(&world, t, "mark", false), side: ChainSide::Inside }),
            ..Default::default()
        };
        let door = EditOperationParams::with_area(&world, "Cut", params.clone(), open).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(door.contains("the Open boundary is seen edge-on"), "{label}: {door}");
        // The plate's face along the axis bounds an area: the door lets it in.
        let fine = include(face_of(&world, t, "mark", true));
        assert!(EditOperationParams::with_area(&world, "Cut", params, fine).is_ok(), "{label}");
    }
}

/// Issue item 1: on the `a` 90 pocket the plate's face square to the
/// tool axis stands vertical in the world; the pick door judged it along
/// world Z and refused it as a collapse "from above" that is not there.
/// The door now says the generator's own refusal of a tilted selection.
#[test]
fn a_pick_on_a_tilted_pocket_is_refused_by_the_tilt_not_by_a_collapse_seen_from_above() {
    let pick_on = |t: Option<Tilt>, along: bool| {
        let world = scene(t);
        let mut h = History::default();
        h.execute(&world, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Entity("part".into()), tilted_pocket(t)).expect("create"));
        SetOperationGeometry::new(&world, "Cut", face_of(&world, t, "mark", along)).err().map(|e| e.to_string()).unwrap_or_default()
    };
    let a90 = tilts()[1].1;
    let err = pick_on(a90, true);
    assert!(err.contains("a tilted plane cannot yet index a picked selection") && !err.contains("from above"), "a90: {err}");
    // Upright, a wall is still judged from above, by the old words.
    let err = pick_on(None, false);
    assert!(err.contains("from above"), "upright: {err}");
}

