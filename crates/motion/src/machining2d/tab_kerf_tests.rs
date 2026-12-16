//! #2768 (second review of #2705, round 2): a NaN in the read of the two
//! cuts beside a tab. `core` skips a piece of the tab line only for no
//! length or no window; a NaN length or span never drops a piece in
//! silence: `kerf_gap` reads it as a touch (0), so `tab_clear` holds the
//! loop by name. The operation is not refused: a held loop is safe.

use super::*;

fn pts(v: &[(f64, f64)]) -> Vec<Point2> {
    v.iter().map(|&(x, y)| Point2::new(x, y)).collect()
}

/// A tab line 10 long on the X axis; the cut after it leaves its end and
/// comes back along the tab 5 away (a return run that cuts into the core:
/// under the tool diameter 6).
fn line() -> Vec<Point2> {
    pts(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0)])
}

fn after() -> Vec<Point2> {
    pts(&[(10.0, 0.0), (20.0, 0.0), (20.0, 5.0), (-10.0, 5.0)])
}

#[test]
fn a_finite_return_run_reads_its_distance_to_the_core() {
    let g = kerf_gap(&after(), &line(), true, false, 6.0);
    assert!((g - 5.0).abs() < 1e-9, "{g}");
}

#[test]
fn a_nan_on_the_tab_line_or_the_cut_reads_as_a_touch() {
    let nan = f64::NAN;
    let mut l = line();
    l[1] = Point2::new(nan, 0.0);
    assert_eq!(kerf_gap(&after(), &l, true, false, 6.0), 0.0, "a NaN on the tab line");
    let mut a = after();
    a[2] = Point2::new(20.0, nan);
    assert_eq!(kerf_gap(&a, &line(), true, false, 6.0), 0.0, "a NaN on the cut");
    assert_eq!(kerf_gap(&after(), &line(), true, false, nan), 0.0, "a NaN tool diameter");
}

#[test]
fn core_drops_no_piece_for_a_nan_span() {
    // A NaN window keeps the whole piece (`f64::max` and `min` keep the
    // number): more is read, never less.
    let c = core(&line(), f64::NAN, f64::NAN, &[], 6.0);
    assert_eq!(c.len(), 2, "{c:?}");
    // A NaN length is not skipped as "no length": its piece is read, and
    // its NaN distance reads as a touch in `kerf_gap`.
    let mut l = line();
    l[1] = Point2::new(f64::NAN, 0.0);
    assert_eq!(core(&l, 3.0, 7.0, &[], 6.0).len(), 2);
}
