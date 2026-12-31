//! Bottom-opening drill-point bores on a part that leans by less than
//! the wall fit accepts.
//! Provenance: original fixtures for the third review of #6789 (#6780);
//! the plate, the bore and the 118° point are ours.

use super::tests::{circle, circle_cw, drill_tool, params, ring_walls};
use super::tests_bottom_bore::{
    annulus, point_fan, point_length, rect_plate_bottom_bore, ringed_point, N,
};
use super::{bottom_opening_note, drill, recognize, recognize_cross};
use crate::geometry::{Point3, Triangle};

/// Turn every vertex about X by `deg`.
fn tilt_x(tris: Vec<Triangle>, deg: f64) -> Vec<Triangle> {
    let (s, c) = deg.to_radians().sin_cos();
    let turn = |p: Point3| Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
    tris.into_iter()
        .map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c)))
        .collect()
}

/// Round plate Z `0..part_z`. A bore of radius `r` opens on the bottom,
/// has a straight wall `h` long and ends in a 118° point.
fn shallow_bottom_bore(r: f64, h: f64, part_z: f64) -> Vec<Triangle> {
    let outer = r + 15.0;
    let mut m = ring_walls(&circle(0.0, 0.0, outer, N), 0.0, part_z);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, r, N), 0.0, h));
    m.extend(annulus(r, outer, 0.0, false));
    m.extend(annulus(0.0, outer, part_z, true));
    m.extend(point_fan(h, h + point_length(r), r));
    m
}

/// No downward hole, one blind cross hole from below, and no cycle.
fn assert_refused_from_the_top(mesh: &[Triangle], part_z: f64, what: &str) {
    let down = recognize(mesh);
    let cross = recognize_cross(mesh);
    assert!(
        down.is_empty(),
        "{what}: a bottom bore is not a downward hole: {down:?}"
    );
    assert_eq!(cross.len(), 1, "{what}: {cross:?}");
    assert!(cross[0].dir.z > 0.5, "{what}: {:?}", cross[0]);
    assert!(
        !cross[0].through,
        "{what}: the point closes the inner end: {:?}",
        cross[0]
    );
    let tool = drill_tool(8.0);
    let mut cycle = params(&tool, &down);
    cycle.r_z = part_z + 2.0;
    cycle.clearance_z = part_z + 10.0;
    assert!(drill(&cycle).is_err(), "{what}: a top-entry cycle came out");
}

/// One leaning bore: radius, straight wall length, plate height, lean.
fn leaning(r: f64, h: f64, part_z: f64, deg: f64) {
    let mesh = tilt_x(shallow_bottom_bore(r, h, part_z), deg);
    let what = format!("D{} H{h} at {deg} deg", r * 2.0);
    assert_refused_from_the_top(&mesh, part_z, &what);
}

/// Review 3 of #6789. The wall fit accepts a lean of `sin <= 2 *
/// FIT_TOL / H`. On a bore wider than it is deep the rim then spreads
/// along the axis by more than `FIT_TOL`, and the point's facets start
/// that far behind the wall end. They still close the bore.
#[test]
fn a_d50_h10_bottom_point_leaning_0_16_deg_is_not_a_through_hole() {
    leaning(25.0, 10.0, 40.0, 0.16);
}

#[test]
fn a_d50_h10_bottom_point_leaning_0_20_deg_is_not_a_through_hole() {
    leaning(25.0, 10.0, 40.0, 0.20);
}

#[test]
fn a_d20_h4_bottom_point_leaning_0_40_deg_is_not_a_through_hole() {
    leaning(10.0, 4.0, 20.0, 0.40);
}

#[test]
fn a_d10_h2_bottom_point_leaning_0_80_deg_is_not_a_through_hole() {
    leaning(5.0, 2.0, 20.0, 0.80);
}

#[test]
fn a_d10_h2_bottom_point_leaning_1_deg_is_not_a_through_hole() {
    leaning(5.0, 2.0, 20.0, 1.0);
}

/// A wall so thin that most of its axial span is the lean of its own
/// rim. The fit bounds nothing there, and the whole span is the margin.
#[test]
fn a_thin_d10_bottom_point_leaning_3_deg_is_not_a_through_hole() {
    leaning(5.0, 0.6, 20.0, 3.0);
}

/// The same bores with no lean keep their verdict.
#[test]
fn a_wide_shallow_bottom_point_on_a_level_part_is_not_a_through_hole() {
    for (r, h, part_z) in [(25.0, 10.0, 40.0), (10.0, 4.0, 20.0), (5.0, 2.0, 20.0)] {
        let what = format!("D{} H{h} level", r * 2.0);
        assert_refused_from_the_top(&shallow_bottom_bore(r, h, part_z), part_z, &what);
    }
}

/// Review 4 of #6789. A long, narrow point: its tip lies many radii
/// past the wall end, and the probes meet it far from the rim. Each
/// included angle, as one fan and cut by rings either way, still
/// closes the bore. The plate stands 10 mm over the tip.
#[test]
fn a_long_narrow_bottom_point_is_not_a_through_hole() {
    let (r, h) = (5.0, 10.0);
    for included in [20.0_f64, 10.0, 5.0, 2.0] {
        let len = r / (included * 0.5).to_radians().tan();
        let part_z = h + len + 10.0;
        let outer = r + 15.0;
        let mut body = ring_walls(&circle(0.0, 0.0, outer, N), 0.0, part_z);
        body.extend(ring_walls(&circle_cw(0.0, 0.0, r, N), 0.0, h));
        body.extend(annulus(r, outer, 0.0, false));
        body.extend(annulus(0.0, outer, part_z, true));
        let caps = [
            ("fan", point_fan(h, h + len, r)),
            ("rings", ringed_point(h, h + len, r, &[0.1, 0.35, 0.6, 0.85], false)),
            ("rings flipped", ringed_point(h, h + len, r, &[0.2, 0.5, 0.9], true)),
        ];
        for (cut, cap) in caps {
            let mut mesh = body.clone();
            mesh.extend(cap);
            let what = format!("{included} deg point, {cut}, tip {len:.1} mm past the wall");
            assert_refused_from_the_top(&mesh, part_z, &what);
        }
    }
}

/// Review 3 of #6789. The bottom face of a 4-corner plate has its
/// vertices at the far corners. A lean under the fit moves them more
/// than `FIT_TOL` off the mouth's height. The face still surrounds the
/// mouth, so the note names the bore.
#[test]
fn a_bottom_bore_in_a_leaning_four_corner_plate_is_named() {
    for (half, deg) in [(20.0, 0.05), (50.0, 0.03), (250.0, 0.005)] {
        let mesh = tilt_x(rect_plate_bottom_bore(half, half, 0.0, 0.0), deg);
        let lift = half * deg.to_radians().sin();
        assert!(lift > 0.017, "the corners must leave the mouth plane: {lift}");
        let cross = recognize_cross(&mesh);
        assert!(recognize(&mesh).is_empty(), "{half} at {deg} deg");
        assert_eq!(cross.len(), 1, "{half} at {deg} deg: {cross:?}");
        assert!(!cross[0].through, "{:?}", cross[0]);
        let note = bottom_opening_note(&mesh, &cross[0]);
        let note = note.unwrap_or_else(|| panic!("{half} at {deg} deg: no note"));
        assert!(note.contains("opens on the bottom"), "{note}");
        assert!(note.contains("cut solid"), "{note}");
    }
}
