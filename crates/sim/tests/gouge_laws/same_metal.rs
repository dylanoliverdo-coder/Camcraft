//! #9434: a copy of a path may enter only metal that is also there at copy 1. The depth cannot tell it: the least way out of an edge is
//! up, and that is the same beside the edge.
//! Provenance: our own synthetic boxes and paths.
//!
//! Gate map (#9434): covers camcraft_sim::verify::same_metal.

use camcraft_sim::cl::{MoveKind, Toolpath};
use camcraft_sim::geometry::{cube, Point3, Triangle};
use camcraft_sim::verify::{Cutter, SameMetal, ToolGeom};

use super::undercut_laws::mv;

const TOL: f64 = 0.01;

fn mill() -> Cutter {
    Cutter::flat(&ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 })
}

/// A 90 degree point of radius 3.
fn point() -> Cutter {
    Cutter { tip_angle: 90.0, ..mill() }
}

/// A box of 20 x 20 with its middle at `x`, from `z0` to `z1`.
fn body(x: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x - 10.0, -10.0, z0), Point3::new(x + 10.0, 10.0, z1)).facets.to_vec()
}

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Feed, a, b)])
}

fn extra(there: &[Triangle], home: &[Triangle], cutter: &Cutter, path: &Toolpath, by: [f64; 3]) -> bool {
    !SameMetal::new(there, home, cutter, TOL).expect("read").extra(path, by).expect("moves").is_empty()
}

/// The four sides of a chamfer round a box, one at a time: only the side that a wrong place moves into the metal is held.
#[test]
fn a_chamfer_beside_its_edge_is_held_at_the_side_that_goes_in() {
    let two: Vec<Triangle> = [body(0.0, 0.0, 10.0), body(40.0, 0.0, 10.0)].concat();
    for depth in [0.5, 1.0, 2.0] {
        let z = 10.0 - depth;
        let left = feed((-10.0, -9.0, z), (-10.0, 9.0, z));
        let right = feed((10.0, -9.0, z), (10.0, 9.0, z));
        let cut = |path: &Toolpath, by: f64| extra(&two, &two, &point(), path, [by, 0.0, 0.0]);
        assert!(!cut(&left, 40.0) && !cut(&right, 40.0), "{depth}: the same edge");
        assert!(!cut(&left, 40.005) && !cut(&right, 39.995), "{depth}: inside the tolerance");
        for off in [0.03, 0.2, 0.6, 2.0, 5.0] {
            assert!(cut(&left, 40.0 + off), "{depth}, {off}: into the second box");
            assert!(cut(&right, 40.0 - off), "{depth}, {off}: into the second box");
            assert!(!cut(&right, 40.0 + off), "{depth}, {off}: off the second box");
            assert!(!cut(&left, 40.0 - off), "{depth}, {off}: off the second box");
        }
    }
}

/// The mesh of the second place has other triangles: the metal counts and not the mesh.
#[test]
fn the_same_metal_in_other_triangles_passes_and_a_hole_at_copy_1_does_not() {
    let home = body(0.0, 0.0, 10.0);
    // The same top, and each of its triangles in four parts.
    let halves = |t: &Triangle| {
        let m = |p: Point3, q: Point3| Point3::new(0.5 * (p.x + q.x), 0.5 * (p.y + q.y), 0.5 * (p.z + q.z));
        let (ab, bc, ca) = (m(t.a, t.b), m(t.b, t.c), m(t.c, t.a));
        [(t.a, ab, ca), (ab, t.b, bc), (ca, bc, t.c), (ab, bc, ca)].map(|(a, b, c)| Triangle { a, b, c })
    };
    let fine: Vec<Triangle> = body(40.0, 0.0, 10.0).iter().flat_map(halves).flat_map(|t| halves(&t)).collect();
    let mark = feed((-5.0, -3.0, 9.7), (6.0, 2.0, 9.7));
    for (there, at_home) in [(&fine, &home), (&home, &fine)] {
        let by = if std::ptr::eq(there, &fine) { 40.0 } else { -40.0 };
        let path = if by > 0.0 { mark.clone() } else { feed((35.0, -3.0, 9.7), (46.0, 2.0, 9.7)) };
        assert!(!extra(there, at_home, &mill(), &path, [by, 0.0, 0.0]));
    }
    // The tool is in the metal with all of its edge: no facet tells it.
    let deep = feed((-3.0, 0.0, 9.7), (3.0, 0.0, 9.7));
    let low = body(0.0, 0.0, 9.0);
    assert!(extra(&fine, &low, &mill(), &deep, [40.0, 0.0, 0.0]), "copy 1 is above its part");
    assert!(!extra(&low, &fine, &mill(), &feed((37.0, 0.0, 8.9), (43.0, 0.0, 8.9)), [-40.0, 0.0, 0.0]), "less metal than at copy 1");
}

/// A block with its middle at `x`, so large that no part of the tool comes near a face of it.
fn mass(x: f64) -> Vec<Triangle> {
    cube(Point3::new(x - 50.0, -50.0, -100.0), Point3::new(x + 50.0, 50.0, 200.0)).facets.to_vec()
}

/// No facet is in the tool, at the copy or at copy 1: the metal at the copy, and the air at copy 1, are told by a point.
#[test]
fn a_tool_wholly_in_the_metal_is_held_where_copy_1_has_none() {
    let (there, home) = (mass(200.0), body(0.0, 0.0, 10.0));
    let path = feed((0.0, 0.0, 20.0), (1.0, 0.0, 20.0));
    assert!(extra(&there, &home, &mill(), &path, [200.0, 0.0, 0.0]));
    assert!(!extra(&there, &mass(0.0), &mill(), &path, [200.0, 0.0, 0.0]), "wholly in metal at the two places");
}

/// Copy 1 has a room of 1 x 1 x 2 beside the axis of the tool, and the copy has metal there. No facet at the copy tells it.
#[test]
fn a_room_at_copy_1_that_is_metal_at_the_copy_is_held() {
    let room = cube(Point3::new(1.0, -0.5, 25.0), Point3::new(2.0, 0.5, 27.0)).facets.iter().map(|t| Triangle { a: t.a, b: t.c, c: t.b }).collect();
    let home: Vec<Triangle> = [mass(0.0), room].concat();
    let path = feed((0.0, 0.0, 20.0), (0.2, 0.0, 20.0));
    assert!(extra(&mass(200.0), &home, &mill(), &path, [200.0, 0.0, 0.0]));
    assert!(!extra(&home, &mass(0.0), &mill(), &path, [0.0; 3]), "less metal than at copy 1");
}

#[test]
fn what_cannot_be_read_gives_no_verdict() {
    let part = body(0.0, 0.0, 10.0);
    let bad = vec![Triangle { a: Point3::new(f64::NAN, 0.0, 0.0), b: Point3::new(1.0, 0.0, 0.0), c: Point3::new(0.0, 1.0, 0.0) }];
    assert!(SameMetal::new(&bad, &part, &mill(), TOL).is_none() && SameMetal::new(&part, &bad, &mill(), TOL).is_none());
    assert!(SameMetal::new(&part, &part, &mill(), f64::NAN).is_none());
    let mut metal = SameMetal::new(&part, &part, &mill(), TOL).expect("read");
    assert!(metal.extra(&feed((0.0, 0.0, 9.0), (1.0, 0.0, 9.0)), [f64::INFINITY, 0.0, 0.0]).is_none());
    assert!(metal.extra(&feed((f64::NAN, 0.0, 9.0), (1.0, 0.0, 9.0)), [1.0, 0.0, 0.0]).is_none());
}
