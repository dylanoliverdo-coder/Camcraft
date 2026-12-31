//! #7192: a convicted gouge states how far it reaches INTO the part, not
//! only the height of the column it cut. A drill 0.02 mm over a through
//! hole cuts a sliver of the hole wall; the column verdict charges the
//! columns in that sliver the whole plate height (11 mm), which reads
//! like a crash. The laws pinned: the column verdict is unchanged (the
//! same cells convict, `max_gouge` keeps the column height), and the new
//! `overcut` reads the sliver (under 0.1 mm); a floor gouge away
//! from any wall reads its full depth in both; a cut 0.1 mm into a wall
//! reads about that, not the wall's height.
//! Provenance: our own tests of the overcut measure in
//! `stock_sim::overcut`; nothing from vendor binaries or output.
//!
//! Gate map (M4.4): covers camcraft_sim::stock_sim (deviate, overcut).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{cube, Point3, Triangle};
use camcraft_sim::stock_sim::{overcut, Backend, Deviation, Overcut, SimOp, Stock, DEV_TOL, FIELD_BAND};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(from: Point3, to: Point3) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None }
}

/// The lattice: 0.5 mm cells over x/y -10..10, centres at -9.75 + 0.5 i,
/// so one column line stands at 0.25 on each axis.
const CELL: f64 = 0.5;
const COL: f64 = 0.25;
const PLATE: f64 = 10.0;

fn engines() -> [Backend; 2] {
    [Backend::Column, Backend::Field { band: FIELD_BAND }]
}

/// A 10 mm plate with a 6 x 6 mm square through opening whose +X wall
/// stands `inside` short of the column line x 0.25 (the column centre
/// is `inside` deep in the wall), centred on y 0.25.
fn holed_plate(inside: f64) -> (Vec<Triangle>, f64, f64) {
    let (x1, y0) = (COL - inside, COL - 3.0);
    let (x0, y1) = (x1 - 6.0, COL + 3.0);
    let mut f = Vec::new();
    for (a, b) in [
        (p(-10.0, -10.0, 0.0), p(x0, 10.0, PLATE)),
        (p(x1, -10.0, 0.0), p(10.0, 10.0, PLATE)),
        (p(x0, -10.0, 0.0), p(x1, y0, PLATE)),
        (p(x0, y1, 0.0), p(x1, 10.0, PLATE)),
    ] {
        f.extend(cube(a, b).facets.iter().copied());
    }
    (f, (x0 + x1) * 0.5, COL)
}

/// The overcut of a verdict on the test lattice (origin -10, -10).
fn reach(d: &Deviation, facets: &[Triangle]) -> Overcut {
    overcut(d, -10.0, -10.0, facets)
}

/// One flat-bottom plunge of radius `r` at (x, y) from above the plate
/// to z -1 (a drill's break-through), judged by engine `b`.
fn plunged(b: Backend, x: f64, y: f64, r: f64, facets: &[Triangle]) -> Deviation {
    let moves = [feed(p(x, y, PLATE + 2.0), p(x, y, -1.0))];
    let mut s = Stock::block(b, -10.0, -10.0, 10.0, 10.0, PLATE, CELL).expect("test block");
    s.simulate(&[SimOp { moves: &moves, radius: r, ball: false, cone: None, corner: None }])
        .expect("program runs");
    s.deviate(facets, DEV_TOL).expect("verdict")
}

#[test]
fn an_oversize_drill_in_a_through_hole_reads_its_sliver_not_the_plate() {
    // The wall 15 um short of the column line, a 3.0226 radius cutter
    // centred 3.015 from it: the column is reached, past the 10 um slack.
    let (facets, cx, cy) = holed_plate(0.015);
    for b in engines() {
        let d = plunged(b, cx, cy, 3.0 + 0.0226, &facets);
        let o = reach(&d, &facets);
        assert!(d.gouge_cells > 0, "{b:?}: the oversize cut must still convict");
        assert!(d.max_gouge > 10.0, "{b:?}: the column verdict keeps the column height: {}", d.max_gouge);
        assert!(
            o.depth > DEV_TOL && o.depth < 0.1,
            "{b:?}: the overcut is the sliver, not the plate: {} (column {})",
            o.depth,
            d.max_gouge
        );
        let at = o.at.expect("located");
        assert!((at.x - COL).abs() < 1e-9, "{b:?}: at {at:?}");
    }
}

#[test]
fn a_floor_gouge_reads_its_full_depth_as_overcut() {
    // A plain plate whose top is z 6, cut to z 5 across: the overcut of a
    // column far from any edge is its depth, 1 mm.
    let facets = cube(p(-10.0, -10.0, 0.0), p(10.0, 10.0, 6.0)).facets.to_vec();
    let moves = [feed(p(0.0, -12.0, 5.0), p(0.0, 12.0, 5.0))];
    for b in engines() {
        let mut s = Stock::block(b, -10.0, -10.0, 10.0, 10.0, 6.0, CELL).expect("test block");
        s.simulate(&[SimOp { moves: &moves, radius: 3.0, ball: false, cone: None, corner: None }])
            .expect("program runs");
        let d = s.deviate(&facets, DEV_TOL).expect("verdict");
        let o = reach(&d, &facets);
        assert!(d.gouge_cells > 0, "{b:?}");
        assert!((o.depth - d.max_gouge).abs() < 1e-3, "{b:?}: {} vs {}", o.depth, d.max_gouge);
        assert!((o.depth - 1.0).abs() < 1e-3, "{b:?}: {}", o.depth);
    }
}

#[test]
fn a_cut_a_tenth_into_a_wall_reads_about_a_tenth() {
    // The wall 50 um short of the column line, the cutter 0.1 mm past
    // the wall: the column convicts at the plate height, the overcut is
    // its reach into the wall (at most the 0.1 mm the cutter went past,
    // read on a ring that may overstate by a step).
    let (facets, cx, cy) = holed_plate(0.05);
    for b in engines() {
        let d = plunged(b, cx, cy, 3.0 + 0.1, &facets);
        let o = reach(&d, &facets);
        assert!(d.gouge_cells > 0, "{b:?}");
        assert!(o.depth >= 0.05 - 1e-9 && o.depth <= 0.15, "{b:?}: {}", o.depth);
        assert!(o.depth <= d.max_gouge, "{b:?}");
    }
}

#[test]
fn a_clean_program_has_no_overcut() {
    let (facets, cx, cy) = holed_plate(0.015);
    let d = plunged(Backend::Column, cx, cy, 2.9, &facets);
    let o = reach(&d, &facets);
    assert_eq!(d.gouge_cells, 0);
    assert_eq!(o.depth, 0.0);
    assert!(o.at.is_none());
}
