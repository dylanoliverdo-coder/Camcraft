//! #7052: material where the model has no surface, measured against the
//! model's lowest point on a hand-built grid: a 60 x 60 blank, top z 20,
//! 1 mm cells, around a 40 x 40 x 15 part.
//! Provenance: our own arithmetic on the column grid; no vendor material.
//! Gate map: covers camcraft_sim::stock_sim (deviate, off_part).

use camcraft_sim::geometry::{cube, Point3, Triangle};
use camcraft_sim::stock_sim::{deviate, off_part, Dexel};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn part() -> Vec<Triangle> {
    cube(p(-20.0, -20.0, 0.0), p(20.0, 20.0, 15.0)).facets.to_vec()
}

/// The blank faced to the part top (z 15) everywhere.
fn faced(half: f64) -> Dexel {
    let mut d = Dexel::block(-half, -half, half, half, 20.0, 1.0).expect("stock");
    d.cut_chord(p(-100.0, 0.0, 15.0), p(100.0, 0.0, 15.0), 100.0);
    d
}

/// The faced blank with the ring outside the part cut down to `z`.
fn ring_cut_to(z: f64) -> Dexel {
    let mut d = faced(30.0);
    for (a, b) in [((-30.0, 25.0), (30.0, 25.0)), ((-30.0, -25.0), (30.0, -25.0)), ((25.0, -30.0), (25.0, 30.0)), ((-25.0, -30.0), (-25.0, 30.0))] {
        d.cut_chord(p(a.0, a.1, z), p(b.0, b.1, z), 5.0);
    }
    d
}

#[test]
fn the_uncut_ring_is_measured_and_located_off_the_part() {
    let d = faced(30.0);
    // The bug of #7052: the column verdict alone reads clean.
    assert!(deviate(&d, &part(), 0.01).expect("dev").is_clean());
    let o = off_part(&d, &part(), 0.01).expect("off");
    assert!(!o.is_clear());
    assert_eq!(o.floor, Some(0.0));
    assert_eq!(o.cells, 60 * 60 - 40 * 40);
    assert_eq!(o.volume, 2000.0 * 15.0);
    assert_eq!(o.max, 15.0);
    // The first column over the floor, row by row: the blank's corner.
    assert_eq!(o.max_at, Some(p(-29.5, -29.5, 15.0)));
    assert_eq!(o.bounds, Some([-30.0, -30.0, 30.0, 30.0]));
}

#[test]
fn a_ring_cut_to_the_part_bottom_is_clear_and_cuts_no_part() {
    let d = ring_cut_to(0.0);
    assert!(deviate(&d, &part(), 0.01).expect("dev").is_clean(), "the ring cut leaves the part whole");
    let o = off_part(&d, &part(), 0.01).expect("off");
    assert!(o.is_clear(), "{o:?}");
    assert_eq!((o.cells, o.volume, o.max, o.max_at, o.bounds), (0, 0.0, 0.0, None, None));
}

#[test]
fn the_tolerance_is_the_verdicts_own() {
    assert!(off_part(&ring_cut_to(0.005), &part(), 0.01).expect("off").is_clear(), "within tolerance");
    let o = off_part(&ring_cut_to(0.02), &part(), 0.01).expect("off");
    assert_eq!(o.cells, 2000, "over tolerance: every ring column");
    assert!((o.max - 0.02).abs() < 1e-12, "{o:?}");
    assert!(off_part(&ring_cut_to(0.02), &part(), f64::NAN).is_err(), "a tolerance that is not finite is refused");
}

#[test]
fn a_column_under_the_part_is_never_counted() {
    // A blank on the part's own footprint: every column has a part
    // surface, so the per-column verdict owns all of them.
    let o = off_part(&faced(20.0), &part(), 0.01).expect("off");
    assert!(o.is_clear(), "{o:?}");
}

#[test]
fn material_below_the_part_bottom_is_not_counted() {
    // A part raised to z 5..15 over a blank cut to z 3 outside it: the
    // 3 mm left under the part's bottom is a grip, not rest.
    let raised = cube(p(-20.0, -20.0, 5.0), p(20.0, 20.0, 15.0)).facets.to_vec();
    let o = off_part(&ring_cut_to(3.0), &raised, 0.01).expect("off");
    assert!(o.is_clear(), "{o:?}");
    let o = off_part(&ring_cut_to(6.0), &raised, 0.01).expect("off");
    assert_eq!(o.cells, 2000, "1 mm over the part bottom counts");
    assert!((o.max - 1.0).abs() < 1e-12, "{o:?}");
}

#[test]
fn no_model_surface_is_never_clear() {
    let o = off_part(&faced(30.0), &[], 0.01).expect("off");
    assert_eq!(o.floor, None);
    assert!(!o.is_clear(), "nothing judged is not clean");
}
