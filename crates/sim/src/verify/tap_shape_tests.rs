//! A lower hole of each shape under a round tapped hole (#10189): polygons, a
//! slot, a D, a stepped, a threaded and a leaning one, one off the axis and one
//! that is partly under the tapped hole. The rule: metal inside the wall of the
//! tapped hole never supplies its own excuse. Our own shapes and numbers.

use super::*;
use crate::geometry::Point3;
use std::f64::consts::{PI, TAU};

type P2 = [f64; 2];

/// The outline of a round hole: `n` corners on the radius `r`.
fn round(r: f64, n: usize) -> Vec<P2> {
    (0..n).map(|k| k as f64 * TAU / n as f64).map(|a| [r * a.cos(), r * a.sin()]).collect()
}

/// A polygon hole by its width across flats.
fn flats(across: f64, n: usize) -> Vec<P2> {
    round(across / 2.0 / (PI / n as f64).cos(), n)
}

/// A slot along X, `across` wide, its two ends round.
fn slot(across: f64, half_len: f64) -> Vec<P2> {
    let r = across / 2.0;
    let end = |x: f64, from: f64| (0..=24).map(move |k| from + f64::from(k) * PI / 24.0).map(move |a| [x + r * a.cos(), r * a.sin()]);
    end(half_len, -PI / 2.0).chain(end(-half_len, PI / 2.0)).collect()
}

/// A D: a round hole of radius `r` with one flat at `x = flat`.
fn d_shape(r: f64, flat: f64) -> Vec<P2> {
    let a = (flat / r).acos();
    (0..=90).map(|k| a + (TAU - 2.0 * a) * f64::from(k) / 90.0).map(|a| [r * a.cos(), r * a.sin()]).collect()
}

fn moved(o: &[P2], x: f64) -> Vec<P2> {
    o.iter().map(|p| [p[0] + x, p[1]]).collect()
}

/// The wall between the outline `up` at `hi` and `low` at `lo`.
fn skin(up: &[P2], low: &[P2], hi: f64, lo: f64) -> Vec<Triangle> {
    let at = |o: &[P2], k: usize, z: f64| Point3::new(o[k % o.len()][0], o[k % o.len()][1], z);
    (0..up.len())
        .flat_map(|k| {
            let (a, b, c, d) = (at(low, k, lo), at(up, k, hi), at(up, k + 1, hi), at(low, k + 1, lo));
            [Triangle::new(a, b, c), Triangle::new(a, c, d)]
        })
        .collect()
}

fn wall(o: &[P2], hi: f64, lo: f64) -> Vec<Triangle> {
    skin(o, o, hi, lo)
}

/// The same hole drawn with leaning triangles: the lower corners stand half a
/// side on.
fn leaning_mesh(r: f64, n: usize, off: f64, hi: f64, lo: f64) -> Vec<Triangle> {
    let at = |k: f64, z: f64| Point3::new(off + r * (k * TAU / n as f64).cos(), r * (k * TAU / n as f64).sin(), z);
    (0..n)
        .map(|k| k as f64)
        .flat_map(|k| [Triangle::new(at(k, hi), at(k + 1.0, hi), at(k + 0.5, lo)), Triangle::new(at(k + 0.5, lo), at(k + 1.0, hi), at(k + 1.5, lo))])
        .collect()
}

fn hole(radius: f64, major: f64) -> TappedHole {
    TappedHole { xy: [0.0, 0.0], radius, thread_radius: major, entry_z: 20.0, floor_z: 4.0, bottom_z: 4.0 }
}

fn inside(h: TappedHole, model: &[Triangle]) -> usize {
    inside_the_tapped_wall(&[h], &[model], model).len()
}

/// Red on 40d5f6b22d: the sides of a polygon were read as the mesh of a wider
/// round hole.
#[test]
fn a_polygon_under_a_round_hole_is_a_smaller_hole() {
    // The tapped hole, the major radius of the tap, and widths across flats.
    for (own, major, widths) in [(3.4, 4.0, [6.77, 6.74, 6.7, 6.66]), (3.45, 4.0, [6.87, 6.8, 6.7, 6.68]), (5.25, 6.0, [10.47, 10.3, 10.2, 10.16])] {
        for sides in [48, 96] {
            for n in [6, 8, 10, 12, 16] {
                for across in widths {
                    let mut model = wall(&round(own, sides), 20.0, 12.0);
                    model.extend(wall(&flats(across, n), 12.0, -10.0));
                    for radius in [own, major] {
                        assert!(inside(hole(radius, major), &model) >= 2 * n, "{n} sides, {across} across flats under {own}, record {radius}");
                    }
                    // The record that names the narrow hole taps that one.
                    assert_eq!(inside(hole(across / 2.0, major), &model), 0, "{n} sides, {across} is the record");
                }
            }
        }
    }
}

/// The corners of the polygon on the circle of the tapped hole, or a few
/// microns off it: the finer mesh beside it says what a side can be.
#[test]
fn a_polygon_with_its_corners_on_the_tapped_circle_is_not_its_mesh() {
    for (own, major) in [(1.65, 2.0), (2.1, 2.5), (3.4, 4.0), (5.25, 6.0)] {
        for n in [6, 8, 10, 12, 16] {
            for off in [-0.008, -0.002, 0.0, 0.002, 0.008, 0.012] {
                let model = [wall(&round(own, 96), 20.0, 12.0), wall(&round(own + off, n), 12.0, -10.0)].concat();
                for radius in [own, major] {
                    assert!(inside(hole(radius, major), &model) > 0, "{n} sides, corners at {own} + {off}, record {radius}");
                }
            }
        }
    }
}

/// The tapped hole has the coarse mesh itself. A polygon on its circle, turned,
/// is a different prism; the same prism under a pocket is the hole.
#[test]
fn a_coarse_mesh_of_the_tapped_hole_does_not_excuse_a_polygon() {
    for (own, major) in [(2.585, 3.0), (3.4, 4.0), (5.25, 6.0)] {
        for n in [12, 16] {
            let turned = |by: f64, r: f64| round(r, n).iter().map(|p| [p[0] * by.cos() - p[1] * by.sin(), p[0] * by.sin() + p[1] * by.cos()]).collect::<Vec<P2>>();
            for radius in [own, major] {
                for r in [own - 0.006, own - 0.001, own, own + 0.001, own + 0.006] {
                    let model = [wall(&round(own, n), 20.0, 12.0), wall(&turned(0.1, r), 12.0, -10.0)].concat();
                    assert!(inside(hole(radius, major), &model) > 0, "{n} sides, {own} over {r}, record {radius}");
                }
                let one = [wall(&round(own, n), 20.0, 12.0), wall(&round(own, n), 12.0, -10.0)].concat();
                assert_eq!(inside(hole(radius, major), &one), 0, "{n} sides, one prism, record {radius}");
            }
        }
    }
}

/// Flats that stay behind the sides of a coarse mesh of the tapped hole: the
/// octagon has one flat for each second side of 16, and the D has one.
#[test]
fn a_flat_that_hides_behind_a_coarse_side_is_a_smaller_hole() {
    for (n, low) in [(16, flats(5.116, 8)), (16, d_shape(2.7, 2.558))] {
        let turn = PI / n as f64;
        let spin = |p: &P2| [p[0] * turn.cos() - p[1] * turn.sin(), p[0] * turn.sin() + p[1] * turn.cos()];
        for low in [low.clone(), low.iter().map(spin).collect::<Vec<P2>>()] {
            let model = [wall(&round(2.583, n), 20.0, 12.0), wall(&low, 12.0, -10.0)].concat();
            for radius in [2.583, 3.0] {
                assert!(inside(hole(radius, 3.0), &model) > 0, "{n} sides over {} corners, record {radius}", low.len());
            }
        }
    }
}

/// The two flats of a short slot with their corners on the circle, each as deep
/// as a side of the tapped hole: they go round a small part of it only.
#[test]
fn a_slot_with_the_corners_of_the_tapped_hole_is_a_smaller_hole() {
    for n in [18, 20, 24] {
        let half = PI / n as f64;
        let low = slot(6.8 * half.cos(), 3.4 * half.sin());
        let model = [wall(&round(3.4, n), 20.0, 12.0), wall(&low, 12.0, -10.0)].concat();
        for radius in [3.4, 4.0] {
            assert!(inside(hole(radius, 4.0), &model) > 0, "{n} sides, record {radius}");
        }
    }
}

/// The right job of review 6574631077: M10, 16 sides, 9.366 over 9.252 mm. The
/// sides of the wider hole stand inside the circle, one behind each side of the
/// tapped hole.
#[test]
fn a_wider_hole_with_the_same_coarse_mesh_is_no_smaller_hole() {
    let (wide, own) = (wall(&round(4.683, 16), 20.0, 12.0), wall(&round(4.626, 16), 12.0, -10.0));
    assert_eq!(inside(hole(4.626, 5.0), &[wide, own].concat()), 0);
    let (own, wide) = (wall(&round(4.626, 16), 20.0, 12.0), wall(&round(4.683, 16), 12.0, -10.0));
    assert_eq!(inside(hole(4.626, 5.0), &[own, wide].concat()), 0);
    // The other way round it is a step.
    let step = [wall(&round(4.683, 16), 20.0, 12.0), wall(&round(4.626, 16), 12.0, -10.0)].concat();
    assert_eq!(inside(hole(4.683, 5.0), &step), 32);
}

#[test]
fn a_slot_a_d_and_a_shape_off_the_axis_are_smaller_holes() {
    let upper = |n: usize| wall(&round(3.4, n), 20.0, 12.0);
    let mut lower: Vec<(String, Vec<Triangle>)> = Vec::new();
    for across in [6.77, 6.74, 6.7, 6.66] {
        for len in [0.3, 2.0, 6.0] {
            lower.push((format!("slot {across} long {len}"), wall(&slot(across, len), 12.0, -10.0)));
        }
        lower.push((format!("D with a flat at {}", across / 2.0), wall(&d_shape(3.4, across / 2.0), 12.0, -10.0)));
        lower.push((format!("wider D with a flat at {}", across / 2.0), wall(&d_shape(3.6, across / 2.0), 12.0, -10.0)));
        // One size, or wider, and beside the axis: the near side is inside.
        let off = 3.4 - across / 2.0;
        lower.push((format!("6.8 mm off by {off}"), wall(&moved(&round(3.4, 96), off), 12.0, -10.0)));
        lower.push((format!("7.4 mm off by {}", off + 0.3), wall(&moved(&round(3.7, 96), off + 0.3), 12.0, -10.0)));
    }
    for x in [2.0, 5.0, 6.0] {
        lower.push((format!("partly under, {x} off"), wall(&moved(&round(3.4, 96), x), 12.0, -10.0)));
        lower.push((format!("wide and partly under, {x} off"), wall(&moved(&round(5.0, 64), x), 12.0, -10.0)));
    }
    for (what, low) in lower {
        for sides in [48, 96] {
            for radius in [3.4, 4.0] {
                let model = [upper(sides), low.clone()].concat();
                assert!(inside(hole(radius, 4.0), &model) > 0, "{what} under {sides} sides, record {radius}");
            }
        }
    }
}

#[test]
fn a_stepped_a_threaded_and_a_leaning_lower_hole_are_smaller_holes() {
    let upper = wall(&round(3.4, 96), 20.0, 12.0);
    let with = |low: Vec<Triangle>| [upper.clone(), low].concat();
    let stepped = with([wall(&round(3.6, 96), 12.0, 9.0), wall(&flats(6.7, 6), 9.0, 7.0), wall(&round(3.6, 96), 7.0, -10.0)].concat());
    // Crests at 3.36, roots at 4.0, as sharp cones of 1.25 mm pitch.
    let threaded = with((0..10).flat_map(|k| {
        let z = 12.0 - 1.25 * f64::from(k);
        let (crest, root) = (round(3.36, 96), round(4.0, 96));
        [skin(&root, &crest, z, z - 0.625), skin(&crest, &root, z - 0.625, z - 1.25)].concat()
    }).collect());
    // The lower hole starts at one place with the upper one and leans away.
    let leaning = |by: f64| with(skin(&round(3.4, 96), &moved(&round(3.4, 96), by), 12.0, -10.0));
    for radius in [3.4, 4.0] {
        assert!(inside(hole(radius, 4.0), &stepped) >= 12, "stepped, record {radius}");
        assert!(inside(hole(radius, 4.0), &threaded) > 0, "threaded, record {radius}");
        for by in [0.1, 0.4, 1.5] {
            assert!(inside(hole(radius, 4.0), &leaning(by)) > 0, "leans by {by}, record {radius}");
        }
    }
}

#[test]
fn a_hole_with_a_slight_draft_is_one_wall_in_any_count_of_bands() {
    // 6.85 to 6.80 mm over the length that the tap passes. One straight cone
    // is one hole, and its narrow end is its wall.
    for n in [24, 48, 96] {
        for bands in [1, 2, 3, 6] {
            let r = |k: usize| 3.425 - 0.025 * k as f64 / bands as f64;
            let z = |k: usize| 20.0 - 16.0 * k as f64 / bands as f64;
            for (off, radius) in [0.0, 0.0227].into_iter().flat_map(|o| [3.4, 3.41, 3.425, 4.0].map(|r| (o, r))) {
                let round = |r: f64, n: usize| moved(&round(r, n), off);
                let cone: Vec<_> = (0..bands).flat_map(|k| skin(&round(r(k), n), &round(r(k + 1), n), z(k), z(k + 1))).collect();
                assert_eq!(inside(hole(radius, 4.0), &cone), 0, "{n} sides, {bands} bands, off {off}, record {radius}");
                // A straight smaller hole under it is not a part of the cone.
                let low = [cone.clone(), wall(&round(3.35, n), 4.0, -10.0)].concat();
                let deep = TappedHole { bottom_z: 0.0, floor_z: 0.0, ..hole(radius, 4.0) };
                assert_eq!(inside(deep, &low), 2 * n, "{n} sides, {bands} bands over 6.7 mm, record {radius}");
            }
        }
    }
}

#[test]
fn a_round_hole_drawn_with_leaning_triangles_is_one_wall() {
    for n in [16, 24, 48, 96] {
        for off in [0.0, 0.01, 0.02, 0.04] {
            let one = leaning_mesh(3.4, n, off, 20.0, -10.0);
            let two = [leaning_mesh(3.4, n, off, 20.0, 12.0), leaning_mesh(3.35, n, off, 12.0, -10.0)].concat();
            for radius in [3.4, 4.0] {
                assert_eq!(inside(hole(radius, 4.0), &one), 0, "{n} sides, off {off}, record {radius}");
                assert_eq!(inside(hole(radius, 4.0), &two), 2 * n, "{n} sides, off {off}, record {radius}: the step");
            }
        }
    }
}
