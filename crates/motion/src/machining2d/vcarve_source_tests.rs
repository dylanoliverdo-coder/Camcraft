//! The source law of the V-carve (#9097), on parts made in code.
//! Provenance: our own fixtures; no vendor material.

use super::vcarve_source::carving_shape;
use crate::geometry::slice;
use crate::geometry::{Point3, Triangle};

const TOP: f64 = 10.0;

fn quad(f: &mut Vec<Triangle>, q: [Point3; 4]) {
    f.push(Triangle::new(q[0], q[1], q[2]));
    f.push(Triangle::new(q[0], q[2], q[3]));
}

/// Columns on a grid of 4 mm cells from Z0: `rows[j]` is one row of cells,
/// `#` up to Top, `o` up to `low`, `.` no material.
fn columns(rows: &[&str], low: f64) -> Vec<Triangle> {
    let at = |i: i64, j: i64| -> f64 {
        let row = usize::try_from(j).ok().and_then(|j| rows.get(j));
        match row.and_then(|r| usize::try_from(i).ok().and_then(|i| r.as_bytes().get(i))) {
            Some(b'#') => TOP,
            Some(b'o') => low,
            _ => 0.0,
        }
    };
    let p = Point3::new;
    let mut f = Vec::new();
    for (j, row) in (0i64..).zip(rows) {
        for i in 0..row.len() as i64 {
            let h = at(i, j);
            if h == 0.0 {
                continue;
            }
            let (x0, y0) = (i as f64 * 4.0, j as f64 * 4.0);
            let (x1, y1) = (x0 + 4.0, y0 + 4.0);
            quad(&mut f, [p(x0, y0, h), p(x1, y0, h), p(x1, y1, h), p(x0, y1, h)]);
            quad(&mut f, [p(x0, y0, 0.0), p(x0, y1, 0.0), p(x1, y1, 0.0), p(x1, y0, 0.0)]);
            for (n, a, b) in [
                (at(i + 1, j), (x1, y0), (x1, y1)),
                (at(i - 1, j), (x0, y1), (x0, y0)),
                (at(i, j + 1), (x1, y1), (x0, y1)),
                (at(i, j - 1), (x0, y0), (x1, y0)),
            ] {
                if n < h {
                    quad(&mut f, [p(a.0, a.1, n), p(b.0, b.1, n), p(b.0, b.1, h), p(a.0, a.1, h)]);
                }
            }
        }
    }
    f
}

/// A square solid round the Z axis. `profile` is its closed outline as
/// (half width, Z), from the bottom of the outer wall up and inward. A half
/// width of 0 is a point on the axis.
fn turned(profile: &[(f64, f64)]) -> Vec<Triangle> {
    let c = |(r, z): (f64, f64)| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Point3::new(x, y, z));
    let mut f = Vec::new();
    for (i, &p) in profile.iter().enumerate() {
        let q = profile[(i + 1) % profile.len()];
        let (a, b) = (c(p), c(q));
        for k in 0..4 {
            let n = (k + 1) % 4;
            if p.0 > 0.0 {
                f.push(Triangle::new(a[k], a[n], b[n]));
            }
            if q.0 > 0.0 {
                f.push(Triangle::new(a[k], b[n], b[k]));
            }
        }
    }
    f
}

/// A square ring between Z0 and Top: the half widths of the outer wall and
/// of the hole at (Top, Z0). With `apex`, the hole ends in a point there.
fn ring(outer: (f64, f64), hole: (f64, f64), apex: Option<f64>) -> Vec<Triangle> {
    let mut p = vec![(outer.1, 0.0), (outer.0, TOP), (hole.0, TOP)];
    match apex {
        Some(z) => p.extend([(0.0, z), (0.0, 0.0)]),
        None => p.push((hole.1, 0.0)),
    }
    turned(&p)
}

fn judged(f: &[Triangle]) -> Result<(), String> {
    let outline = slice::slice(f, TOP).expect("section at Top");
    assert!(!outline.is_empty(), "the fixture has an outline at Top");
    carving_shape(f, &outline, TOP).map_err(|e| e.to_string())
}

fn refused(f: &[Triangle], words: &str) {
    let why = judged(f).expect_err("an engraved part is refused");
    assert!(why.contains(words) && why.contains("a model of only the letters"), "{why}");
}

#[test]
fn a_model_of_only_letters_is_a_carving_shape() {
    judged(&columns(&["#..", "#..", "###"], 0.0)).expect("an L");
    judged(&columns(&["###", "#.#", "###"], 0.0)).expect("an O");
    judged(&columns(&["###.#", "#.#.#", "###.#"], 0.0)).expect("an O and an I");
}

#[test]
fn letters_with_sloped_walls_are_a_carving_shape() {
    judged(&ring((9.0, 10.0), (3.0, 2.0), None)).expect("draft: wider at the bottom");
    judged(&ring((10.0, 9.0), (2.0, 3.0), None)).expect("undercut: wider at the top");
}

#[test]
fn a_flat_engraving_is_refused_at_each_depth_and_floor_thickness() {
    let l = ["#####", "#o###", "#ooo#", "#####"];
    refused(&columns(&l, 9.8), "flat floor 0.200 mm under Top");
    refused(&columns(&l, 0.3), "flat floor 9.700 mm under Top");
    refused(&columns(&["#####", "#ooo#", "#o#o#", "#ooo#", "#####"], 9.8), "flat floor 0.200 mm");
}

#[test]
fn an_engraving_that_leaves_the_part_or_has_a_through_hole_is_refused() {
    refused(&columns(&["####", "oo##", "####"], 9.8), "flat floor 0.200 mm");
    refused(&columns(&["#####", "#o.o#", "#####"], 9.8), "flat floor 0.200 mm");
}

#[test]
fn letters_that_stand_on_a_plate_are_refused() {
    refused(&columns(&["ooooo", "o#ooo", "o###o", "ooooo"], 8.0), "flat floor 2.000 mm");
}

#[test]
fn an_engraving_with_sloped_walls_and_no_flat_floor_is_refused() {
    refused(&ring((10.0, 10.0), (3.0, 0.0), Some(5.0)), "closes a hole of that outline");
    refused(&ring((10.0, 10.0), (3.0, 0.0), Some(9.9)), "closes a hole of that outline");
}

/// An O engraved as a V groove: its outline has the island of the O in a
/// hole. Each hole is judged alone, so a through hole in the island does not
/// open the groove round it.
#[test]
fn a_v_groove_round_an_island_is_refused_with_and_without_a_hole_in_the_island() {
    let groove = [(10.0, 0.0), (10.0, TOP), (6.0, TOP), (4.5, 8.0), (3.0, TOP)];
    let island = |end: [(f64, f64); 2]| turned(&[&groove[..], &end[..]].concat());
    refused(&island([(0.0, TOP), (0.0, 0.0)]), "closes a hole of that outline");
    refused(&island([(1.0, TOP), (1.0, 0.0)]), "closes a hole of that outline");
}

#[test]
fn a_letter_ring_in_a_letter_ring_is_a_carving_shape() {
    let mut f = ring((9.0, 10.0), (6.0, 5.5), None);
    f.extend(ring((3.0, 3.5), (1.0, 0.5), None));
    judged(&f).expect("two rings, each hole open to the bottom");
}

/// A dip of any depth inside the outline is a hole of it. The same shape is a
/// letter whose sloped hole closes above the bottom: the text says what to do.
#[test]
fn a_dip_that_the_outline_encloses_is_refused_at_each_depth() {
    refused(&columns(&["###", "#o#", "###"], TOP - 0.009), "closes a hole of that outline");
    refused(&ring((9.0, 10.0), (3.0, 0.0), Some(1.0)), "each hole of a letter open to the bottom");
}

#[test]
fn a_corner_in_the_noise_of_the_top_face_is_not_a_floor() {
    judged(&columns(&["#o", "##"], TOP - 0.009)).expect("a corner that is 9 um low");
    refused(&columns(&["#o", "##"], TOP - 0.011), "flat floor 0.011 mm");
}
