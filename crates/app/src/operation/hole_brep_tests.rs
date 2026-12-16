//! #6594 S2: each arm of the hole-centre refinement, on a made-up cylinder
//! wall (radius 4 mm at (10, 20), Z 0 to 10, 48 sides): the faces answer an
//! exact centre and radius, and every case where they cannot keeps the mesh
//! fit with its reason, the hole unchanged.
//! Provenance: our own pins over our own code.

use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepFace, BrepFaces, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;
use camcraft_geometry::geometry::{Point3, Triangle, quat_from_yaw, transform_point};

use super::hole_brep::{MATCH_MM, refine_rings};
use crate::drilling::Counterbore;
use super::{HoleCentreSource, refine_hole_centres};
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::schema::Location;

const SIDES: usize = 48;

/// The wall of a cylinder of `radius` at (`cx`, `cy`), Z 0 to 10, moved by `loc`.
fn wall(cx: f64, cy: f64, radius: f64, loc: Location) -> Vec<Triangle> {
    wall_z(cx, cy, radius, 0.0, 10.0, loc)
}

/// The same wall from Z `z0` to `z1`.
fn wall_z(cx: f64, cy: f64, radius: f64, z0: f64, z1: f64, loc: Location) -> Vec<Triangle> {
    let at = |i: usize, z: f64| {
        let a = std::f64::consts::TAU * i as f64 / SIDES as f64;
        transform_point(Point3::new(cx + radius * a.cos(), cy + radius * a.sin(), z), loc.pos, loc.rot)
    };
    (0..SIDES)
        .flat_map(|i| {
            let (p, q, r, s) = (at(i, z0), at(i + 1, z0), at(i + 1, z1), at(i, z1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

fn cylinder(origin: [f64; 3], axis: [f64; 3], radius: f64) -> FaceSurface {
    FaceSurface::Cylinder { origin, axis, radius }
}

/// A table of `faces`, the facets split evenly over them in order.
fn table(faces: Vec<FaceSurface>, facets: usize) -> BrepFaces {
    let n = faces.len();
    let per = facets / n;
    BrepFaces {
        ranges: (0..n)
            .map(|i| FacetRange { start: i * per, end: if i + 1 == n { facets } else { (i + 1) * per }, face: u32::try_from(i).unwrap_or(0) })
            .collect(),
        faces: faces.into_iter().map(|surface| BrepFace { surface, forward: true, edges: Vec::new(), body: 0 }).collect(),
        edges: Vec::new(),
        bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..facets, faces: 0..n, edges: 0..0 }],
        chord_mm: 0.005,
    }
}

/// The mesh fit of the wall: a little off, as a fit is.
fn hole() -> Hole {
    Hole { xy: Point2::new(10.003, 19.998), radius: 3.99, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false }
}

fn run(t: Option<&BrepFaces>, facets: &[Triangle], loc: Location) -> (Hole, HoleCentreSource) {
    let mut holes = [hole()];
    let mut sources = refine_hole_centres(&mut holes, t, facets, loc);
    assert_eq!(sources.len(), 1);
    (holes[0], sources.remove(0))
}

fn kept(t: Option<&BrepFaces>, facets: &[Triangle], loc: Location, why: &str) {
    let (h, source) = run(t, facets, loc);
    assert_eq!(h, hole(), "the mesh fit stays as it was");
    match source {
        HoleCentreSource::MeshFit { why: w } => assert!(w.contains(why), "{w:?} names {why:?}"),
        HoleCentreSource::Brep { .. } => panic!("must keep the mesh fit: {why}"),
    }
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];

#[test]
fn a_matching_face_gives_the_exact_centre_and_radius() {
    let facets = wall(10.0, 20.0, 4.0, Location::default());
    let t = table(vec![cylinder([10.0, 20.0, -3.0], [0.0, 0.0, 2.5], 4.0)], facets.len());
    let (h, source) = run(Some(&t), &facets, Location::default());
    assert_eq!(source, HoleCentreSource::Brep { faces: vec![0] });
    assert_eq!((h.xy.x, h.xy.y, h.radius), (10.0, 20.0, 4.0));
    assert_eq!((h.entry_z, h.floor_z, h.through, h.stepped), (10.0, 0.0, true, false), "only the centre and the radius move");
    assert_eq!(source.word(), "brep_face");
    // Faces that agree answer together; their ids come sorted.
    let t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0), cylinder([10.0, 20.0, 5.0], [0.0, 0.0, -1.0], 4.0)], facets.len());
    let (h, source) = run(Some(&t), &facets, Location::default());
    assert_eq!(source, HoleCentreSource::Brep { faces: vec![0, 1] });
    assert_eq!((h.xy.x, h.xy.y), (10.0, 20.0));
}

#[test]
fn a_moved_model_gives_the_centre_in_the_frame_of_its_facets() {
    let loc = Location { pos: Point3::new(100.0, -5.0, 2.0), rot: quat_from_yaw(std::f64::consts::FRAC_PI_2) };
    let facets = wall(10.0, 20.0, 4.0, loc);
    let t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], facets.len());
    let want = transform_point(Point3::new(10.0, 20.0, 0.0), loc.pos, loc.rot);
    assert!((want.x - 80.0).abs() < 1e-9 && (want.y - 5.0).abs() < 1e-9, "a quarter turn and a move: {want:?}");
    let mut holes = [Hole { xy: Point2::new(want.x + 0.004, want.y - 0.003), radius: 4.002, entry_z: 12.0, floor_z: 2.0, through: true, stepped: false }];
    let sources = refine_hole_centres(&mut holes, Some(&t), &facets, loc);
    assert_eq!(sources, vec![HoleCentreSource::Brep { faces: vec![0] }]);
    assert!((holes[0].xy.x - 80.0).abs() < 1e-9 && (holes[0].xy.y - 5.0).abs() < 1e-9, "{:?}", holes[0].xy);
    // The same facets read with the frame left out: no face is where the hole is.
    let mut holes = [Hole { xy: Point2::new(want.x, want.y), radius: 4.0, entry_z: 12.0, floor_z: 2.0, through: true, stepped: false }];
    let sources = refine_hole_centres(&mut holes, Some(&t), &facets, Location::default());
    assert!(matches!(&sources[0], HoleCentreSource::MeshFit { .. }), "{sources:?}");
}

#[test]
fn no_table_or_a_table_of_other_facets_keeps_the_mesh_fit() {
    let facets = wall(10.0, 20.0, 4.0, Location::default());
    kept(None, &facets, Location::default(), "no B-rep face table");
    let t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], facets.len() + 2);
    kept(Some(&t), &facets, Location::default(), "does not tile");
}

#[test]
fn a_face_of_another_size_place_axis_or_height_is_not_the_holes() {
    let facets = wall(10.0, 20.0, 4.0, Location::default());
    let n = facets.len();
    let none = "no cylinder face";
    // Just past the match limit, in radius and in centre.
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 3.99 + MATCH_MM + 1e-4)], n)), &facets, Location::default(), none);
    kept(Some(&table(vec![cylinder([10.003 + MATCH_MM + 1e-4, 19.998, 0.0], UP, 4.0)], n)), &facets, Location::default(), none);
    // A tilted axis is not upright.
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], [1e-6, 0.0, 1.0], 4.0)], n)), &facets, Location::default(), none);
    // Another surface kind.
    kept(Some(&table(vec![FaceSurface::Plane { origin: [0.0; 3], normal: UP }], n)), &facets, Location::default(), none);
    // A face whose facets lie above the hole.
    let high: Vec<Triangle> = facets
        .iter()
        .map(|t| Triangle::new(Point3::new(t.a.x, t.a.y, t.a.z + 20.0), Point3::new(t.b.x, t.b.y, t.b.z + 20.0), Point3::new(t.c.x, t.c.y, t.c.z + 20.0)))
        .collect();
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], n)), &high, Location::default(), none);
}

#[test]
fn a_degenerate_face_or_hole_never_answers() {
    let facets = wall(10.0, 20.0, 4.0, Location::default());
    let n = facets.len();
    let none = "no cylinder face";
    for bad in [
        cylinder([10.0, 20.0, 0.0], [0.0; 3], 4.0),
        cylinder([10.0, 20.0, 0.0], [0.0, 0.0, f64::NAN], 4.0),
        cylinder([10.0, 20.0, 0.0], [0.0, 0.0, f64::INFINITY], 4.0),
        cylinder([f64::NAN, 20.0, 0.0], UP, 4.0),
        cylinder([10.0, 20.0, 0.0], UP, f64::NAN),
        cylinder([10.0, 20.0, 0.0], UP, 0.0),
        cylinder([10.0, 20.0, 0.0], UP, -4.0),
    ] {
        kept(Some(&table(vec![bad], n)), &facets, Location::default(), none);
    }
    let t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], n);
    let mut holes = [Hole { radius: f64::NAN, ..hole() }, Hole { floor_z: 11.0, ..hole() }];
    let sources = refine_hole_centres(&mut holes, Some(&t), &facets, Location::default());
    assert!(sources.iter().all(|s| matches!(s, HoleCentreSource::MeshFit { why } if why.contains("not usable"))), "{sources:?}");
    assert!(holes[0].radius.is_nan() && holes[1].floor_z == 11.0);
    assert!(refine_hole_centres(&mut [], Some(&t), &facets, Location::default()).is_empty());
}

#[test]
fn a_face_off_its_facets_or_faces_that_disagree_keep_the_mesh_fit() {
    // Facets 0.0065 mm outside the face: past the 0.005 mm chord and the
    // 0.001 mm slack, inside the match limit.
    let wide = wall(10.0, 20.0, 4.0065, Location::default());
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], wide.len())), &wide, Location::default(), "does not lie on its facets");
    // 0.0055 mm outside: inside the chord and the slack, so it answers.
    let near = wall(10.0, 20.0, 4.0055, Location::default());
    let (_, source) = run(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], near.len())), &near, Location::default());
    assert_eq!(source, HoleCentreSource::Brep { faces: vec![0] });
    // Two faces on axes 2e-6 mm apart, or of radii 2e-6 mm apart.
    let facets = wall(10.0, 20.0, 4.0, Location::default());
    let n = facets.len();
    let split = "do not agree";
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0), cylinder([10.000_002, 20.0, 0.0], UP, 4.0)], n)), &facets, Location::default(), split);
    kept(Some(&table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0), cylinder([10.0, 20.0, 0.0], UP, 4.000_002)], n)), &facets, Location::default(), split);
}

#[test]
fn a_setup_flip_gives_the_centre_on_the_downward_axis() {
    // Half a turn about X: the axis points down, and Z runs from -10 to 0.
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: [1.0, 0.0, 0.0, 0.0] };
    let facets = wall(10.0, 20.0, 4.0, loc);
    let t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0)], facets.len());
    let mut holes = [Hole { xy: Point2::new(10.004, -19.997), radius: 3.995, entry_z: 0.0, floor_z: -10.0, through: true, stepped: false }];
    let sources = refine_hole_centres(&mut holes, Some(&t), &facets, loc);
    assert_eq!(sources, vec![HoleCentreSource::Brep { faces: vec![0] }]);
    assert!((holes[0].xy.x - 10.0).abs() < 1e-9 && (holes[0].xy.y + 20.0).abs() < 1e-9 && (holes[0].radius - 4.0).abs() < 1e-12, "{:?}", holes[0]);
}

/// The #7092 review: a counterbored hole whose B-rep radius is 0.01 mm off
/// its mesh fit. Its ring follows it, so a Bore still takes the ring.
#[test]
fn a_counterbore_ring_follows_its_refined_hole() {
    let o = Location::default();
    let mut facets = wall_z(10.0, 20.0, 4.0, 0.0, 5.0, o);
    let narrow = facets.len();
    facets.extend(wall_z(10.0, 20.0, 7.0, 5.0, 10.0, o));
    let mut t = table(vec![cylinder([10.0, 20.0, 0.0], UP, 4.0), cylinder([10.0, 20.0, 0.0], UP, 7.0)], facets.len());
    t.ranges = vec![FacetRange { start: 0, end: narrow, face: 0 }, FacetRange { start: narrow, end: facets.len(), face: 1 }];
    let mesh_hole = Hole { xy: Point2::new(10.003, 19.998), radius: 3.99, entry_z: 10.0, floor_z: 0.0, through: true, stepped: true };
    let mesh_ring = Counterbore { xy: Point2::new(10.004, 19.997), radius: 6.99, entry_z: 10.0, floor_z: 5.0, hole_radius: 3.99, at_mouth: true };
    let before = vec![mesh_hole];
    let mut holes = before.clone();
    let sources = refine_hole_centres(&mut holes, Some(&t), &facets, o);
    assert_eq!(sources, vec![HoleCentreSource::Brep { faces: vec![0] }]);
    assert_eq!(holes[0].radius, 4.0);
    // Without the ring's own refinement the Bore would lose the hole.
    let mut stale = holes.clone();
    let (_, left) = super::super::bore_rings::take_rings(&mut stale, &[mesh_ring]);
    assert!(stale.is_empty() && left[0].contains("could not be read"), "{left:?}");
    let mut rings = [mesh_ring];
    refine_rings(&mut rings, &before, &holes, Some(&t), &facets, o);
    assert_eq!((rings[0].xy.x, rings[0].xy.y, rings[0].radius, rings[0].hole_radius), (10.0, 20.0, 7.0, 4.0));
    let (taken, left) = super::super::bore_rings::take_rings(&mut holes, &rings);
    assert_eq!((taken.len(), left.len()), (1, 0), "{left:?}");
    assert_eq!(holes, vec![Hole { xy: Point2::new(10.0, 20.0), radius: 7.0, entry_z: 10.0, floor_z: 5.0, through: false, stepped: false }]);
    // No table: the ring keeps its mesh fit, and its hole is unchanged too.
    let mut rings = [mesh_ring];
    refine_rings(&mut rings, &before, &before, None, &facets, o);
    assert_eq!(rings[0], mesh_ring);
    // A table that does not tile (a face names a body it does not have),
    // although its ranges and surfaces read: the ring keeps its mesh fit.
    t.faces[1].body = 9;
    assert!(!t.tiles(facets.len()));
    let mut rings = [mesh_ring];
    refine_rings(&mut rings, &before, &before, Some(&t), &facets, o);
    assert_eq!(rings[0], mesh_ring);
}
