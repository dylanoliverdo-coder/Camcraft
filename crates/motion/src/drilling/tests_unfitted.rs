//! #7012: a hole wall that recognition finds but cannot fit is named
//! with its position and residual, never stored and never dropped in
//! silence; fitted holes keep their centres bit for bit.
//! Provenance: our own hole-recognition law (see `recognize.rs`).

use crate::geometry::Triangle;
use super::*;
use super::recognize::FIT_TOL;
use super::tests::{circle_cw, ring_walls};
use super::unfitted::{analyze_noted, Unfitted, NEAR_ROUND};

/// A 20x20x10 plate's outer walls plus `extra`.
fn plate(extra: Vec<Triangle>) -> Vec<Triangle> {
    let mut t = ring_walls(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], 0.0, 10.0);
    t.extend(extra);
    t
}

/// A CW (hole-facing) ellipse of `n` points.
fn ellipse_cw(cx: f64, cy: f64, a: f64, b: f64, n: usize) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * (i as f64) / (n as f64);
            (cx + a * t.cos(), cy + b * t.sin())
        })
        .collect();
    p.reverse();
    p
}

fn notes(t: &[Triangle]) -> Vec<Unfitted> {
    analyze_noted(t).1
}

#[test]
fn an_oval_hole_wall_is_named_not_stored() {
    let t = plate(ring_walls(&ellipse_cw(10.0, 10.0, 5.1, 5.0, 32), 0.0, 10.0));
    let ((axial, cross, rings), miss) = analyze_noted(&t);
    assert!(axial.is_empty() && cross.is_empty() && rings.is_empty(), "{axial:?} {cross:?}");
    assert_eq!(miss.len(), 1, "{miss:?}");
    let m = miss[0];
    assert_eq!(m.axis, 2);
    assert!((m.at.x - 10.0).abs() < 1e-6 && (m.at.y - 10.0).abs() < 1e-6, "{m:?}");
    assert_eq!(m.at.z, 10.0);
    assert!(m.residual > FIT_TOL && m.residual < NEAR_ROUND * m.radius, "{m:?}");
    let note = m.note();
    assert!(note.starts_with("hole at X10.000 Y10.000 Z10.000 (axis Z, about D"), "{note}");
    assert!(note.contains("not fitted: wall residual"), "{note}");
    // The plain readers still store nothing for it.
    assert!(recognize(&t).is_empty() && recognize_cross(&t).is_empty());
}

#[test]
fn a_few_segment_wall_with_one_bad_vertex_is_named() {
    // A 12-segment blind hole whose one vertex sits 0.1 mm out: an
    // asymmetric fan that misses the 0.02 mm limit. (Eight segments
    // meet at 45 degrees, where the weld's angle gate already splits
    // the bent wall, so no hole is read there at all.)
    let mut ring = circle_cw(6.0, 14.0, 3.0, 12);
    ring[3].0 += 0.1;
    let t = plate(ring_walls(&ring, 4.0, 10.0));
    assert!(recognize(&t).is_empty());
    let miss = notes(&t);
    assert_eq!(miss.len(), 1, "{miss:?}");
    assert_eq!(miss[0].at.z, 10.0);
    assert!((miss[0].at.x - 6.0).abs() < 0.1 && (miss[0].at.y - 14.0).abs() < 0.1, "{:?}", miss[0]);
    assert!(miss[0].residual > FIT_TOL, "{:?}", miss[0]);
}

#[test]
fn slots_bosses_and_flat_walls_stay_unnamed() {
    assert!(notes(&plate(Vec::new())).is_empty(), "the plate's outer wall");
    // An oval boss: its wall faces away, so it is no hole at all.
    let mut boss = ring_walls(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)], 0.0, 2.0);
    let mut oval: Vec<(f64, f64)> = ellipse_cw(0.0, 0.0, 5.1, 5.0, 32);
    oval.reverse(); // CCW = outward-facing
    boss.extend(ring_walls(&oval, 2.0, 8.0));
    assert!(notes(&boss).is_empty(), "an oval boss is not a hole");
    // A racetrack slot: far from round, as before not a hole and not named.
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
    track.reverse(); // CW: the slot's walls face its own axis
    let slot = plate(ring_walls(&track, 0.0, 10.0));
    assert!(recognize(&slot).is_empty());
    assert!(notes(&slot).is_empty(), "a slot is not a hole that missed its fit");
    // A 12 x 8 oval pocket: closed and facing in, but far from round
    // (residual over NEAR_ROUND x radius) - a pocket, not a missed hole.
    let pocket = plate(ring_walls(&ellipse_cw(10.0, 10.0, 6.0, 4.0, 48), 0.0, 10.0));
    assert!(recognize(&pocket).is_empty());
    assert!(notes(&pocket).is_empty(), "an oval pocket is not a hole that missed its fit");
    // A round hole that fits is not named either.
    assert!(notes(&plate(ring_walls(&circle_cw(10.0, 10.0, 2.0, 16), 0.0, 10.0))).is_empty());
}

#[test]
fn fitted_holes_keep_their_centres_bit_for_bit() {
    let good = || {
        let mut g = ring_walls(&circle_cw(4.3, 4.7, 1.9, 24), 0.0, 10.0);
        g.extend(ring_walls(&circle_cw(14.1, 13.3, 2.2, 17), 3.5, 10.0));
        g
    };
    let alone = plate(good());
    let mut mixed = plate(good());
    mixed.extend(ring_walls(&ellipse_cw(14.0, 4.0, 2.6, 2.5, 32), 0.0, 10.0));
    let (a, ((b, bc, br), miss)) = (recognize(&alone), analyze_noted(&mixed));
    assert_eq!(miss.len(), 1, "{miss:?}");
    assert!(bc.is_empty() && br.is_empty());
    assert_eq!(a.len(), 2, "{a:?}");
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.xy.x.to_bits(), y.xy.x.to_bits());
        assert_eq!(x.xy.y.to_bits(), y.xy.y.to_bits());
        assert_eq!(x.radius.to_bits(), y.radius.to_bits());
    }
    // `analyze` and `analyze_noted` agree on every hole.
    assert_eq!(format!("{:?}", analyze(&mixed).0), format!("{b:?}"));
}

#[test]
fn the_note_names_position_size_and_reason() {
    let m = Unfitted::of(1, 2, 0, 3.0, -4.25, 7.5, 2.5, 0.04);
    assert_eq!(
        m.note(),
        "hole at X-4.250 Y7.500 Z3.000 (axis Y, about D5.000) not fitted: wall residual 0.040 mm is over 0.020 mm - not in the hole list"
    );
}

#[test]
fn degenerate_input_names_nothing() {
    assert!(notes(&[]).is_empty());
    let nan = f64::NAN;
    let p = crate::geometry::Point3::new(nan, 0.0, 0.0);
    assert!(notes(&[Triangle::new(p, p, p)]).is_empty());
}
