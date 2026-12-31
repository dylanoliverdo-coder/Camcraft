//! #9103: the R-plane law's edges, read directly - the turned grid's
//! "no stock here" sentinel (minus infinity) is air and cuts a finite
//! raw height away; an unknown prior (None, NaN) is the raw stock; a
//! non-finite raw height stays and the laws still refuse it; and a
//! refusal names a non-finite top in words, never "-inf".
//! Provenance: our own box fixtures; the issue's own Done means.

use super::top::cut_by;
use super::*;
use crate::geometry::cube;

/// One drill cycle at the origin, R plane `r_z`, mouth `entry_z`.
fn cycle(r_z: f64, entry_z: f64) -> Cycle {
    Cycle {
        kind: CycleKind::Drill,
        xy: Point2::new(0.0, 0.0),
        r_z,
        bottom_z: 2.0,
        entry_z,
        peck: 0.0,
        dwell: 0.0,
        first_move: 0,
        deep: None,
    }
}

/// A slab standing to z `top` under the disk at the origin.
fn slab(top: f64) -> Vec<Triangle> {
    cube(Point3::new(-60.0, -40.0, -10.0), Point3::new(60.0, 40.0, top))
        .facets
        .to_vec()
}

#[test]
fn a_no_stock_prior_is_air_and_cuts_a_finite_height_away() {
    assert_eq!(cut_by(Some(30.0), Some(f64::NEG_INFINITY)), None);
    assert_eq!(cut_by(None, Some(f64::NEG_INFINITY)), None);
    // The disk's stock falls to air: no material stands over it.
    assert_eq!(top_over(&[], &slab(30.0), 0.0, 0.0, 2.0, Some(f64::NEG_INFINITY)), None);
}

#[test]
fn an_air_prior_does_not_cut_a_non_finite_raw_height() {
    let nan = cut_by(Some(f64::NAN), Some(f64::NEG_INFINITY));
    assert!(matches!(nan, Some(z) if z.is_nan()), "{nan:?}");
    assert_eq!(cut_by(Some(f64::INFINITY), Some(f64::NEG_INFINITY)), Some(f64::INFINITY));
}

#[test]
fn an_unknown_prior_is_the_raw_stock() {
    assert_eq!(cut_by(Some(30.0), None), Some(30.0));
    assert_eq!(cut_by(Some(30.0), Some(f64::NAN)), Some(30.0));
    assert_eq!(cut_by(Some(30.0), Some(f64::INFINITY)), Some(30.0));
}

#[test]
fn the_r_plane_is_clear_over_air_but_refused_over_raw_stock() {
    let stock = slab(30.0);
    // #9103: the turned grid reads "no stock here" - air - and the R
    // plane at Z 12 is clear over a disk whose raw stock stands to 30.
    let ok = r_plane_clear(&[], &stock, &cycle(12.0, 12.0), 2.0, Some(f64::NEG_INFINITY));
    assert!(ok.is_ok(), "{ok:?}");
    // An unknown prior (None, NaN) is the raw stock: still refused,
    // with the real top in the text and no "-inf" in it.
    for prior in [None, Some(f64::NAN)] {
        let e = r_plane_clear(&[], &stock, &cycle(12.0, 12.0), 2.0, prior).expect_err("the raw stock stands above R");
        let t = e.to_string();
        assert!(t.contains("R plane Z 12.000"), "{t}");
        assert!(t.contains("stock top Z 30.000"), "{t}");
        assert!(!t.contains("-inf"), "{t}");
    }
}

#[test]
fn a_non_finite_top_is_refused_and_named_in_words() {
    let stock = slab(30.0);
    // A degenerate mouth of plus infinity: the top is plus infinity,
    // the law refuses, and the text names it - never "inf" as a number.
    let e = r_plane_clear(&[], &stock, &cycle(12.0, f64::INFINITY), 2.0, None).expect_err("plus infinity is refused");
    let t = e.to_string();
    assert!(t.contains("part top Z plus infinity"), "{t}");
    assert!(!t.contains("-inf"), "{t}");
    // A not-a-number mouth: refused (the mouth is not a finite
    // number), and no "-inf" in the text.
    let e = r_plane_clear(&[], &stock, &cycle(12.0, f64::NAN), 2.0, None).expect_err("a NaN mouth is refused");
    assert!(!e.to_string().contains("-inf"), "{e}");
}

#[test]
fn a_minus_infinite_mouth_is_refused_and_never_prints_minus_inf() {
    // The stock stands to 30: the stock top is named, the mouth is
    // not printed at all.
    let stock = slab(30.0);
    let e = r_plane_clear(&[], &stock, &cycle(12.0, f64::NEG_INFINITY), 2.0, None).expect_err("refused");
    assert!(!e.to_string().contains("-inf"), "{e}");
    // No stock over the disk: the part top is the mouth itself, minus
    // infinity - named in words, never "-inf".
    let e = r_plane_clear(&[], &[], &cycle(12.0, f64::NEG_INFINITY), 2.0, None).expect_err("refused");
    let t = e.to_string();
    assert!(t.contains("part top Z minus infinity"), "{t}");
    assert!(!t.contains("-inf"), "{t}");
}