//! Hole recognition from a mesh's vertical walls: through and blind holes,
//! refusals (walls, bosses, slots), counterbores, vertex noise and
//! degenerate input. Split from `tests.rs` (#2528); structure only.
//! Provenance: our own hole-recognition law (see `hole.rs`).

use crate::geometry::{Point3, Triangle};
use super::*;
use super::tests::{circle, circle_cw, ring_walls};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// A 20x20x10 plate's walls plus `extra` void/collar walls.
fn plate(extra: Vec<Triangle>) -> Vec<Triangle> {
    let mut t = ring_walls(&rect(0.0, 0.0, 20.0, 20.0), 0.0, 10.0);
    t.extend(extra);
    t
}

#[test]
fn recognize_finds_through_and_blind_holes() {
    let mut t = plate(ring_walls(&circle_cw(10.0, 10.0, 2.0, 16), 0.0, 10.0));
    t.extend(ring_walls(&circle_cw(5.0, 5.0, 1.5, 16), 4.0, 10.0));
    let holes = recognize(&t);
    assert_eq!(holes.len(), 2, "{holes:?}");
    let through = holes.iter().find(|h| (h.xy.x - 10.0).abs() < 1e-6).unwrap();
    assert!(through.through);
    assert!((through.radius - 2.0).abs() < 1e-6);
    assert_eq!(through.entry_z, 10.0);
    assert_eq!(through.floor_z, 0.0);
    let blind = holes.iter().find(|h| (h.xy.x - 5.0).abs() < 1e-6).unwrap();
    assert!(!blind.through);
    assert_eq!(blind.floor_z, 4.0);
}

#[test]
fn recognize_refuses_walls_bosses_and_slots() {
    // The plate's own outer wall: straight, normals face away.
    assert!(recognize(&plate(Vec::new())).is_empty(), "outer wall is not a hole");
    // A raised boss: closed round wall, normals face away.
    let mut m = ring_walls(&rect(-20.0, -20.0, 20.0, 20.0), 0.0, 2.0);
    m.extend(ring_walls(&circle(0.0, 0.0, 5.0, 32), 2.0, 8.0)); // CCW = outward-facing
    assert!(recognize(&m).is_empty(), "a boss is not a hole");
    // A racetrack slot: a void, but its vertices fit no circle.
    let mut track: Vec<(f64, f64)> = (1..16)
        .map(|i| {
            let a = -std::f64::consts::PI / 2.0 + std::f64::consts::PI * (i as f64) / 16.0;
            (13.0 + 3.0 * a.cos(), 10.0 + 3.0 * a.sin())
        })
        .collect();
    track.extend((1..16).map(|i| {
        let a = std::f64::consts::PI / 2.0 + std::f64::consts::PI * (i as f64) / 16.0;
        (7.0 + 3.0 * a.cos(), 10.0 + 3.0 * a.sin())
    }));
    let mut m2 = plate(ring_walls(&rect(0.0, 0.0, 40.0, 20.0), 0.0, 10.0));
    m2.extend(ring_walls(&track, 0.0, 10.0));
    assert!(recognize(&m2).is_empty(), "a slot is not a drilled hole");
}

#[test]
fn recognize_merges_a_counterbore() {
    // A wider bore stepped above the main wall: one axis, two z-spans.
    let mut m = plate(ring_walls(&circle_cw(10.0, 10.0, 2.0, 24), 0.0, 8.0));
    m.extend(ring_walls(&circle_cw(10.0, 10.0, 3.0, 24), 8.0, 10.0));
    let h = recognize(&m);
    assert_eq!(h.len(), 1, "counterbore is one hole: {h:?}");
    assert!((h[0].radius - 2.0).abs() < 1e-6, "the narrow wall is the bore");
    assert_eq!(h[0].entry_z, 10.0);
    assert_eq!(h[0].floor_z, 0.0);
    assert!(h[0].through);
}

#[test]
fn recognize_is_stable_under_vertex_noise() {
    let base = plate(ring_walls(&circle_cw(10.0, 10.0, 2.0, 16), 0.0, 10.0));
    let noisy = base
        .iter()
        .map(|t| {
            let jit = |p: Point3| {
                let k = p.x.to_bits() ^ (p.y.to_bits() << 1) ^ (p.z.to_bits() >> 3);
                let e = ((k & 0xFFFF) as f64 / 65535.0 - 0.5) * 2e-7;
                Point3::new(p.x + e, p.y + e, p.z)
            };
            Triangle::new(jit(t.a), jit(t.b), jit(t.c))
        })
        .collect::<Vec<_>>();
    let (a, b) = (recognize(&base), recognize(&noisy));
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!((x.xy.x - y.xy.x).abs() < 1e-4 && (x.xy.y - y.xy.y).abs() < 1e-4);
        assert!((x.radius - y.radius).abs() < 1e-4);
    }
}

#[test]
fn recognize_degenerate_input_never_panics() {
    assert!(recognize(&[]).is_empty());
    let nan = Triangle::new(
        Point3::new(f64::NAN, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    );
    assert!(recognize(&[nan]).is_empty());
    let mut t = plate(ring_walls(&circle_cw(10.0, 10.0, 2.0, 16), 0.0, 10.0));
    for x in t.iter_mut() {
        x.b = x.a; // collapse every triangle to zero area
    }
    assert!(recognize(&t).is_empty(), "zero-area facets must drop, not divide");
}

/// Conical inward-facing ring widening from `r0` at `z0` to `r1` at `z1`,
/// sharing exact rim vertices with `ring_walls(&circle_cw(cx, cy, r0, n), .., z0)`.
fn cone_walls(cx: f64, cy: f64, r0: f64, z0: f64, r1: f64, z1: f64, n: usize) -> Vec<Triangle> {
    let lo = circle_cw(cx, cy, r0, n);
    let hi = circle_cw(cx, cy, r1, n);
    let mut f = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let a = Point3::new(lo[i].0, lo[i].1, z0);
        let b = Point3::new(lo[j].0, lo[j].1, z0);
        let c = Point3::new(hi[j].0, hi[j].1, z1);
        let d = Point3::new(hi[i].0, hi[i].1, z1);
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

/// Flat disc cap at `z` with inward-facing bore rim `circle_cw(cx, cy, r, n)`.
fn floor_cap(cx: f64, cy: f64, r: f64, z: f64, n: usize) -> Vec<Triangle> {
    let rim = circle(cx, cy, r, n);
    let center = Point3::new(cx, cy, z);
    (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            Triangle::new(
                center,
                Point3::new(rim[i].0, rim[i].1, z),
                Point3::new(rim[j].0, rim[j].1, z),
            )
        })
        .collect()
}

/// Outer disc (Ø36, z 0..20) with a bore (radius `r_bore`, z `floor_z..z_foot`)
/// topped by a countersink of `included_deg` widening to `r_top` at z 20.
fn countersunk_disc(
    r_bore: f64,
    r_top: f64,
    floor_z: f64,
    z_top: f64,
    included_deg: f64,
) -> (Vec<Triangle>, f64) {
    let n = 48;
    let half_rad = (included_deg * 0.5).to_radians();
    let z_foot = z_top - (r_top - r_bore) / half_rad.tan();
    let mut m = ring_walls(&circle(0.0, 0.0, 18.0, n), 0.0, z_top);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, r_bore, n), floor_z, z_foot));
    m.extend(cone_walls(0.0, 0.0, r_bore, z_foot, r_top, z_top, n));
    if floor_z > 0.0 {
        m.extend(floor_cap(0.0, 0.0, r_bore, floor_z, n));
    }
    (m, z_foot)
}

#[test]
fn recognize_finds_bore_under_steep_and_standard_countersinks() {
    let (r_bore, r_top, floor_z, z_top) = (6.647 * 0.5, 5.0, 4.0, 20.0);
    for deg in [30.0, 60.0, 82.0, 90.0, 120.0] {
        let (mesh, z_foot) = countersunk_disc(r_bore, r_top, floor_z, z_top, deg);
        let holes = recognize(&mesh);
        assert_eq!(holes.len(), 1, "{deg}-deg countersink missed bore: {holes:?}");
        let h = holes[0];
        assert!(
            (h.radius - r_bore).abs() < 1e-3,
            "{deg}-deg bore radius mismatch: {h:?}"
        );
        assert!(
            (h.entry_z - z_foot).abs() < 1e-3,
            "{deg}-deg entry_z should sit at cone foot {z_foot}: {h:?}"
        );
        assert!((h.floor_z - floor_z).abs() < 1e-6, "{deg}-deg floor_z: {h:?}");
        assert!(!h.through && !h.stepped, "{deg}-deg flags: {h:?}");
    }
}

#[test]
fn recognize_finds_through_bore_under_82_deg_countersink() {
    let (r_bore, r_top, z_top) = (6.647 * 0.5, 5.0, 20.0);
    let (mesh, z_foot) = countersunk_disc(r_bore, r_top, 0.0, z_top, 82.0);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "82-deg through bore missed: {holes:?}");
    let h = holes[0];
    assert!((h.radius - r_bore).abs() < 1e-3, "{h:?}");
    assert!((h.entry_z - z_foot).abs() < 1e-3, "{h:?}");
    assert!((h.floor_z - 0.0).abs() < 1e-6, "{h:?}");
    assert!(h.through && !h.stepped, "{h:?}");
}

#[test]
fn recognize_refuses_bare_conical_countersink_without_bore() {
    let n = 48;
    for deg in [60.0_f64, 82.0, 90.0] {
        let mut m = ring_walls(&circle(0.0, 0.0, 18.0, n), 0.0, 20.0);
        let half_rad = (deg * 0.5).to_radians();
        let z_foot = 20.0 - (5.0 - 1.0) / half_rad.tan();
        m.extend(cone_walls(0.0, 0.0, 1.0, z_foot, 5.0, 20.0, n));
        m.extend(floor_cap(0.0, 0.0, 1.0, z_foot, n));
        assert!(
            recognize(&m).is_empty(),
            "bare {deg}-deg cone without a bore must not recognize as a hole"
        );
    }
}

#[test]
fn recognize_cross_finds_radial_bore_under_82_deg_countersink() {
    let (r_bore, r_top, floor_z, z_top) = (6.647 * 0.5, 5.0, 4.0, 20.0);
    let (z_mesh, z_foot) = countersunk_disc(r_bore, r_top, floor_z, z_top, 82.0);
    // Rotate Z -> X (preserving handedness: (x, y, z) -> (z, x, y)).
    let rot = |p: Point3| Point3::new(p.z, p.x, p.y);
    let x_mesh: Vec<Triangle> = z_mesh
        .into_iter()
        .map(|t| Triangle::new(rot(t.a), rot(t.b), rot(t.c)))
        .collect();
    assert!(recognize(&x_mesh).is_empty(), "radial bore is not a Z hole");
    let cross = recognize_cross(&x_mesh);
    assert_eq!(cross.len(), 1, "82-deg radial countersink missed bore: {cross:?}");
    let h = cross[0];
    assert!((h.radius - r_bore).abs() < 1e-3, "{h:?}");
    assert!((h.origin.x - z_foot).abs() < 1e-3, "{h:?}");
    assert_eq!(h.dir.x, -1.0, "{h:?}");
    assert!((h.floor_d - (floor_z - z_foot)).abs() < 1e-3, "{h:?}");
    assert!(!h.through, "{h:?}");
}
