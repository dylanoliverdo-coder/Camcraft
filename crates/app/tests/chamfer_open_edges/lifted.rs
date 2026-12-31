//! #5621 through the operation layer: a 2D Chamfer on an open edge run
//! whose Top of Part Z stands above the picked edge generates. Before, it
//! was refused "no model wall at the programmed chamfer depth", while a
//! closed ring with the same Top Z generated.
//!
//! Gate map (#5621): covers app::operation (job, generate, chamfer_edge_z),
//! motion::machining2d (chamfer_open, chamfer_wall, chamfer_body).
//!
//! Provenance: the made-up case of the issue's report (three sides of a
//! block's top edge, 0.5 x 45, the tool's axis 2.5 outside the wall, Top Z
//! 1.025 over the top), on this suite's own block; no vendor material
//! consulted.

use super::area_support::*;
use super::{CONE, east, north, south, world};
use camcraft_app::posting;

/// The block's top, and the flat-tip correction of the report over it.
const TOP: f64 = 10.0;
const LIFT: f64 = 1.025;

fn params(top: f64) -> OpParams {
    OpParams::Chamfer2D {
        width: 0.5,
        angle_deg: 45.0,
        minimum_cone_radius: 2.5,
        clearance_z: Height::fixed(25.0),
        retract_z: Some(Height::fixed(15.0)),
        top_z: Height::fixed(top),
        feed: 600.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    }
}

fn west(w: &World) -> GeoSel {
    GeoSel { entity: "part".into(), feature: rim_edge(w, |q| (q[0] + 20.0).abs() < 1e-9) }
}

fn chamfer(w: &World, picks: Vec<GeoSel>, top: f64) -> Result<Toolpath, String> {
    let mut o = op(SrcRef::Selection(picks), params(top), AreaControls::default());
    o.tool = CONE.into();
    run(w, &o).map(|(path, _)| path)
}

/// The feeds of the offset band: the virtual tip, 3 mm under Top Z.
fn band(path: &Toolpath, top: f64) -> Vec<Point3> {
    feeds(path).into_iter().filter(|q| (q.z - (top - 3.0)).abs() < 1e-6).collect()
}

#[test]
fn three_sides_with_top_z_over_the_edge_generate() {
    let w = world();
    let three = |w: &World| vec![north(w), east(w), south(w)];
    let on_top = chamfer(&w, three(&w), TOP).expect("Top Z on the edge generates");
    let lifted = match chamfer(&w, three(&w), TOP + LIFT) {
        Ok(path) => path,
        Err(why) => panic!("Top Z 1.025 over the picked edge must generate; refused: {why}"),
    };
    assert_eq!(lifted.breaks.len(), 1, "three connected sides are one run");
    // The same band as with Top Z on the edge, 1.025 higher: the wall
    // side and the offset come from the wall under the picked edge.
    let (low, high) = (band(&on_top, TOP), band(&lifted, TOP + LIFT));
    assert!(!low.is_empty(), "{:?}", on_top.moves);
    assert_eq!(low.len(), high.len(), "{low:?} {high:?}");
    for (a, b) in low.iter().zip(&high) {
        assert!((a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9, "{a:?} {b:?}");
    }
    assert!(
        high.iter().any(|q| (q.y - 22.5).abs() < 1e-9),
        "the axis is 2.5 mm beyond the north wall: {high:?}"
    );
    assert!(high.iter().all(|q| q.x.abs() < 22.5 + 1e-9 && q.y.abs() < 22.5 + 1e-9), "{high:?}");
}

#[test]
fn the_lifted_open_run_verifies_and_posts() {
    let w = world();
    let path = super::generate_params(&w, vec![north(&w), east(&w), south(&w)], params(TOP + LIFT));
    assert!(!path.moves.is_empty());
    let e = model::find_by_name(&w, "CHM").expect("operation");
    let cached = model::toolpath_of(&w, &e).expect("cached");
    assert!(cached.warnings.is_empty(), "the lifted run is clean: {:?}", cached.warnings);
    let gate = posting::verification_gate(&w);
    assert!(gate.is_empty(), "the lifted run cuts above the part and verifies: {gate:?}");
}

#[test]
fn a_closed_ring_with_the_lifted_top_z_generates_as_before() {
    let w = world();
    let ring = vec![north(&w), east(&w), south(&w), west(&w)];
    let path = chamfer(&w, ring, TOP + LIFT).expect("four sides stitch into a ring, which generates");
    assert!(!band(&path, TOP + LIFT).is_empty(), "{:?}", path.moves);
}
