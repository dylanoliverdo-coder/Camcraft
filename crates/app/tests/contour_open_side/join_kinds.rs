//! #2494: the open-run join of #2487 for the two other kinds that cut an
//! open chain on its centre line - Plasma Profile and Wire Contour. Picked
//! edges that meet end to end are one chain, cut in one pass (one torch
//! contour, one threading), never a pass for each edge.
//!
//! Gate map (#2494): covers app::operation (selection: join_open_runs for
//! PlasmaProfile and WireContour; plasma_op, wire_op).

use super::*;
use camcraft_app::commands::LoadMachine;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::operation::{PlasmaComp, PlasmaOp, WireContourOp, WireSide};

/// The open edge of "part" from `a` to `b` (either way) on the plane `z`.
fn edge(world: &World, z: f64, a: (f64, f64), b: (f64, f64)) -> GeoSel {
    let at = |q: [f64; 3], (x, y): (f64, f64)| (q[2] - z).abs() < 1e-6 && (q[0] - x).hypot(q[1] - y) < 1e-6;
    GeoSel { entity: "part".into(), feature: edge_matching(world, |p, q| at(p, a) && at(q, b)) }
}

/// The count of cutting passes: runs of non-rapid moves between rapids.
fn passes(t: &Toolpath) -> usize {
    (0..t.moves.len())
        .filter(|&i| t.moves[i].kind != MoveKind::Rapid && (i == 0 || t.moves[i - 1].kind == MoveKind::Rapid))
        .count()
}

/// The one chain the op's picks resolve to, as generation reads them.
fn chains(world: &World, name: &str) -> Vec<Vec<camcraft_app::geo2d::Point2>> {
    let e = model::find_by_name(world, name).expect("op");
    operation::chains_of(world, &model::operation_of(world, &e).expect("op"))
}

#[test]
fn a_plasma_profile_cuts_two_edges_that_meet_as_one_chain() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 1300PL").expect("mounts"));
    h.execute(&world, AddTool::new(&world, "PT-KERF-150", camcraft_app::tools::torch_tool(1.5)).expect("torch"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 5.0))));
    let picks = vec![edge(&world, 5.0, (-20.0, 20.0), (20.0, 20.0)), edge(&world, 5.0, (20.0, 20.0), (20.0, -20.0))];
    let op = PlasmaOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed: Some(2500.0),
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    };
    let params = OpParams::PlasmaProfile(op);
    h.execute(&world, CreateOperation::new(&world, "P1", "PT-KERF-150", SrcRef::Selection(picks), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generates"));
    let c = chains(&world, "P1");
    assert_eq!(c.len(), 1, "two edges that meet are one chain: {c:?}");
    assert_eq!(c[0].len(), 3, "{c:?}");
    let e = model::find_by_name(&world, "P1").expect("op");
    let t = model::toolpath_of(&world, &e).expect("a toolpath").path;
    let torches = t.plasma.as_ref().map(|p| p.torches.len());
    assert_eq!(torches, Some(1), "one torch contour for the joined chain");
    assert_eq!(passes(&t), 1, "one pierce, one pass: {:?}", t.moves);
}

#[test]
fn a_wire_contour_cuts_three_edges_that_meet_as_one_chain() {
    let world = new_world();
    let mut h = History::default();
    let m = camcraft_app::machine::parse_mch(include_str!("../edm/wire-iso-fixture.mch")).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    // A stepped part at the left end of a 100 x 50 bar: the cut-off steps
    // from the bar's front edge at x = 60 round to its back edge at x = 70.
    let pts = [(0.0, 0.0), (60.0, 0.0), (60.0, 25.0), (70.0, 25.0), (70.0, 50.0), (0.0, 50.0)];
    let top = [(0, 1, 2), (0, 2, 5), (2, 3, 4), (2, 4, 5)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for (a, b, c) in top {
        f.push(Triangle::new(p(pts[a], 12.0), p(pts[b], 12.0), p(pts[c], 12.0)));
        f.push(Triangle::new(p(pts[a], 0.0), p(pts[c], 0.0), p(pts[b], 0.0)));
    }
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let loc = Location { pos: Point3::new(50.0, 25.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 50.0, dz: 12.0 }, loc).expect("stock"));
    let picks = vec![
        edge(&world, 12.0, (70.0, 25.0), (70.0, 50.0)),
        edge(&world, 12.0, (60.0, 0.0), (60.0, 25.0)),
        edge(&world, 12.0, (60.0, 25.0), (70.0, 25.0)),
    ];
    let op = WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Centre,
        picks: Default::default(),
        tabs: None,
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        burnout: None,
        clearance: operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        four_axis: None,
        sharp_corners: false,
    };
    let params = OpParams::WireContour(op);
    h.execute(&world, CreateOperation::new(&world, "W1", "EDM-W025", SrcRef::Selection(picks), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "W1").expect("generates"));
    let c = chains(&world, "W1");
    assert_eq!(c.len(), 1, "three edges that meet are one chain: {c:?}");
    assert_eq!(c[0].len(), 4, "{c:?}");
    let e = model::find_by_name(&world, "W1").expect("op");
    let t = model::toolpath_of(&world, &e).expect("a toolpath").path;
    assert_eq!(passes(&t), 1, "one threading, one pass: {:?}", t.moves);
}
