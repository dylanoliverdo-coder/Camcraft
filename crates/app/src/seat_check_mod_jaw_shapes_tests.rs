//! The outlines of a round stud and of a plate with bores (#10134). Provenance:
//! our own cases; the figures are worked by hand.

use super::*;

/// Is the point in the convex outline, which goes round against the clock?
fn within(outline: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let mut sides = outline.iter().zip(outline.iter().cycle().skip(1));
    sides.all(|(a, b)| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0) >= -1e-9)
}

/// Twice the area; positive when it goes round against the clock.
fn area2(outline: &[(f64, f64)]) -> f64 {
    outline.iter().zip(outline.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

#[test]
fn a_bar_is_never_less_than_its_circle_and_touches_as_it_does() {
    for r in [0.5, 6.35, 25.0, 60.0] {
        let bar = bar(10.0, r);
        let far = bar.iter().map(|p| (p.0 - 10.0).hypot(p.1)).fold(0.0, f64::max);
        assert!(far >= r && far <= r + SAG + 1e-9, "{r}: a corner at {far}");
        let top = bar.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        assert!((top - r).abs() < 1e-9, "{r}: a flat side at {top}");
    }
}

/// The pieces fill the plate less the two bores, and none of them is in a bore.
#[test]
fn a_plate_is_whole_but_for_its_bores() {
    let pi = std::f64::consts::PI;
    for (x, y, next, r) in [((-50.0, 200.0), (-75.0, 75.0), 150.0, 6.35), ((-60.0, 300.0), (-60.0, 60.0), 200.0, 60.0)] {
        let pieces = bored(x, y, next, r);
        assert!(pieces.iter().all(|p| area2(p) > -1e-9), "each goes round one way");
        let steel: f64 = pieces.iter().map(|p| 0.5 * area2(p)).sum();
        let want = (x.1 - x.0) * (y.1 - y.0) - 2.0 * pi * r * r;
        // The flats of the wall leave at most this much steel in the bores.
        assert!(steel >= want - 1e-6 && steel <= want + 4.0 * pi * r * SAG, "{r}: {steel} for {want}");
        for (px, py, solid) in [(0.0, 0.0, false), (next, 0.9 * r, false), (0.5 * next, 0.0, true), (0.8 * r, -0.8 * r, true)] {
            assert_eq!(pieces.iter().any(|p| within(p, (px, py))), solid, "{r}: at {px}, {py}");
        }
    }
}

/// A jaw in a wide bore is clear, and it is held when its corners go into the wall.
#[test]
fn a_jaw_in_a_wide_bore_is_clear() {
    let plate = Accessory::RotarySubplate {
        length: 100.0,
        width: 40.0,
        thickness: 15.0,
        bore_spacing: 50.0,
        bore_x: 25.0,
        bore_y: 20.0,
        bore_diameter: 20.0,
    };
    let steel = solids_of(&plate, &Location::default()).expect("a kind that is read").expect("a shape");
    // Its corners are on the circle where the half side is 7.071.
    for (half, held) in [(5.0, false), (7.07, false), (7.2, true)] {
        let jaw = Solid::new(&Location::default(), Point3::new(-half, -half, 0.0), Point3::new(half, half, 30.0));
        assert_eq!(steel.iter().any(|s| s.depth_in(&jaw) > crate::held_stock::TOL), held, "{half}");
    }
}
