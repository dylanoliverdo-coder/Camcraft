//! What a jaw meets: a face, a round or an edge, with numbers worked out by hand.

use super::on_a_face;

/// A side read each 0.25 mm from -20 to 20.
fn side(f: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (-80..=80).map(|k| f64::from(k) * 0.25).map(|x| (x, f(x))).collect()
}

fn meets(f: impl Fn(f64) -> f64) -> bool {
    [1e-3, crate::held_stock::TOL].iter().all(|tol| on_a_face(&side(&f), 1.0, *tol) == on_a_face(&side(&f), 1.0, 1e-3)) && on_a_face(&side(&f), 1.0, 1e-3)
}

#[test]
fn a_face_and_a_round_are_met_and_an_edge_is_not() {
    assert!(meets(|_| 30.0));
    // A face 4 mm wide on a boss, and one that ends at the end of the stock.
    assert!(meets(|x| if x.abs() <= 2.0 { 30.0 } else { 20.0 }));
    assert!(on_a_face(&[(0.0, 5.0), (0.5, 5.0), (1.0, 5.0), (1.5, 5.0)], 1.0, 1e-3));
    // A round of 6 mm and of 60 mm.
    for r in [3.0_f64, 30.0] {
        assert!(meets(|x| (r * r - x * x).max(0.0).sqrt()), "radius {r}");
    }
    // The edge of a block that stands at an angle: on one side it falls by the tangent of the
    // angle, on the other side by its inverse.
    for deg in [0.5_f64, 5.0, 30.0, 37.0, 45.0, 60.0, 89.5] {
        let t = deg.to_radians().tan();
        assert!(!meets(|x| 30.0 - if x < 1.0 { (1.0 - x) * t } else { (x - 1.0) / t }), "{deg} degrees");
    }
    // The edge stands at the end of the jaw; two edges with a hollow between them; no stock.
    assert!(!meets(|x| 30.0 - (20.0 - x) * 0.05));
    assert!(!meets(|x| if x.abs() == 5.0 { 30.0 } else { 29.0 }));
    assert!(!on_a_face(&[], 1.0, 1e-3));
}
