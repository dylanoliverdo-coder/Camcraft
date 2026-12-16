//! #6168: a stock-covered V-groove on a Rotary Offset part is refused by
//! name, for each groove depth, groove width and bar length (#6381
//! review). The sloping walls of the groove never cover its own floor.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary offset
//! refusal on the unwrapped stock radius, V-groove cover rays).
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: the groove fixture is this crate's own revolve; the
//! refusal words are the app arm's. No vendor material.

use super::rotary_uncut::{control, params, refused, revolve, stock_at};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_offset_developed, rotary_offset_in};

/// Skin r5 with a V-groove between `v0` and `v1`, its single floor
/// station at (`floor_r`, `vf`). Each sloping wall has an outer-radius
/// vertex, so it is not a cover of the floor (#6381 review).
fn v_groove(n_circ: usize, v0: f64, (floor_r, vf): (f64, f64), v1: f64) -> Vec<Triangle> {
    revolve(
        n_circ,
        &[
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, v0),
            (floor_r, vf),
            (5.0, v1),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

#[test]
fn a_narrow_v_groove_is_refused() {
    let part = v_groove(16, 10.0, (3.1, 10.15), 10.3);
    let err = rotary_offset_in(&part, Some(&stock_at(8.0)), &params(8.0), &control())
        .expect_err("stock stands in the narrow V-groove");
    assert!(refused(&err), "{err}");
    assert!(err.ghost().is_some(), "the moves ride the refusal: {err}");
}

#[test]
fn an_asymmetric_or_wider_v_groove_is_refused() {
    for (n, v0, floor, v1) in [
        (16, 10.0, (3.0, 10.05), 10.4),
        (64, 10.0, (3.0, 10.05), 10.4),
        (16, 9.5, (2.5, 10.0), 10.5),
        (32, 9.0, (3.5, 10.6), 11.0),
    ] {
        let err = rotary_offset_in(
            &v_groove(n, v0, floor, v1),
            Some(&stock_at(8.0)),
            &params(8.0),
            &control(),
        )
        .expect_err("stock stands in the V-groove");
        assert!(refused(&err), "{n} segments, V {v0}..{v1}: {err}");
    }
}

/// The refusal of a V-groove is local: it does not depend on the length
/// of the bar around it, nor on how deep or how narrow the groove is
/// (#6381 review). The cover ray of a floor vertex stays inside the
/// groove and under the refusal floor for each class. The floor r4.94 is
/// 0.06 mm under the skin: just past the 0.05 mm that counts as stock.
#[test]
fn a_v_groove_is_refused_for_each_depth_width_and_bar_length() {
    for span in [24.0, 2400.0] {
        for floor_r in [3.1, 4.94] {
            for width in [0.001, 0.1] {
                let part = revolve(
                    16,
                    &[
                        (0.0, 0.0),
                        (5.0, 0.0),
                        (5.0, 10.0),
                        (floor_r, 10.0 + width / 2.0),
                        (5.0, 10.0 + width),
                        (5.0, span),
                        (0.0, span),
                    ],
                );
                let mut p = params(8.0);
                p.top_z = span;
                let case = format!("bar {span}, floor r{floor_r}, groove {width}");
                let err = match rotary_offset_in(&part, Some(&stock_at(8.0)), &p, &control()) {
                    Ok(path) => panic!(
                        "{case}: stock stands in the V-groove, but Ok with {} moves",
                        path.moves.len()
                    ),
                    Err(e) => e,
                };
                assert!(refused(&err), "{case}: {err}");
                assert!(err.ghost().is_some(), "{case}: {err}");
            }
        }
    }
}

/// Extrude a CCW cross-section `(angle deg, radius)` along Z through
/// `stations`, with flat end caps. When `stations` has only the two
/// ends `[0.0, 24.0]`, no mesh vertex sits at an interior station.
fn prism(section: &[(f64, f64)], stations: &[f64]) -> Vec<Triangle> {
    let p = |(a, r): (f64, f64), z: f64| {
        let t = a.to_radians();
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let n = section.len();
    let mut out = Vec::new();
    for w in stations.windows(2) {
        for j in 0..n {
            let (a, b) = (section[j], section[(j + 1) % n]);
            out.push(Triangle::new(p(a, w[0]), p(b, w[0]), p(b, w[1])));
            out.push(Triangle::new(p(a, w[0]), p(b, w[1]), p(a, w[1])));
        }
    }
    let (z0, z1) = (stations[0], stations[stations.len() - 1]);
    for j in 0..n {
        let (a, b) = (section[j], section[(j + 1) % n]);
        out.push(Triangle::new(Point3::new(0.0, 0.0, z0), p(b, z0), p(a, z0)));
        out.push(Triangle::new(Point3::new(0.0, 0.0, z1), p(a, z1), p(b, z1)));
    }
    out
}

fn end_only_v_keyway(floor_r: f64) -> Vec<Triangle> {
    let mut sec = vec![(0.0, floor_r)];
    for i in 0..=32 {
        sec.push((6.0 + 348.0 * i as f64 / 32.0, 5.0));
    }
    prism(&sec, &[0.0, 24.0])
}

/// Full-length V-keyway with vertices only at the end stations (`[0, 24]`).
#[test]
fn an_end_vertices_only_v_keyway_is_refused() {
    for floor_r in [3.0, 4.90] {
        let part = end_only_v_keyway(floor_r);
        let err = rotary_offset_in(&part, Some(&stock_at(8.0)), &params(8.0), &control())
            .expect_err("stock stands in the end-only V-keyway");
        assert!(refused(&err), "floor {floor_r}: {err}");
        assert!(err.ghost().is_some(), "floor {floor_r}: {err}");

        let dev = rotary_offset_developed(&part, Some(&stock_at(8.0)), &params(8.0))
            .expect_err("developed entry refuses the end-only V-keyway");
        assert!(refused(&dev), "floor {floor_r}: {dev}");
    }
}

/// An oblique (helical) full-length V-keyway with vertices only at the
/// end stations (`[0, 24]`) is also refused by name.
#[test]
fn an_end_vertices_only_oblique_v_keyway_is_refused() {
    let mut sec0 = vec![(0.0, 3.0)];
    let mut sec1 = vec![(30.0, 3.0)];
    for i in 0..=32 {
        let a = 6.0 + 348.0 * i as f64 / 32.0;
        sec0.push((a, 5.0));
        sec1.push((a + 30.0, 5.0));
    }
    let p = |(a, r): (f64, f64), z: f64| {
        let t = a.to_radians();
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let n = sec0.len();
    let mut part = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        part.push(Triangle::new(p(sec0[j], 0.0), p(sec0[k], 0.0), p(sec1[k], 24.0)));
        part.push(Triangle::new(p(sec0[j], 0.0), p(sec1[k], 24.0), p(sec1[j], 24.0)));
        part.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), p(sec0[k], 0.0), p(sec0[j], 0.0)));
        part.push(Triangle::new(Point3::new(0.0, 0.0, 24.0), p(sec1[j], 24.0), p(sec1[k], 24.0)));
    }
    let err = rotary_offset_in(&part, Some(&stock_at(8.0)), &params(8.0), &control())
        .expect_err("stock stands in the oblique end-only V-keyway");
    assert!(refused(&err), "{err}");
    assert!(err.ghost().is_some(), "{err}");
}

/// Control: an end-vertices-only V-keyway inside the bore of a plain r5
/// outer tube is covered by the outer wall, so it stays ok.
#[test]
fn an_end_vertices_only_v_bore_tube_stays_ok() {
    let n = 32;
    let p = |a_deg: f64, r: f64, z: f64| {
        let t = a_deg.to_radians();
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let mut inner = vec![(0.0, 2.5)];
    for i in 1..n {
        inner.push((360.0 * i as f64 / n as f64, 3.0));
    }
    let outer: Vec<(f64, f64)> = (0..n).map(|i| (360.0 * i as f64 / n as f64, 5.0)).collect();
    let mut part = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        // Outer cylinder (CCW from outside).
        part.push(Triangle::new(p(outer[j].0, outer[j].1, 0.0), p(outer[k].0, outer[k].1, 0.0), p(outer[k].0, outer[k].1, 24.0)));
        part.push(Triangle::new(p(outer[j].0, outer[j].1, 0.0), p(outer[k].0, outer[k].1, 24.0), p(outer[j].0, outer[j].1, 24.0)));
        // Inner V-bore (inward normal).
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 0.0), p(inner[k].0, inner[k].1, 24.0), p(inner[k].0, inner[k].1, 0.0)));
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 0.0), p(inner[j].0, inner[j].1, 24.0), p(inner[k].0, inner[k].1, 24.0)));
        // Annular end caps at z=0 and z=24.
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 0.0), p(outer[k].0, outer[k].1, 0.0), p(outer[j].0, outer[j].1, 0.0)));
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 0.0), p(inner[k].0, inner[k].1, 0.0), p(outer[k].0, outer[k].1, 0.0)));
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 24.0), p(outer[j].0, outer[j].1, 24.0), p(outer[k].0, outer[k].1, 24.0)));
        part.push(Triangle::new(p(inner[j].0, inner[j].1, 24.0), p(outer[k].0, outer[k].1, 24.0), p(inner[k].0, inner[k].1, 24.0)));
    }
    let path = rotary_offset_in(&part, Some(&stock_at(8.0)), &params(8.0), &control())
        .unwrap_or_else(|e| panic!("covered end-only V-bore is inside r5 outer wall: {e}"));
    assert!(!path.moves.is_empty());
}

/// A stepped shaft windowed strictly to its smaller constant-radius
/// section (`v in [4, 20]`, while the larger `r6` shoulder sits at `[-16, -2]`)
/// has no recess in that window and stays ok.
#[test]
fn a_stepped_shaft_windowed_to_its_smaller_plain_section_stays_ok() {
    let part = revolve(
        16,
        &[
            (0.0, -16.0),
            (6.0, -16.0),
            (6.0, -2.0),
            (5.0, 2.0),
            (5.0, 20.0),
            (0.0, 20.0),
        ],
    );
    let mut p = params(6.0);
    p.stock_to_leave = 0.5;
    p.stepdown = 2.0;
    p.bottom_z = 4.0;
    p.top_z = 20.0;
    let path = rotary_offset_in(&part, Some(&stock_at(10.0)), &p, &control())
        .unwrap_or_else(|e| panic!("plain r5 section in window [4, 20] has no recess: {e}"));
    assert!(!path.moves.is_empty());
}

/// The window boundary sits ON the shoulder station (`v = 4`): the r6
/// shoulder face and the r6 wall only touch the window, so the window's
/// own radius is the plain r5 section's and nothing stands in a recess
/// (#6381 review, probe P4: the closed interval read r6 and refused).
#[test]
fn a_stepped_shaft_windowed_flush_at_its_shoulder_stays_ok() {
    let part = revolve(
        16,
        &[(0.0, -16.0), (6.0, -16.0), (6.0, 4.0), (5.0, 4.0), (5.0, 20.0), (0.0, 20.0)],
    );
    let mut p = params(6.0);
    p.stock_to_leave = 0.5;
    p.stepdown = 2.0;
    p.bottom_z = 4.0;
    p.top_z = 20.0;
    let path = rotary_offset_in(&part, Some(&stock_at(10.0)), &p, &control())
        .unwrap_or_else(|e| panic!("plain r5 section in window [4, 20] has no recess: {e}"));
    assert!(!path.moves.is_empty());
}

/// A shallow r5.8 flat ground through both ends of an r6 bar: the D2
/// tool at stepdown 0.5 cuts no level on the flat while the r6.5 stock
/// stands outside it, so the run refuses by name. The flat's facets have
/// vertices at the end stations only (moved here from `rotary_dflat`).
#[test]
fn a_shallow_through_d_flat_that_no_level_cuts_is_refused() {
    use super::rotary_dflat as dflat;
    let part = dflat::dflat_bar(64, -20.0, 20.0, 0.0, 5.8, None);
    let p = dflat::params(camcraft_motion::machining2d::PocketStrategy::OffsetRings, 2.0, 12.0);
    let st = dflat::stock(6.5, -20.0, 20.0);
    let err = rotary_offset_in(&part, Some(&st), &p, &dflat::control())
        .expect_err("r5.8 through-flat with D2 leaves stock standing and must refuse");
    assert!(refused(&err), "{err}");
}
