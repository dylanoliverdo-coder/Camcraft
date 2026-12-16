//! Pins of the stored-hole solid check (#6853). The parts are 40 x 40 x
//! 12 plates with a square 8 x 8 bore at the centre; only the horizontal
//! facets are written, because the vertical probe never crosses a
//! vertical one.

use super::*;
use crate::geo2d::Point2;

fn rect(z: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> [Triangle; 2] {
    let p = |x, y| Point3::new(x, y, z);
    [Triangle::new(p(x0, y0), p(x1, y0), p(x1, y1)), Triangle::new(p(x0, y0), p(x1, y1), p(x0, y1))]
}

/// The 40 x 40 face at `z` with the 8 x 8 centre square left open.
fn ring(z: f64) -> Vec<Triangle> {
    [rect(z, 0.0, 0.0, 40.0, 16.0), rect(z, 0.0, 24.0, 40.0, 40.0), rect(z, 0.0, 16.0, 16.0, 24.0), rect(z, 24.0, 16.0, 40.0, 24.0)]
        .into_iter()
        .flatten()
        .collect()
}

fn full(z: f64) -> Vec<Triangle> {
    rect(z, 0.0, 0.0, 40.0, 40.0).to_vec()
}

fn centre(z: f64) -> Vec<Triangle> {
    rect(z, 16.0, 16.0, 24.0, 24.0).to_vec()
}

fn hole(x: f64, y: f64, entry_z: f64, floor_z: f64, through: bool) -> Hole {
    Hole { xy: Point2::new(x, y), radius: 4.0, entry_z, floor_z, through, stepped: false }
}

/// One body: the plain read.
fn judge(holes: &[Hole], part: &[Triangle]) -> Result<(), GenError> {
    stored_holes_in_air(holes, part, &[])
}

/// A bore that opens on the bottom face and stops at Z 6, under 6 mm of
/// solid - the part of #6853.
fn bottom_bore() -> Vec<Triangle> {
    [full(12.0), ring(0.0), centre(6.0)].concat()
}

/// The face at `z` over `[x0, x1] x [y0, y1]`, cut on the grid of the
/// bounds and the given probe points: each probe point is a vertex that
/// six facets share (the review probe of #6870).
fn grid_face(z: f64, (x0, y0, x1, y1): (f64, f64, f64, f64), probes: &[(f64, f64)]) -> Vec<Triangle> {
    let axis = |lo: f64, hi: f64, pick: fn(&(f64, f64)) -> f64| {
        let mut v: Vec<f64> = [lo, hi].into_iter().chain(probes.iter().map(pick).filter(|c| (lo..=hi).contains(c))).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    let (xs, ys) = (axis(x0, x1, |p| p.0), axis(y0, y1, |p| p.1));
    let mut f = Vec::new();
    for wx in xs.windows(2) {
        for wy in ys.windows(2) {
            f.extend(rect(z, wx[0], wy[0], wx[1], wy[1]));
        }
    }
    f
}

#[test]
fn a_stored_through_hole_over_a_bottom_bore_is_refused_by_name() {
    let holes = [hole(20.0, 20.0, 6.0, 0.0, true)];
    let err = judge(&holes, &bottom_bore()).expect_err("solid over the bore");
    let text = err.to_string();
    assert!(text.contains("stored hole 1 at (20.000, 20.000)"), "{text}");
    assert!(text.contains("over its entry Z 6.000, from Z 6.000 to Z 12.000"), "{text}");
    assert!(text.contains("detect the holes again"), "{text}");
    assert!(!text.contains("raise Top of Part Z"), "{text}");
}

#[test]
fn a_real_through_hole_passes() {
    let part = [ring(12.0), ring(0.0)].concat();
    assert!(judge(&[hole(20.0, 20.0, 12.0, 0.0, true)], &part).is_ok());
}

#[test]
fn a_real_blind_hole_from_the_top_passes() {
    // Solid 0..4 under the floor is below the hole, not in it.
    let part = [ring(12.0), centre(4.0), full(0.0)].concat();
    assert!(judge(&[hole(20.0, 20.0, 12.0, 4.0, false)], &part).is_ok());
}

#[test]
fn a_hole_entered_by_hand_on_a_blank_top_is_drilled() {
    // The model is the plate; the hole is not modelled. Below the entry
    // the drill cuts the plate, as it always has.
    let part = [full(12.0), full(0.0)].concat();
    assert!(judge(&[hole(6.0, 6.0, 12.0, 0.0, true)], &part).is_ok());
}

#[test]
fn a_hole_entered_under_the_top_of_solid_is_refused_and_names_its_index() {
    let part = [ring(12.0), ring(0.0)].concat();
    let holes = [hole(20.0, 20.0, 12.0, 0.0, true), hole(6.0, 6.0, 6.0, 0.0, true)];
    let text = judge(&holes, &part).expect_err("hole 2 has 6 mm of solid over its mouth").to_string();
    assert!(text.contains("stored hole 2 at (6.000, 6.000)"), "{text}");
    assert!(text.contains("from Z 6.000 to Z 12.000"), "{text}");
}

#[test]
fn a_hole_off_the_part_and_an_empty_solid_have_nothing_to_judge() {
    let part = [ring(12.0), ring(0.0)].concat();
    assert!(judge(&[hole(60.0, 60.0, 12.0, 0.0, true)], &part).is_ok());
    assert!(judge(&[hole(20.0, 20.0, 6.0, 0.0, true)], &[]).is_ok());
}

#[test]
fn an_open_mesh_gives_no_verdict() {
    // One face only: an odd crossing count on every probe.
    assert!(judge(&[hole(6.0, 6.0, 0.0, -2.0, true)], &full(12.0)).is_ok());
}

#[test]
fn a_probe_through_a_cone_tip_vertex_still_reads_the_solid() {
    // The axis meets the shared vertex of four facets (a pyramid roof
    // over the bore): the offset probes see one crossing each.
    let tip = Point3::new(20.0, 20.0, 8.0);
    let c = |x, y| Point3::new(x, y, 6.0);
    let roof = vec![
        Triangle::new(c(16.0, 16.0), c(24.0, 16.0), tip),
        Triangle::new(c(24.0, 16.0), c(24.0, 24.0), tip),
        Triangle::new(c(24.0, 24.0), c(16.0, 24.0), tip),
        Triangle::new(c(16.0, 24.0), c(16.0, 16.0), tip),
    ];
    let part = [full(12.0), ring(0.0), roof].concat();
    let text = judge(&[hole(20.0, 20.0, 6.0, 0.0, true)], &part).expect_err("solid over the tip").to_string();
    assert!(text.contains("to Z 12.000"), "{text}");
}

#[test]
fn two_bodies_are_each_read_as_their_own_solid() {
    // A through-hole plate 0..12 and a second plate 6..18 laid over its
    // hole: counted together the four crossings pair as 0..6 and 12..18
    // (a wrong pairing); counted apart, the first body is air over the
    // mouth and the second body's own run, from the mouth Z 12 to 18, is
    // the one named.
    let low = [ring(12.0), ring(0.0)].concat();
    let high = [full(18.0), full(6.0)].concat();
    let part = [low.clone(), high].concat();
    let bodies = [0..low.len(), low.len()..part.len()];
    let holes = [hole(20.0, 20.0, 12.0, 0.0, true)];
    let text = stored_holes_in_air(&holes, &part, &bodies).expect_err("the upper plate covers the hole").to_string();
    assert!(text.contains("from Z 12.000 to Z 18.000"), "{text}");
}

#[test]
fn a_non_finite_hole_is_left_to_the_cycle_gate() {
    let holes = [hole(f64::NAN, 20.0, 6.0, 0.0, true)];
    assert!(judge(&holes, &bottom_bore()).is_ok());
}

/// The review probe of #6870 on the domain helper: a vertex shared by six
/// facets sits on a probe line. The line reads no count (unsure), never
/// six crossings that pair into zero-length runs.
#[test]
fn a_probe_on_a_shared_vertex_reads_unsure_not_air() {
    let h = hole(20.0, 20.0, 6.0, 0.0, true);
    let probes = stored_probe_points(&h);
    let top = grid_face(12.0, (0.0, 0.0, 40.0, 40.0), &probes);
    let ceiling = grid_face(6.0, (16.0, 16.0, 24.0, 24.0), &probes);
    for &(x, y) in &probes {
        let at_vertex = top.iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.x == x && p.y == y)).count();
        assert_eq!(at_vertex, 6, "the grid puts a six-facet vertex on the probe at ({x}, {y})");
        assert_eq!(column_above(&top, x, y, 6.0), Reading::Unsure);
        assert_eq!(column_above(&ceiling, x, y, 6.0), Reading::Unsure);
    }
    // A clear line through the same fan crosses each face once.
    let part = [top, ceiling].concat();
    assert_eq!(column_above(&part, 20.0 + 0.3, 20.0 + 0.2, 6.0), Reading::Solid(6.0, 12.0));
}

/// The whole review case: top face and bore ceiling cut on a grid that
/// holds all three probe points. No probe is clear, so the hole is
/// refused as not judged; it never passes.
#[test]
fn a_bottom_bore_cut_on_the_probe_grid_is_refused_as_not_judged() {
    let h = hole(20.0, 20.0, 6.0, 0.0, true);
    let probes = stored_probe_points(&h);
    let part =
        [grid_face(12.0, (0.0, 0.0, 40.0, 40.0), &probes), ring(0.0), grid_face(6.0, (16.0, 16.0, 24.0, 24.0), &probes)]
            .concat();
    let text = judge(&[h], &part).expect_err("no probe can judge the solid over the mouth").to_string();
    assert!(text.contains("stored hole 1 at (20.000, 20.000)"), "{text}");
    assert!(text.contains("cannot be judged"), "{text}");
}

/// One probe on a shared vertex, two clear: the clear lines read the
/// solid, and the refusal names it.
#[test]
fn one_unsure_probe_leaves_the_verdict_to_the_clear_ones() {
    let h = hole(20.0, 20.0, 6.0, 0.0, true);
    let probes = stored_probe_points(&h);
    let one = &probes[..1];
    let part = [grid_face(12.0, (0.0, 0.0, 40.0, 40.0), one), ring(0.0), grid_face(6.0, (16.0, 16.0, 24.0, 24.0), one)].concat();
    let text = judge(&[h], &part).expect_err("solid over the mouth").to_string();
    assert!(text.contains("from Z 6.000 to Z 12.000"), "{text}");
}

#[test]
fn a_probe_near_an_edge_is_unsure_and_a_non_finite_facet_is_unsure() {
    let face = full(12.0);
    // The diagonal of `full` runs from (0, 0) to (40, 40).
    assert_eq!(column_above(&face, 10.0, 10.0 + 0.5 * PROBE_CLEAR, 0.0), Reading::Unsure);
    assert_eq!(column_above(&face, 10.0, 10.0 + 10.0 * PROBE_CLEAR, 0.0), Reading::Open);
    let bad = [Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0))];
    assert_eq!(column_above(&bad, 0.2, 0.2, 0.0), Reading::Unsure);
}
