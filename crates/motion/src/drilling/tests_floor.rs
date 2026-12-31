//! Provenance: original synthetic hinge-bracket fixtures from elementary solid geometry, for #7032.
//!
//! A bore that ends above the mesh's bottom plane is not through, and
//! not a confirmed blind floor either when it opens into air there. Its
//! floor reads `Unresolved`; motion stays on the blind depth and never
//! runs a breakthrough toward a later feature on the axis.

use super::tests::{circle, circle_cw, drill_tool, params, ring_walls};
use super::{drill, floor_state, recognize, FloorState};
use crate::geometry::{Point3, Triangle};

const N: usize = 32;
const BORE_R: f64 = 6.0;
const EYE_R: f64 = 12.0;

/// Flat annulus `r0 < r1` about the Z axis at height `z`; `up` faces +Z.
fn annulus(r0: f64, r1: f64, z: f64, up: bool) -> Vec<Triangle> {
    let (a, b) = (circle(0.0, 0.0, r0, N), circle(0.0, 0.0, r1, N));
    let at = |p: (f64, f64)| Point3::new(p.0, p.1, z);
    let mut t = Vec::new();
    for i in 0..N {
        let j = (i + 1) % N;
        for [p, q, r] in [[a[i], b[i], b[j]], [a[i], b[j], a[j]]] {
            t.push(if up {
                Triangle::new(at(p), at(q), at(r))
            } else {
                Triangle::new(at(p), at(r), at(q))
            });
        }
    }
    t
}

/// Cone or flat cap of the bore rim at `z_rim`, apex on the axis at
/// `z_tip`, facing up into the bore (material below).
fn floor_cap(z_rim: f64, z_tip: f64) -> Vec<Triangle> {
    let rim = circle(0.0, 0.0, BORE_R, N);
    let tip = Point3::new(0.0, 0.0, z_tip);
    (0..N)
        .map(|i| {
            let (p, q) = (rim[i], rim[(i + 1) % N]);
            Triangle::new(tip, Point3::new(p.0, p.1, z_rim), Point3::new(q.0, q.1, z_rim))
        })
        .collect()
}

/// A full disc of radius `r` at `z`, `up` facing +Z.
fn disc(r: f64, z: f64, up: bool) -> Vec<Triangle> {
    let rim = circle(0.0, 0.0, r, N);
    let c = Point3::new(0.0, 0.0, z);
    (0..N)
        .map(|i| {
            let (p, q) = (rim[i], rim[(i + 1) % N]);
            let (p, q) = (Point3::new(p.0, p.1, z), Point3::new(q.0, q.1, z));
            if up {
                Triangle::new(c, p, q)
            } else {
                Triangle::new(c, q, p)
            }
        })
        .collect()
}

/// One hinge eye: outer R12, a through D12 bore, faces at `z0` and `z1`.
fn eye(z0: f64, z1: f64) -> Vec<Triangle> {
    let mut m = ring_walls(&circle(0.0, 0.0, EYE_R, N), z0, z1);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, BORE_R, N), z0, z1));
    m.extend(annulus(BORE_R, EYE_R, z1, true));
    m.extend(annulus(BORE_R, EYE_R, z0, false));
    m
}

/// A closed box off the eye axis, from `z0` to `z1`: the rest of the
/// bracket, which carries the mesh's bottom plane far below the eyes.
fn body(z0: f64, z1: f64) -> Vec<Triangle> {
    let sq = [(40.0, -10.0), (60.0, -10.0), (60.0, 10.0), (40.0, 10.0)];
    let mut m = ring_walls(&sq, z0, z1);
    let p = |i: usize, z: f64| Point3::new(sq[i].0, sq[i].1, z);
    m.push(Triangle::new(p(0, z1), p(1, z1), p(2, z1)));
    m.push(Triangle::new(p(0, z1), p(2, z1), p(3, z1)));
    m.push(Triangle::new(p(0, z0), p(2, z0), p(1, z0)));
    m.push(Triangle::new(p(0, z0), p(3, z0), p(2, z0)));
    m
}

fn by_entry(mesh: &[Triangle]) -> Vec<super::Hole> {
    let mut holes = recognize(mesh);
    holes.sort_by(|a, b| b.entry_z.total_cmp(&a.entry_z));
    holes
}

/// The reported bracket: two coaxial D12 eyes with an open gap between
/// them, the solid going on to Z -98.75 elsewhere.
#[test]
fn coaxial_eyes_over_an_open_gap_stay_separate_and_unresolved() {
    let mut mesh = eye(38.75, 51.25);
    mesh.extend(eye(-47.262, -31.75));
    mesh.extend(body(-98.75, 51.25));
    let holes = by_entry(&mesh);
    assert_eq!(holes.len(), 2, "two eyes, two holes: {holes:?}");
    for (h, (top, low)) in holes.iter().zip([(51.25, 38.75), (-31.75, -47.262)]) {
        assert!((h.entry_z - top).abs() < 1e-3 && (h.floor_z - low).abs() < 1e-3, "{h:?}");
        assert!(!h.through, "a local exit above the part bottom is not through: {h:?}");
        assert_eq!(floor_state(&mesh, h), FloorState::Unresolved, "{h:?}");
        assert!((h.radius - BORE_R).abs() < 0.05);
    }
}

/// A genuinely blind bore, flat-bottomed or with a drill point, reads a
/// confirmed floor; a bore to the part bottom reads through.
#[test]
fn blind_bore_reads_a_confirmed_floor() {
    for tip in [10.0, 10.0 - BORE_R * 31f64.to_radians().tan()] {
        let mut mesh = ring_walls(&circle(0.0, 0.0, EYE_R, N), 0.0, 20.0);
        mesh.extend(ring_walls(&circle_cw(0.0, 0.0, BORE_R, N), 10.0, 20.0));
        mesh.extend(annulus(BORE_R, EYE_R, 20.0, true));
        mesh.extend(floor_cap(10.0, tip));
        mesh.extend(disc(EYE_R, 0.0, false));
        let holes = recognize(&mesh);
        assert_eq!(holes.len(), 1, "tip {tip}: {holes:?}");
        assert!(!holes[0].through);
        assert_eq!(floor_state(&mesh, &holes[0]), FloorState::Confirmed, "tip {tip}");
    }
    let mesh = eye(0.0, 20.0);
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1);
    assert_eq!(floor_state(&mesh, &holes[0]), FloorState::Through);
}

/// Solid right below the local exit, across a 2 mm air gap: the floor
/// is not confirmed, and the drill stops at the wall end - no
/// breakthrough runs into the next feature.
#[test]
fn downstream_obstruction_is_not_drilled_into() {
    let mut mesh = eye(38.75, 51.25);
    // A coaxial plate R20, Z 26.75..36.75, its top 2 mm under the exit.
    mesh.extend(ring_walls(&circle(0.0, 0.0, 20.0, N), 26.75, 36.75));
    mesh.extend(disc(20.0, 36.75, true));
    mesh.extend(disc(20.0, 26.75, false));
    mesh.extend(body(-98.75, 51.25));
    let holes = recognize(&mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert!(!h.through, "{h:?}");
    assert!((h.floor_z - 38.75).abs() < 1e-3, "{h:?}");
    assert_eq!(floor_state(&mesh, &h), FloorState::Unresolved);

    let tool = drill_tool(12.0);
    let mut p = params(&tool, &holes);
    p.clearance_z = 70.0;
    p.r_z = 55.0;
    let Ok(t) = drill(&p) else {
        panic!("drill of a blind record must generate");
    };
    let deepest = t.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(deepest >= h.floor_z - 1e-9, "deepest {deepest} past the wall end {}", h.floor_z);
    assert!(deepest > 36.75, "the plate top at 36.75 is never reached: {deepest}");
}
