//! #6535: Detect holes on a plate with eight D9 counterbores, held two
//! ways: as modelled (the counterbores open at the underside) and flipped
//! to machine the underside (they open at the mouth).
//! - A Drill op lists the same holes either way, at the narrow bore.
//! - A Bore op on the flipped setup lists each counterbore as its own D9
//!   hole, 5 mm deep.
//! - A Bore op on the modelled setup lists only the plain hole and names
//!   the eight stepped ones, never storing a hole that would refuse with
//!   "counterbore fold" at Generate.
//!
//! The same read on the public interface plate (eight D9 rings over D5.5
//! holes, two M8 threads) gave eight rings at the mouth once flipped; that
//! file is not part of this suite.
//!
//! Provenance: an analytic plate with polygonal walls and plain rigid-body
//! math; no vendor material consulted.

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, DetectedHoles, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::world::new_world;

const N: usize = 48;

fn quad(t: &mut Vec<Triangle>, q: [Point3; 4], want: [f64; 3]) {
    for [a, b, c] in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
        let (u, v) = (Point3::new(b.x - a.x, b.y - a.y, b.z - a.z), Point3::new(c.x - a.x, c.y - a.y, c.z - a.z));
        let n = [u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x];
        let dot = n[0] * want[0] + n[1] * want[1] + n[2] * want[2];
        t.push(if dot >= 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    }
}

/// The wall of a round hole of radius `r` about (cx, cy) from `z0` to `z1`,
/// its facets facing the axis.
fn bore_wall(t: &mut Vec<Triangle>, (cx, cy): (f64, f64), r: f64, z0: f64, z1: f64) {
    let p = |i: usize, z: f64| {
        let a = std::f64::consts::TAU * (i % N) as f64 / N as f64;
        Point3::new(cx + r * a.cos(), cy + r * a.sin(), z)
    };
    for i in 0..N {
        let mid = std::f64::consts::TAU * (i as f64 + 0.5) / N as f64;
        quad(t, [p(i, z0), p(i + 1, z0), p(i + 1, z1), p(i, z1)], [-mid.cos(), -mid.sin(), 0.0]);
    }
}

/// A 100 x 40 x 10 plate (outer walls only): eight D5.5 holes in a 4 x 2
/// grid, each with a D9 counterbore 5 mm deep opening at the underside
/// (Z0), and one plain D8 hole.
fn plate() -> Mesh {
    let mut t = Vec::new();
    for (a, b, want) in [
        ((0.0, 0.0), (100.0, 0.0), [0.0, -1.0, 0.0]),
        ((100.0, 0.0), (100.0, 40.0), [1.0, 0.0, 0.0]),
        ((100.0, 40.0), (0.0, 40.0), [0.0, 1.0, 0.0]),
        ((0.0, 40.0), (0.0, 0.0), [-1.0, 0.0, 0.0]),
    ] {
        quad(&mut t, [Point3::new(a.0, a.1, 0.0), Point3::new(b.0, b.1, 0.0), Point3::new(b.0, b.1, 10.0), Point3::new(a.0, a.1, 10.0)], want);
    }
    for i in 0..4 {
        for j in 0..2 {
            let c = (10.0 + 20.0 * i as f64, 10.0 + 20.0 * j as f64);
            bore_wall(&mut t, c, 2.75, 5.0, 10.0);
            bore_wall(&mut t, c, 4.5, 0.0, 5.0);
        }
    }
    bore_wall(&mut t, (90.0, 20.0), 4.0, 0.0, 10.0);
    Mesh::from_facets(t)
}

fn detect(flipped: bool, kind: OpType) -> DetectedHoles {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", plate()));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if flipped {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [180.0, 0.0, 0.0]).expect("flip"));
    }
    let p = seed_params(kind as usize);
    operation::detect_holes(&world, "B", &p, Some("Setup1"), &SrcRef::Entity("plate".into())).expect("detects")
}

fn holes_of(d: &DetectedHoles) -> Vec<camcraft_app::drilling::Hole> {
    match &d.params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } => holes.clone(),
        _ => panic!("a hole-list op"),
    }
}

#[test]
fn a_drill_op_lists_the_same_nine_holes_on_both_setups() {
    for flipped in [false, true] {
        let d = detect(flipped, OpType::Drill);
        let holes = holes_of(&d);
        assert_eq!(holes.len(), 9, "flipped={flipped}: {holes:?}");
        let narrow = holes.iter().filter(|h| (h.radius - 2.75).abs() < 0.01).count();
        assert_eq!(narrow, 8, "the eight counterbored holes read at their narrow bore: {holes:?}");
        assert!(d.counterbores.is_empty(), "a Drill op takes no rings: {:?}", d.counterbores);
    }
}

#[test]
fn a_bore_op_on_the_flipped_setup_lists_the_eight_d9_counterbores() {
    let d = detect(true, OpType::Bore);
    let holes = holes_of(&d);
    let rings: Vec<_> = holes.iter().filter(|h| (h.radius - 4.5).abs() < 0.01).collect();
    assert_eq!(rings.len(), 8, "eight D9 counterbores: {holes:?}");
    for r in &rings {
        assert!((r.entry_z - r.floor_z - 5.0).abs() < 0.01, "5 mm deep: {r:?}");
        assert!(!r.stepped && !r.through, "a ring is a plain blind hole: {r:?}");
    }
    assert_eq!(holes.len(), 9, "the eight rings and the plain D8 hole: {holes:?}");
    assert_eq!(d.counterbores.len(), 8, "{:?}", d.counterbores);
    assert!(d.counterbores[0].contains("9.000 mm counterbore") && d.counterbores[0].contains("5.000 mm deep"), "{:?}", d.counterbores);
    assert!(d.skipped.is_empty(), "{:?}", d.skipped);
}

#[test]
fn a_bore_op_on_the_modelled_setup_names_the_rings_it_cannot_reach() {
    let d = detect(false, OpType::Bore);
    let holes = holes_of(&d);
    assert_eq!(holes.len(), 1, "only the plain D8 hole: {holes:?}");
    assert!(holes.iter().all(|h| !h.stepped && (h.radius - 4.0).abs() < 0.01), "{holes:?}");
    assert!(d.counterbores.is_empty(), "{:?}", d.counterbores);
    assert_eq!(d.skipped.len(), 8, "{:?}", d.skipped);
    assert!(d.skipped.iter().all(|s| s.contains("machine it from the other side's setup")), "{:?}", d.skipped);
}
