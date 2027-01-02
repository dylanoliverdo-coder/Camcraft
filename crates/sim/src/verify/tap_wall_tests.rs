//! The unit tests of `tap_wall` (#10189). Our own shapes and numbers.

use super::*;
use crate::geometry::Point3;

/// The wall of a round hole of radius `r` about the origin, `n` sides.
fn ring(r: f64, n: usize, lo: f64, hi: f64) -> Vec<Triangle> {
    let at = |k: usize, z: f64| {
        let a = k as f64 * std::f64::consts::TAU / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    (0..n)
        .flat_map(|k| [Triangle::new(at(k, lo), at(k, hi), at(k + 1, hi)), Triangle::new(at(k, lo), at(k + 1, hi), at(k + 1, lo))])
        .collect()
}

fn hole(radius: f64, floor_z: f64) -> TappedHole {
    TappedHole { xy: [0.0, 0.0], radius, thread_radius: 4.0, entry_z: 20.0, floor_z, bottom_z: -10.0 }
}

fn inside(h: TappedHole, model: &[Triangle]) -> usize {
    inside_the_tapped_wall(&[h], &[model], model).len()
}

#[test]
fn a_smaller_hole_below_or_above_is_not_the_tapped_wall() {
    for (own, other) in [(4.0, 3.5), (3.4, 3.35)] {
        let below: Vec<_> = ring(own, 96, 12.0, 20.0).into_iter().chain(ring(other, 96, -2.0, 12.0)).collect();
        assert_eq!(inside(hole(own, 12.0), &below), 192, "{own} over {other}");
        // A record whose floor was moved down to the bottom of the tap.
        assert_eq!(inside(hole(own, 4.0), &below), 192, "{own} over {other}, floor at the tap's bottom");
        let above: Vec<_> = ring(own, 96, 0.0, 12.0).into_iter().chain(ring(other, 96, 12.0, 20.0)).collect();
        assert_eq!(inside(TappedHole { entry_z: 12.0, ..hole(own, 0.0) }, &above), 192, "{own} under {other}");
    }
}

#[test]
fn a_wall_as_wide_as_the_tapped_one_stays_its_own() {
    // One hole declared at the nominal size and drawn at tap-drill size,
    // its record shorter than its wall.
    let long: Vec<_> = ring(3.4, 96, 12.0, 20.0).into_iter().chain(ring(3.4, 96, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(4.0, 12.0), &long), 0);
    // The same size with other, coarser sides, and a wider hole.
    let coarse: Vec<_> = ring(3.4, 96, 12.0, 20.0).into_iter().chain(ring(3.4, 32, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(3.4, 12.0), &coarse), 0);
    let wide: Vec<_> = ring(3.4, 96, 12.0, 20.0).into_iter().chain(ring(5.0, 96, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(3.4, 12.0), &wide), 0);
    // A stepped record names its narrow bore: the counterbore over it is wider.
    let stepped: Vec<_> = ring(5.0, 96, 12.0, 20.0).into_iter().chain(ring(3.4, 96, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(3.4, 0.0), &stepped), 0);
}

#[test]
fn the_smaller_of_two_holes_is_never_the_tapped_wall() {
    // A record at the nominal radius, or under the two walls, whose span
    // has the two walls: the smaller one is not the thread's.
    for (own, other, radius) in [(3.4, 3.35, 4.0), (3.8, 3.35, 4.0), (3.5, 3.45, 3.4), (3.4, 3.35, 4.3)] {
        let model: Vec<_> = ring(own, 96, 12.0, 20.0).into_iter().chain(ring(other, 96, -2.0, 12.0)).collect();
        for floor in [4.0, -2.0] {
            assert_eq!(inside(hole(radius, floor), &model), 192, "{own} over {other}, record {radius} to {floor}");
        }
    }
    // A counterbore wider than the thread is not threaded: the hole
    // under it is the tapped one.
    let under: Vec<_> = ring(4.5, 96, 12.0, 20.0).into_iter().chain(ring(3.4, 96, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(4.0, 0.0), &under), 0);
}

#[test]
fn a_cross_bore_or_a_steep_cone_does_not_move_the_wall() {
    // A facet of a cross bore: its nearest corner is at 3.7, wider than
    // the 3.4 mm wall and not round about this axis.
    let cross = Triangle::new(Point3::new(3.7, 0.0, 8.0), Point3::new(9.0, 0.0, 8.0), Point3::new(9.0, 0.5, 14.0));
    let crossed: Vec<_> = ring(3.4, 96, 0.0, 20.0).into_iter().chain([cross]).collect();
    assert_eq!(inside(hole(4.0, 0.0), &crossed), 0);
    // 4.0 mm, a cone of 0.5 mm over 6 mm (a lean under WALL_NZ), 3.5 mm.
    let at = |k: usize, r: f64, z: f64| {
        let a = k as f64 * std::f64::consts::TAU / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let cone = (0..96).flat_map(|k| {
        [
            Triangle::new(at(k, 3.5, 6.0), at(k, 4.0, 12.0), at(k + 1, 4.0, 12.0)),
            Triangle::new(at(k, 3.5, 6.0), at(k + 1, 4.0, 12.0), at(k + 1, 3.5, 6.0)),
        ]
    });
    let coned: Vec<_> = ring(4.0, 96, 12.0, 20.0).into_iter().chain(cone).chain(ring(3.5, 96, -2.0, 6.0)).collect();
    assert_eq!(inside(hole(4.0, -2.0), &coned), 384, "the cone and the hole under it");
}

#[test]
fn a_thread_that_the_model_draws_is_refused_at_a_nominal_record_only() {
    // The limit of the decision file: roots at 4.0, crests at 3.325.
    let drawn: Vec<_> = (0..16)
        .flat_map(|k| {
            let z = f64::from(k) * 1.25;
            ring(4.0, 96, z, z + 0.2).into_iter().chain(ring(3.325, 96, z + 0.6, z + 0.9))
        })
        .collect();
    assert_eq!(inside(hole(4.0, 0.0), &drawn), 16 * 192);
    assert_eq!(inside(hole(3.325, 0.0), &drawn), 0);
}

#[test]
fn a_flat_in_a_hole_with_the_same_corners_stands_inside() {
    // An octagon on the same circle: its flats are 0.26 mm nearer.
    let flats: Vec<_> = ring(3.4, 96, 12.0, 20.0).into_iter().chain(ring(3.4, 8, 0.0, 12.0)).collect();
    assert_eq!(inside(hole(3.4, 12.0), &flats), 16);
}

#[test]
fn a_hole_or_a_facet_that_is_not_finite_names_nothing() {
    let model = ring(3.4, 32, 0.0, 20.0);
    assert_eq!(inside(hole(f64::NAN, 0.0), &model), 0);
    let bad = Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 1.0));
    assert!(inside_the_tapped_wall(&[hole(3.4, 0.0)], &[&model], &[bad]).is_empty());
}

/// A cone from radius `up` at `hi` to radius `low` at `lo`.
fn cone(up: f64, low: f64, hi: f64, lo: f64) -> Vec<Triangle> {
    let at = |k: usize, r: f64, z: f64| {
        let a = k as f64 * std::f64::consts::TAU / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    (0..96)
        .flat_map(|k| {
            [
                Triangle::new(at(k, low, lo), at(k, up, hi), at(k + 1, up, hi)),
                Triangle::new(at(k, low, lo), at(k + 1, up, hi), at(k + 1, low, lo)),
            ]
        })
        .collect()
}

#[test]
fn a_steep_cone_of_a_twentieth_does_not_take_the_wall_down_to_the_smaller_hole() {
    // 6.8 over 6.7 mm with a cone between them: it goes in by WALL_SAG only.
    for radius in [3.4, 4.0] {
        let mut model = ring(3.4, 96, 12.0, 20.0);
        model.extend(cone(3.4, 3.35, 12.0, 11.0));
        model.extend(ring(3.35, 96, -2.0, 11.0));
        assert_eq!(inside(hole(radius, 4.0), &model), 384, "record {radius}: the cone and the hole under it");
    }
}

#[test]
fn a_cross_bore_with_a_corner_on_the_declared_radius_is_not_the_wall() {
    // The corner at 4.0 is of the cross bore. The 6.8 mm wall is the hole.
    let cross = Triangle::new(Point3::new(3.4, 0.0, 8.0), Point3::new(4.0, 0.0, 8.0), Point3::new(4.0, 0.0, 9.0));
    let whole: Vec<_> = ring(3.4, 96, 0.0, 20.0).into_iter().chain([cross]).collect();
    assert_eq!(inside(hole(4.0, 0.0), &whole), 0);
    // And it does not take the wall down to a smaller hole.
    let low = Triangle::new(Point3::new(3.35, 0.0, 8.0), Point3::new(4.0, 0.0, 8.0), Point3::new(4.0, 0.0, 9.0));
    let mut stepped = ring(3.4, 96, 12.0, 20.0);
    stepped.extend(ring(3.35, 96, 0.0, 12.0));
    stepped.push(low);
    assert_eq!(inside(hole(4.0, 0.0), &stepped), 193, "the smaller hole and the bore into it");
}

#[test]
fn a_corner_on_a_chord_of_a_coarse_hole_is_of_its_wall() {
    // 24 sides: the middle of a side stands 0.029 mm inside the circle, where
    // a cross bore cuts it.
    let mid = 3.4 * (std::f64::consts::PI / 24.0).cos();
    let a = std::f64::consts::PI / 24.0;
    let cut = Triangle::new(Point3::new(3.4, 0.0, 8.0), Point3::new(mid * a.cos(), mid * a.sin(), 9.0), Point3::new(3.4, 0.0, 10.0));
    let model: Vec<_> = ring(3.4, 24, 0.0, 20.0).into_iter().chain([cut]).collect();
    assert_eq!(inside(hole(4.0, 0.0), &model), 0);
    assert_eq!(inside(hole(3.4, 0.0), &model), 0);
}

#[test]
fn a_wider_wall_under_the_end_of_the_tap_names_nothing() {
    // 6.8 mm over a relief of 7.6 mm, with a record at the nominal radius. A
    // tap that stops in the 6.8 mm hole does not see the relief.
    let model: Vec<_> = ring(3.4, 96, 8.0, 20.0).into_iter().chain(ring(3.8, 96, 0.0, 8.0)).collect();
    assert_eq!(inside(TappedHole { bottom_z: 9.0, ..hole(4.0, 0.0) }, &model), 0);
    assert_eq!(inside(TappedHole { bottom_z: 4.0, ..hole(4.0, 0.0) }, &model), 192, "the limit of the decision file");
}
