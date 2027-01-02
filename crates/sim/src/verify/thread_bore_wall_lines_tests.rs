//! #10167: a wall of more than one line. The hole's own wall keeps its grant
//! wherever the mesh splits it, and a wider wall past an edge at the entry or
//! at the exit gets none, in each number of rings (#10360).
//!
//! Provenance: clean-room synthetic mesh fixtures over our solid law.

use super::own_wall_tests::{MOUTH, R, body, both_kinds, clean, m3, rings, turn};
use super::*;
use crate::verify::thread_opening::wall::wall_facets;

/// The mesh as a file with two decimals has it.
fn rounded(faces: &[Triangle]) -> Vec<Triangle> {
    let r = |p: Point3| Point3::new((p.x * 100.0).round() / 100.0, (p.y * 100.0).round() / 100.0, (p.z * 100.0).round() / 100.0);
    faces.iter().map(|t| Triangle::new(r(t.a), r(t.b), r(t.c))).collect()
}

/// `profile` with each line in `n` rings.
fn split(profile: &[(f64, f64)], n: usize) -> Vec<(f64, f64)> {
    let mut out = vec![profile[0]];
    for w in profile.windows(2) {
        out.extend(rings(w[0], w[1], n).into_iter().skip(1));
    }
    out
}

/// Review of `ab4b124e50`: straight below, a draft above, a low entry. The
/// split is under, on and over the middle of the span.
#[test]
fn a_draft_over_a_straight_part_is_the_bores_own_wherever_the_mesh_splits_it() {
    for draft in [0.01, 0.02, 0.05] {
        for z in [6.0, 9.0, 10.0, 12.0, 14.0] {
            for n in [1, 2, 7] {
                let faces = body(&split(&[(R + draft, MOUTH), (R, z), (R, 0.0)], n));
                for top in [MOUTH, 19.95, 19.85, 18.0, 15.3] {
                    for b in both_kinds(top, 8.0) {
                        clean(&faces, b, &format!("draft {draft} over {z}, {n} rings, entry {top}"));
                    }
                }
            }
        }
    }
}

#[test]
fn a_draft_both_ways_from_the_middle_is_the_bores_own() {
    for draft in [0.03, 0.05, 0.09] {
        for (mid, end) in [(R, R + draft), (R + draft, R)] {
            for n in [1, 3, 20] {
                let faces = body(&split(&[(end, MOUTH), (mid, 10.0), (end, 0.0)], n));
                for top in [MOUTH, 19.85, 18.0, 15.0] {
                    for b in both_kinds(top, 8.0) {
                        clean(&faces, b, &format!("middle {mid}, end {end}, {n} rings, entry {top}"));
                    }
                }
            }
        }
    }
}

/// Six lines, with edges over the low entry too, and a mesh of two decimals.
#[test]
fn a_wall_of_many_lines_and_a_rounded_mesh_keep_the_grant() {
    let six = [(R + 0.04, MOUTH), (R + 0.02, 18.6), (R + 0.03, 16.9), (R, 12.0), (R + 0.04, 7.0), (R + 0.01, 3.0), (R, 0.0)];
    let one = [(R + 0.05, MOUTH), (R, 0.0)];
    let two = [(R + 0.05, MOUTH), (R, 10.0), (R, 0.0)];
    for (what, profile) in [("six", &six[..]), ("one", &one[..]), ("two", &two[..])] {
        for n in [1, 5, 40] {
            let faces = body(&split(profile, n));
            for (faces, mesh) in [(rounded(&faces), "rounded"), (faces, "exact")] {
                if (what, n, mesh) == ("six", 40, "rounded") {
                    continue; // rings of 0.035 mm: rounded, a facet leans too much to be a wall, on `main` too
                }
                for top in [19.85, 18.0, 15.0] {
                    for b in both_kinds(top, 8.0) {
                        clean(&faces, b, &format!("{what} lines, {n} rings, {mesh}, entry {top}"));
                    }
                }
            }
        }
    }
}

/// The height decides, not the facet: a cone in one facet across the exit keeps
/// the grant in the span and has none under the exit.
#[test]
fn a_facet_across_the_exit_is_granted_in_the_span_only() {
    let b = m3(MOUTH, Some(8.0), None);
    for n in [1, 4, 10] {
        let mut profile = vec![(R, MOUTH)];
        profile.extend(rings((R, 9.0), (R + 0.08, 6.5), n));
        profile.push((R + 0.08, 0.0));
        let faces = body(&profile);
        assert_eq!(turn(&faces, &[b], 8.2, 0.5), Vec::new(), "in the span, {n} rings");
        assert!(!turn(&faces, &[b], 7.0, 0.5).is_empty(), "under the exit, {n} rings");
    }
}

/// #10360: a cone in the span that ends exactly at the entry or the exit, then a
/// wider wall. The thin last ring of many has almost the radius of that wall.
#[test]
fn a_wider_wall_past_a_cone_that_ends_at_the_end_is_refused_in_each_number_of_rings() {
    let r = R + 0.05;
    for n in [1, 2, 4, 5, 10, 20, 40] {
        let mut up = vec![(r, 26.0)];
        up.extend(rings((r, MOUTH), (R, 16.0), n));
        up.push((R, 0.0));
        let mut down = vec![(R, MOUTH)];
        down.extend(rings((R, 12.0), (r, 8.0), n));
        down.push((r, 0.0));
        for (up, down) in [(rounded(&body(&up)), rounded(&body(&down))), (body(&up), body(&down))] {
            for b in both_kinds(MOUTH, 8.0) {
                assert!(!turn(&up, &[b], 20.5, 0.5).is_empty(), "over the entry, {n} rings, {b:?}");
            }
            let b = m3(MOUTH, Some(8.0), None);
            assert!(!turn(&down, &[b], 7.0, 0.5).is_empty(), "under the exit, {n} rings");
        }
    }
}

/// The chosen limit between a draft and a cone, 1 degree, from both sides: over a
/// low entry the line from Z19 to the mouth leans 0.9 or 1.2 degrees.
#[test]
fn a_line_over_a_low_entry_is_a_draft_up_to_one_degree() {
    for (deg, own) in [(0.9_f64, true), (1.2, false)] {
        let faces = body(&[(R + 4.0 * deg.to_radians().tan(), 23.0), (R, 19.0), (R, 0.0)]);
        for b in both_kinds(18.0, 8.0) {
            assert_eq!(turn(&faces, &[b], 19.5, 0.5).is_empty(), own, "{deg} degrees, {b:?}");
            // The mouth face stands on the wall: it is the bore's only with the wall under it.
            let mouth = wall_facets(&faces, &[b]).keys().any(|&i| [faces[i].a, faces[i].b, faces[i].c].iter().all(|p| p.z == 23.0));
            assert_eq!(mouth, own, "the mouth face, {deg} degrees, {b:?}");
        }
    }
}

/// A thin plate: its one line leans 1.15 degrees, and it is the wall of the span.
#[test]
fn a_steeper_line_that_is_the_wall_of_the_span_goes_on_to_the_mouth() {
    for n in [1, 3, 9] {
        let faces = body(&rings((R + 0.09, MOUTH), (R, 15.5), n));
        let b = m3(18.5, Some(15.5), None);
        for (z, flute) in [(16.0, 0.5), (18.2, 0.5), (16.5, 4.0)] {
            assert_eq!(turn(&faces, &[b], z, flute), Vec::new(), "{n} rings, tip {z}");
        }
    }
}

/// Over a low entry the wall goes on to the mouth. A cone there that is steeper
/// than a draft leads into a different feature.
#[test]
fn a_cone_steeper_than_a_draft_over_a_low_entry_is_refused() {
    for n in [1, 3, 12] {
        let mut profile = vec![(R + 0.07, 26.0)];
        profile.extend(rings((R + 0.07, 21.0), (R, MOUTH), n));
        profile.push((R, 0.0));
        let faces = body(&profile);
        for b in both_kinds(18.0, 8.0) {
            assert_eq!(turn(&faces, &[b], 19.0, 0.5), Vec::new(), "under the cone, {n} rings, {b:?}");
            assert!(!turn(&faces, &[b], 22.0, 0.5).is_empty(), "over the cone, {n} rings, {b:?}");
        }
    }
}

/// Second review of `ab4b124e50`: the drafted lower part covers less than half of
/// the span of the thread, and its ring goes on under the exit.
#[test]
fn a_draft_that_crosses_the_exit_is_the_bores_own() {
    for draft in [0.02, 0.05] {
        for z in [15.0, 12.5, 9.0] {
            for n in [1, 2, 7] {
                let faces = body(&split(&[(R, MOUTH), (R, z), (R + draft, 0.0)], n));
                for b in [m3(MOUTH, Some(6.0), None), m3(MOUTH, None, Some(6.0)), m3(MOUTH, Some(3.0), None)] {
                    clean(&faces, b, &format!("draft {draft} under {z}, {n} rings"));
                    for tip in [5.5, 6.0, 8.0] {
                        assert_eq!(turn(&faces, &[b], tip, 1.0), Vec::new(), "draft {draft} under {z}, {n} rings, tip {tip}, {b:?}");
                    }
                }
            }
        }
    }
}

/// A round of radius `rho` at the mouth in `n` rings, over the entry at Z19.
fn round_mouth(rho: f64, n: usize) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = (0..=n).rev().map(|k| {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
        (R + rho * (1.0 - a.cos()), 19.0 + rho * a.sin())
    }).collect();
    p.push((R, 0.0));
    p
}

/// Second review of `ab4b124e50`: the lowest ring of a round is steep and higher
/// than the thread is deep. The round opens over it, a cone does not.
#[test]
fn a_round_at_the_mouth_is_the_mouth() {
    // With a long flute the crests reach a ring that does not touch the wall in the
    // rounds of the second list. That is refused, on `main` too (#10288).
    for (rho, n, long) in [(1.0, 4, true), (1.5, 5, true), (2.0, 5, true), (1.5, 6, false), (2.0, 6, false), (1.23, 9, false), (2.86, 8, false), (2.0, 10, false), (1.0, 20, false), (1.5, 26, false), (2.0, 34, false), (2.5, 50, false)] {
        let faces = body(&round_mouth(rho, n));
        for b in both_kinds(19.0, 8.0) {
            if long {
                clean(&faces, b, &format!("round {rho} in {n} rings"));
            }
            for tip in [18.0, 18.6, 18.7] {
                assert_eq!(turn(&faces, &[b], tip, 0.5), Vec::new(), "round {rho} in {n} rings, tip {tip}, {b:?}");
            }
        }
    }
}

/// The half of a start at the entry: a second body begins 0.2 mm under the declared
/// entry, on the radius of the bore, and goes on far over it. It is no start. Read
/// from the map: the flat faces between the two bodies refuse the cut there too.
#[test]
fn an_upper_body_that_begins_a_little_under_the_entry_is_refused() {
    let mut faces = body(&[(R, 19.8), (R, 0.0)]);
    let own = faces.len();
    faces.extend(body(&[(R + 0.04, 30.0), (R, 19.8)]));
    for b in both_kinds(MOUTH, 8.0) {
        let granted = wall_facets(&faces, &[b]);
        assert!(!granted.is_empty() && granted.keys().all(|i| *i < own), "{b:?}");
        assert!(!turn(&faces, &[b], 19.5, 2.5).is_empty(), "{b:?}");
        assert_eq!(turn(&faces, &[b], 15.0, 2.5), Vec::new(), "in its own span, {b:?}");
    }
}

/// A cone from the entry under a chamfer is no round: its corners are not on one
/// circle that is tangent to the wall. Angles from the axis, in degrees.
#[test]
fn a_cone_under_a_chamfer_is_not_a_round() {
    for (cone, high, chamfer) in [(4.0_f64, 1.0, 45.0_f64), (9.0, 1.8, 45.0), (12.0, 1.8, 60.0), (15.0, 1.8, 45.0), (18.0, 1.2, 45.0), (20.0, 0.8, 60.0), (22.0, 1.2, 45.0), (25.0, 0.8, 45.0)] {
        for n in [1, 3] {
            let wide = high * cone.to_radians().tan();
            let mut profile = vec![(R + wide + chamfer.to_radians().tan(), MOUTH + high + 1.0)];
            profile.extend(rings((R + wide, MOUTH + high), (R, MOUTH), n));
            profile.push((R, 0.0));
            let faces = body(&profile);
            for b in both_kinds(MOUTH - 1.0, 8.0) {
                assert!([19.5, 19.8, 20.1].iter().any(|z| !turn(&faces, &[b], *z, 1.0).is_empty()), "cone {cone} in {n} rings, chamfer {chamfer}, {b:?}");
            }
        }
    }
}

/// The record stands 0.008 mm off the centre of the hole. That is no scatter of a
/// ring: the edge 0.4 mm under the entry is not read as an edge at the entry.
#[test]
fn a_record_off_the_centre_keeps_the_wall_over_a_low_entry() {
    let faces = body(&split(&[(R + 0.05, MOUTH), (R, 15.0), (R, 0.0)], 50));
    for b in both_kinds(15.4, 8.0) {
        clean(&faces, ThreadBore { xy: Point2::new(0.008, 0.0), ..b }, "off the centre");
    }
}

/// The wall is the bore's up to the foot of a steep cone, and not only up to the last
/// ring from which the cone is seen. The straight part is under half of the span.
#[test]
fn a_wall_under_a_steep_cone_is_granted_up_to_its_foot() {
    let mut profile = vec![(R + 0.06, 26.0)];
    profile.extend(rings((R + 0.06, 19.686), (R, 19.0), 10));
    profile.extend(rings((R, 19.0), (R, 12.0), 23).into_iter().skip(1));
    profile.push((R + 0.06, 0.0));
    let faces = body(&profile);
    for b in both_kinds(18.0, 8.0) {
        assert_eq!(turn(&faces, &[b], 18.3, 0.5), Vec::new(), "under the foot, {b:?}");
        assert!(!turn(&faces, &[b], 19.0, 0.5).is_empty(), "in the cone, {b:?}");
    }
}

/// #10247: a blind record whose floor is 2 mm under the exit of the through record at
/// its place. The wider hole under the exit is not joined to the wall of either.
#[test]
fn a_blind_record_with_a_lower_floor_excuses_no_wider_wall_under_the_exit() {
    let step = body(&[(R, MOUTH), (R, 12.0), (R + 0.05, 12.0), (R + 0.05, 0.0)]);
    let both = [m3(MOUTH, Some(12.0), None), m3(MOUTH, None, Some(10.0))];
    assert!(!turn(&step, &both, 11.0, 0.5).is_empty());
    assert_eq!(turn(&body(&[(R, MOUTH), (R, 0.0)]), &both, 11.0, 0.5), Vec::new(), "one straight hole");
}
