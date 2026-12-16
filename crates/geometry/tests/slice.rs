//! Slicer tests: mesh-crossing cycles in, normalized regions out. Goldens
//! are hand-computable prisms; degenerate meshes must error, never panic
//! (Prime Directive).
//!
//! Gate map (M4.4): covers camcraft_geometry::geo2d,
//! camcraft_geometry::geometry.

use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::slice::{self, SliceError};
use camcraft_geometry::geometry::{cube, cylinder, transform_point, Point3, Triangle};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * b.max(1.0).abs()
}

/// Vertical walls of an extruded closed polygon (XY ring, z in [z0, z1]).
/// Caps are irrelevant to an interior slice, so prisms are walls only.
fn prism(poly: &[(f64, f64)], z0: f64, z1: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (x0, y0) = poly[i];
        let (x1, y1) = poly[(i + 1) % n];
        let (a, b) = (Point3::new(x0, y0, z0), Point3::new(x1, y1, z0));
        let (c, d) = (Point3::new(x1, y1, z1), Point3::new(x0, y0, z1));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

#[test]
fn cube_mid_slice_yields_one_exact_loop() {
    let m = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let r = slice::slice(&m.facets, 2.5).expect("interior slice");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0));
    assert!(r.contains(Point2::new(5.0, 5.0)));
    assert!(!r.contains(Point2::new(10.5, 5.0)));
}

#[test]
fn half_open_in_z_top_finds_the_outline_bottom_finds_nothing() {
    // The deliberate asymmetry of the straddle rule, pinned: z-max slices
    // hit (their vertices are "at-or-above"), z-min slices miss.
    let m = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let top = slice::slice(&m.facets, 5.0).expect("z-max is a closed outline");
    assert!(close(top.area(), 100.0));
    let bottom = slice::slice(&m.facets, 0.0).expect("z-min is empty");
    assert!(bottom.is_empty());
}

#[test]
fn plate_with_through_hole_slices_outer_and_hole() {
    let mut facets = prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], 0.0, 3.0);
    facets.extend(prism(&[(8.0, 8.0), (12.0, 8.0), (12.0, 12.0), (8.0, 12.0)], 0.0, 3.0));
    let r = slice::slice(&facets, 1.5).expect("interior slice");
    assert_eq!(r.loops().len(), 2, "outer plus hole, orientation normalized");
    assert!(close(r.area(), 400.0 - 16.0));
    assert!(r.contains(Point2::new(1.0, 1.0)));
    assert!(!r.contains(Point2::new(10.0, 10.0)), "in the hole");
}

#[test]
fn open_sheet_slice_is_refused_not_half_used() {
    let facets = vec![Triangle::new(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(10.0, 0.0, 0.0),
        Point3::new(5.0, 5.0, 10.0),
    )];
    let e = slice::slice(&facets, 5.0);
    assert!(
        matches!(e, Err(SliceError::Open { dangling: 2, .. })),
        "one chord has two dangling ends: {e:?}"
    );
}

#[test]
fn cylinder_slice_is_the_inscribed_polygon() {
    // Same 32-gon the viewport renders and pick reads: chord at mid height.
    let m = cylinder(20.0, 6.0, 32);
    let r = slice::slice(&m.facets, 3.0).expect("interior slice");
    assert_eq!(r.loops().len(), 1);
    let exact = 0.5 * 10.0f64.powi(2) * 32.0 * (2.0 * std::f64::consts::PI / 32.0).sin();
    assert!(close(r.area(), exact), "{} vs {exact}", r.area());
    // Wall triangulation diagonals cross the plane too, so each polygon
    // edge carries a collinear midpoint vertex alongside its corners:
    // radii run from r*cos(pi/32) (edge midpoints) to r (corners).
    for p in r.loops()[0].points() {
        let rad = (p.x * p.x + p.y * p.y).sqrt();
        assert!((9.951..=10.001).contains(&rad), "vertex {p:?} radius {rad}");
    }
}

#[test]
fn l_prism_footprint_unions_its_slices() {
    let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
    let facets = prism(&l, 0.0, 2.0);
    let r = slice::project(&facets, 8).expect("prism projects");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0 - 36.0));
    assert!(r.contains(Point2::new(8.0, 2.0)));
    assert!(!r.contains(Point2::new(7.0, 7.0)), "cutout corner");
}

#[test]
fn repeated_projection_tracks_changed_placement_and_flat_errors() {
    let a = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    let moved = cube(Point3::new(20.0, 0.0, 0.0), Point3::new(30.0, 10.0, 5.0));
    let first = slice::project(&a.facets, 16).expect("first footprint");
    assert_eq!(slice::project(&a.facets, 16).expect("repeat"), first);
    let second = slice::project(&moved.facets, 16).expect("moved footprint");
    assert!(!second.contains(Point2::new(5.0, 5.0)));
    assert!(second.contains(Point2::new(25.0, 5.0)));
    let flat = [Triangle::new(
        Point3::new(0.0, 0.0, 2.0),
        Point3::new(1.0, 0.0, 2.0),
        Point3::new(0.0, 1.0, 2.0),
    )];
    assert_eq!(slice::project(&flat, 16), slice::project(&flat, 16));
}

#[test]
fn figure_eight_section_decomposes_into_lobes() {
    // Two lobes touching along a vertical line: a real (non-manifold
    // contact) solid. Slicing must keep both lobes - the even-odd reading
    // of the crossing - where sketch input would be refused.
    let facets = prism(&[(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)], 0.0, 3.0);
    let r = slice::project(&facets, 4).expect("lobes project");
    assert_eq!(r.loops().len(), 2, "the crossing splits into two lobes");
    assert!(close(r.area(), 2.0), "{}", r.area());
    assert!(r.contains(Point2::new(0.5, 1.0)));
    assert!(r.contains(Point2::new(1.5, 1.0)));
    assert!(!r.contains(Point2::new(1.0, 0.2)), "outside both lobes");
}

#[test]
fn flat_model_and_garbage_are_refused() {
    let sheet = vec![Triangle::new(
        Point3::new(0.0, 0.0, 2.0),
        Point3::new(1.0, 0.0, 2.0),
        Point3::new(0.0, 1.0, 2.0),
    )];
    assert!(matches!(
        slice::project(&sheet, 4),
        Err(SliceError::Flat { .. })
    ));
    assert!(slice::project(&[], 4).map(|r| r.is_empty()).unwrap_or(false));
    assert!(matches!(
        slice::slice(&sheet, f64::NAN),
        Err(SliceError::Invalid(_))
    ));
    let huge = vec![Triangle::new(
        Point3::new(1e13, 0.0, 0.0),
        Point3::new(0.0, 1.0, 1.0),
        Point3::new(1.0, 0.0, 1.0),
    )];
    assert!(matches!(
        slice::slice(&huge, 0.5),
        Err(SliceError::Geo(camcraft_geometry::geo2d::GeoError::OutOfRange))
    ));
    assert!(matches!(
        slice::slice(&[sheet[0], huge[0]][..], 0.5),
        Err(SliceError::Geo(_))
    ));
}

#[test]
fn degenerate_soup_never_panics() {
    // Deterministic LCG soup: zero-area, collinear, dust-scale, grazing
    // heights. Every Ok/Err is fine; a hang or panic fails the run.
    let mut state = 0xDEADBEEFCAFEBABEu64;
    let mut rnd = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 40) as f64 / (1u64 << 24) as f64) - 0.5
    };
    for case in 0..200 {
        let span = match case % 3 {
            0 => 5.0,
            1 => 1e-6,
            _ => 400.0,
        };
        let mut facets = Vec::new();
        for _ in 0..(3 + case % 5) {
            facets.push(Triangle::new(
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
                Point3::new(rnd() * span, rnd() * span, rnd() * span),
            ));
        }
        let _ = slice::slice(&facets, 0.0);
        let _ = slice::slice(&facets, span * 0.5);
        let _ = slice::slice(&facets, -span);
        let _ = slice::project(&facets, 6);
    }
}

/// #241: a closed box whose shared corners are not bit-identical - one
/// wall carries a corner column at x = 10.0000005, its neighbour at
/// 10.0000004 (an imported mesh's sub-micrometre scatter). The two
/// crossing points straddle the 1 um rounding boundary; they are one
/// point, and the slice is the box, not an "open mesh" refusal.
#[test]
fn sub_micrometre_corner_scatter_still_welds_into_a_closed_slice() {
    let (xa, xb) = (10.000_000_5, 10.000_000_4);
    let wall = |p: (f64, f64), q: (f64, f64)| {
        let (a, b) = (Point3::new(p.0, p.1, 0.0), Point3::new(q.0, q.1, 0.0));
        let (c, d) = (Point3::new(q.0, q.1, 5.0), Point3::new(p.0, p.1, 5.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut f = Vec::new();
    f.extend(wall((0.0, 0.0), (xa, 0.0)));
    f.extend(wall((xb, 0.0), (10.0, 10.0)));
    f.extend(wall((10.0, 10.0), (0.0, 10.0)));
    f.extend(wall((0.0, 10.0), (0.0, 0.0)));
    let r = slice::slice(&f, 2.5).expect("a closed box slices closed");
    assert_eq!(r.loops().len(), 1);
    assert!(close(r.area(), 100.0), "area {}", r.area());
    let sil = slice::project(&f, 8).expect("and projects");
    assert!(close(sil.area(), 100.0), "area {}", sil.area());
}

/// The weld tolerance stays a micrometre-scale law: a real 0.1 mm gap in
/// a wall is still an open mesh, refused by name.
#[test]
fn a_tenth_of_a_millimetre_gap_is_still_open() {
    let wall = |p: (f64, f64), q: (f64, f64)| {
        let (a, b) = (Point3::new(p.0, p.1, 0.0), Point3::new(q.0, q.1, 0.0));
        let (c, d) = (Point3::new(q.0, q.1, 5.0), Point3::new(p.0, p.1, 5.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut f = Vec::new();
    f.extend(wall((0.0, 0.0), (9.9, 0.0)));
    f.extend(wall((10.0, 0.0), (10.0, 10.0)));
    f.extend(wall((10.0, 10.0), (0.0, 10.0)));
    f.extend(wall((0.0, 10.0), (0.0, 0.0)));
    assert!(matches!(slice::slice(&f, 2.5), Err(SliceError::Open { .. })));
}

/// #6536: a sharp box rotated 90 degrees so a non-dyadic face lands at `z = 10.1`
/// scatters its four coplanar top corners by +/-1 ULP around `10.1`. Slicing at
/// `10.1` must return the full rectangle (not a sub-polygon torn across a phantom
/// diagonal chord), and slicing a genuinely ULP-scattered bottom face stays empty.
#[test]
fn rotated_box_coplanar_top_face_ulp_scatter_returns_full_outline() {
    let rot = [-0.5, -0.5, -0.5, 0.5];
    let turn = |p: Point3| transform_point(p, Point3::ZERO, rot);
    let m = cube(Point3::ZERO, Point3::new(10.1, 12.3, 17.3));
    let rotated: Vec<Triangle> = m.facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect();

    // Confirm the rotated top face genuinely scatters across 10.1 on both sides.
    let top_zs: Vec<f64> = rotated
        .iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z])
        .filter(|z| (*z - 10.1).abs() < 1e-6)
        .collect();
    assert!(top_zs.iter().any(|&z| z < 10.1) && top_zs.iter().any(|&z| z > 10.1), "expected +/-ULP scatter: {top_zs:?}");

    let top = slice::slice(&rotated, 10.1).expect("scattered top face slices cleanly");
    assert_eq!(top.loops().len(), 1);
    assert!(close(top.area(), 12.3 * 17.3), "expected full area 212.79, got {}", top.area());
    assert!(top.contains(Point2::new(12.0, 17.0)), "far corner must stay inside the top outline");

    // Exact z-min at 0.0 remains empty.
    let bottom = slice::slice(&rotated, 0.0).expect("z-min at 0.0 stays empty");
    assert!(bottom.is_empty(), "z-min must remain empty, got area {}", bottom.area());

    // Genuine +/-ULP scatter on a bottom face (raised box x in [10.1, 20.2]
    // rotated so z-min sits at 10.1): half-open z-min contract still returns empty.
    let raised = cube(Point3::new(10.1, 0.0, 0.0), Point3::new(20.2, 12.3, 17.3));
    let raised_rot: Vec<Triangle> = raised.facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect();
    let bot_zs: Vec<f64> = raised_rot
        .iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z])
        .filter(|z| (*z - 10.1).abs() < 1e-6)
        .collect();
    assert!(bot_zs.iter().any(|&z| z < 10.1) && bot_zs.iter().any(|&z| z > 10.1), "expected +/-ULP scatter on z-min: {bot_zs:?}");
    let scattered_bottom = slice::slice(&raised_rot, 10.1).expect("scattered z-min slices cleanly");
    assert!(scattered_bottom.is_empty(), "scattered z-min must stay empty, got area {}", scattered_bottom.area());

    // Negative control: offsets at the 1e-6 mm material_above scale are never snapped.
    let just_above = slice::slice(&rotated, 10.1 + 1e-6).expect("1e-6 mm above top");
    assert!(just_above.is_empty(), "1e-6 mm above top must stay empty");
    let just_inside = slice::slice(&rotated, 1e-6).expect("1e-6 mm above bottom");
    assert!(close(just_inside.area(), 12.3 * 17.3), "1e-6 mm above bottom must stay full area");
}

/// #6536: a stepped solid whose horizontal shoulder seam at `z = 10.1` scatters
/// its coplanar outer corners by +/-1 ULP across the slice plane still slices
/// to the full lower shoulder outline at `z = 10.1` (and the narrower upper boss
/// 1e-6 mm above it), without tearing the shoulder face or dropping side walls.
#[test]
fn interior_stepped_seam_with_ulp_scatter_returns_full_shoulder_outline() {
    let rot = [-0.5, -0.5, -0.5, 0.5];
    let turn = |p: Point3| transform_point(p, Point3::ZERO, rot);
    let o = [(0.0, 0.0), (12.3, 0.0), (12.3, 17.3), (0.0, 17.3)];
    let i = [(2.0, 2.0), (10.0, 2.0), (10.0, 15.0), (2.0, 15.0)];
    let pt = |x: f64, (y, z): (f64, f64)| turn(Point3::new(x, y, z));
    let mut facets: Vec<Triangle> = Vec::with_capacity(28);
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    };
    // Bottom cap at x = 0 (-X normal) and upper boss cap at x = 20.2 (+X normal).
    quad(pt(0.0, o[0]), pt(0.0, o[3]), pt(0.0, o[2]), pt(0.0, o[1]));
    quad(pt(20.2, i[0]), pt(20.2, i[1]), pt(20.2, i[2]), pt(20.2, i[3]));
    for k in 0..4 {
        let n = (k + 1) % 4;
        // Lower outer walls (x: 0 -> 10.1), shoulder ring (x = 10.1), upper boss walls (x: 10.1 -> 20.2).
        quad(pt(0.0, o[k]), pt(0.0, o[n]), pt(10.1, o[n]), pt(10.1, o[k]));
        quad(pt(10.1, o[k]), pt(10.1, o[n]), pt(10.1, i[n]), pt(10.1, i[k]));
        quad(pt(10.1, i[k]), pt(10.1, i[n]), pt(20.2, i[n]), pt(20.2, i[k]));
    }
    let seam_zs: Vec<f64> = facets
        .iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z])
        .filter(|z| (*z - 10.1).abs() < 1e-6)
        .collect();
    assert!(seam_zs.iter().any(|&z| z < 10.1) && seam_zs.iter().any(|&z| z > 10.1), "expected +/-ULP scatter: {seam_zs:?}");

    let mid = slice::slice(&facets, 10.1).expect("scattered shoulder seam slices cleanly");
    assert_eq!(mid.loops().len(), 1);
    assert!(close(mid.area(), 12.3 * 17.3), "expected full shoulder area 212.79, got {}", mid.area());
    assert!(mid.contains(Point2::new(12.0, 17.0)), "outer shoulder corner must stay inside outline");

    let boss = slice::slice(&facets, 10.1 + 1e-6).expect("upper boss 1e-6 mm above seam slices cleanly");
    assert_eq!(boss.loops().len(), 1);
    assert!(close(boss.area(), 8.0 * 13.0), "expected upper boss area 104.0, got {}", boss.area());
}
