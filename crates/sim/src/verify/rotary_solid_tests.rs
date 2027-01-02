//! Pins of the rays' solid stretches (#7667): a slot or keyway along the
//! bar is air to the flute read, the part beside, under and past it is
//! part, and a station whose crossings do not pair up is not judged. The
//! poses are those of posted programs on slotted bars. Our own fixtures;
//! no vendor material.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::verify::rotary_flute::both;
use crate::verify::{Cutter, RotaryAxis, RotaryTurns, Warning};

/// A bar along world X from -4 to 4 with the outline `o` (y, z), open ends.
fn bar(o: &[(f64, f64)]) -> Vec<Triangle> {
    piece(o, -4.0, 4.0)
}

fn piece(o: &[(f64, f64)], x0: f64, x1: f64) -> Vec<Triangle> {
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let sides = o.iter().zip(o.iter().cycle().skip(1));
    sides.flat_map(|(&p, &q)| [Triangle::new(at(x0, p), at(x0, q), at(x1, q)), Triangle::new(at(x0, p), at(x1, q), at(x1, p))]).collect()
}

/// A square bar, flats `h` off the axis, a slot from -`w` to `w` in the
/// top one down to `floor`.
fn slotted(h: f64, w: f64, floor: f64) -> Vec<(f64, f64)> {
    vec![(-h, -h), (h, -h), (h, h), (w, h), (w, floor), (-w, floor), (-w, h), (-h, h)]
}

/// A round bar of radius `r` with a keyway from -`w` to `w` down to `floor`.
fn keyway(r: f64, w: f64, floor: f64) -> Vec<(f64, f64)> {
    let a = (w / r).asin();
    let turn = |k: i32| (a + (std::f64::consts::TAU - 2.0 * a) * f64::from(k) / 96.0).sin_cos();
    let mut o: Vec<_> = (0..=96).map(|k| (r * turn(k).0, r * turn(k).1)).collect();
    o.extend([(-w, floor), (w, floor)]);
    o
}

/// The law on one feed of a ball of radius `r` at the tool axis `a`.
fn pass(part: &[Triangle], r: f64, [from, to]: [[f64; 3]; 2], a: [f64; 3], budget: f64) -> Vec<Warning> {
    let at = |p: [f64; 3]| Point3::new(p[0], p[1], p[2]);
    let m = Move { rotary: None, kind: MoveKind::Feed, from: at(from), to: at(to), feed: Some(300.0), arc: None, axis: Some(a) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let tool = Cutter { radius: r, corner_r: r, tip_angle: 0.0, flute_len: 25.0, shank_radius: r, shank_len: 20.0, holder_radius: r, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None, outline: None };
    both(&RotaryTurns::Letters, &path, &RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] }, (None, part), &tool, budget)
}

/// A ball of 8 mm along the slot of a 15 mm square bar, on the slot's two
/// top edges with 0.010 mm to spare, sunk by `into`.
fn on_the_edges(part: &[Triangle], into: f64) -> Vec<Warning> {
    let z = 5.15923 - into;
    pass(part, 4.0, [[-4.0, 0.62314, z], [-2.0, 0.62314, z]], [0.0, 0.11991, 0.992785], 0.02)
}

fn wide_slot() -> Vec<(f64, f64)> {
    slotted(7.56, 4.7925, 2.933)
}

const GOUGE: [Warning; 1] = [Warning::Gouge { at: 0 }];

#[test]
fn a_cut_in_an_open_slot_is_not_a_cut_into_the_part() {
    // Rotary Parallel along a slot narrower than the ball, Rotary Contour
    // round the end of a slot's floor, and in a round bar's keyway: 0.006
    // to 0.010 mm clear of the part, inside its outermost radius.
    let w = on_the_edges(&bar(&wide_slot()), 0.0);
    assert!(w.is_empty(), "parallel, square bar: {w:?}");
    let w = pass(&bar(&slotted(6.68, 3.051, 2.231)), 1.5, [[-4.98038, 0.26025, 1.89342], [-4.98038, 0.39707, 1.91083]], [0.0, 0.203456, 0.979084], 0.1);
    assert!(w.is_empty(), "contour, square bar: {w:?}");
    let w = pass(&bar(&keyway(14.788, 6.901, 9.188)), 3.0, [[-4.06061, 1.76464, 9.25056], [-4.06061, 2.59882, 9.30794]], [0.0, 0.26892, 0.963163], 0.1);
    assert!(w.is_empty(), "contour, round bar: {w:?}");
}

#[test]
fn a_flute_in_the_slots_edge_wall_or_floor_is_held() {
    // A 3 mm ball that leans in a 5.2 mm keyway: its flute is 0.558 mm
    // into the keyway's top edge, its tip on the floor.
    let part = bar(&keyway(7.567, 2.621, 3.3176));
    assert_eq!(pass(&part, 1.5, [[1.37023, -0.68902, 3.3461], [1.37023, -0.78142, 3.35458]], [0.0, -0.226867, 0.973926], 0.1), GOUGE, "the edge");
    // The wall and the floor of the wide slot, the tool upright: 0.3 mm in.
    let part = bar(&wide_slot());
    let upright = |y: f64, z: f64| pass(&part, 1.0, [[-2.0, y, z], [2.0, y, z]], [0.0, 0.0, 1.0], 0.02);
    assert_eq!(upright(4.0925, 5.0), GOUGE, "the wall");
    assert_eq!(upright(0.0, 2.633), GOUGE, "the floor");
    assert!(upright(3.7825, 2.943).is_empty(), "0.010 mm off both");
    // Past the budget and one step of the rays, the limit of the law.
    assert_eq!(on_the_edges(&part, 0.4), GOUGE, "both edges");
}

#[test]
fn the_stretches_do_not_hang_on_the_facets_winding() {
    let part = bar(&wide_slot());
    let flip = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
    let inward: Vec<_> = part.iter().map(flip).collect();
    let mixed: Vec<_> = part.iter().enumerate().map(|(i, t)| if i % 3 == 0 { flip(t) } else { *t }).collect();
    for part in [inward, mixed] {
        assert!(on_the_edges(&part, 0.0).is_empty());
        assert_eq!(on_the_edges(&part, 0.4), GOUGE);
    }
}

#[test]
fn a_mesh_with_a_hole_is_not_judged_by_the_flute_read() {
    // Without the bottom flat the rays down cross nothing and the others an
    // odd number of facets: which side is part is not known.
    let closed = bar(&wide_slot());
    for into in [0.0, 0.5] {
        assert!(on_the_edges(&closed[2..], into).is_empty(), "{into} mm in");
    }
    assert_eq!(on_the_edges(&closed, 0.5), GOUGE);
}

#[test]
fn a_tool_thinner_than_the_budget_beside_a_wall_is_clear_and_in_it_held() {
    // 0.08 mm wide at a 0.05 mm budget: nothing is left of it when shrunk.
    let part = bar(&slotted(6.68, 3.051, 2.231));
    let at = |y: f64, z: f64| pass(&part, 0.04, [[-1.875, y, z], [2.125, y, z]], [0.0, 0.0, 1.0], 0.05);
    assert!(at(3.0, 2.251).is_empty(), "in the slot, 0.011 mm off its wall");
    assert_eq!(at(3.2, 4.0), GOUGE, "in the bar beside it");
    assert_eq!(at(1.0, 2.1), GOUGE, "0.131 mm into the floor");
    // In the part by less than the budget: 0.030 mm into each.
    assert!(at(3.041, 2.251).is_empty(), "the wall");
    assert!(at(1.0, 2.201).is_empty(), "the floor");
}

#[test]
fn a_thin_tool_sees_the_wall_that_stands_in_the_next_station() {
    // A shoulder at X0.05, 0.05 mm into the station past X0. A tool of
    // 0.2 mm at a 0.2 mm budget goes 0.195 mm into it, over the thin end.
    // The last ray before the wall, X-0.125, stands in the station before.
    let square = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let (big, thin, x) = (square(6.0), square(2.0), 0.05);
    let mut part = piece(&big, -4.0, x);
    part.extend(piece(&thin, x, 4.0));
    let at = |(y, z): (f64, f64)| Point3::new(x, y, z);
    for k in 0..4 {
        let n = (k + 1) % 4;
        part.extend([Triangle::new(at(big[k]), at(big[n]), at(thin[n])), Triangle::new(at(big[k]), at(thin[n]), at(thin[k]))]);
    }
    let along = |x: f64| pass(&part, 0.1, [[x, -1.0, 3.0], [x, 1.0, 3.0]], [0.0, 0.0, 1.0], 0.2);
    assert!(along(-0.045).is_empty(), "0.195 mm into the shoulder: {:?}", along(-0.045));
    assert_eq!(along(-0.375), GOUGE, "0.525 mm into it");
}

#[test]
fn a_thin_tool_through_a_bar_beside_the_axis_is_held() {
    // From the tip at Z2, in the air, straight up the rays through a bar of
    // Z4 to Z6: they come into it at its skin, and are deep further on.
    let over = bar(&[(-3.0, 4.0), (3.0, 4.0), (3.0, 6.0), (-3.0, 6.0)]);
    let up = |y: f64| pass(&over, 0.1, [[-1.875, y, 2.0], [2.125, y, 2.0]], [0.0, 0.0, 1.0], 0.2);
    assert_eq!(up(0.0), GOUGE);
    assert!(up(3.15).is_empty(), "beside it: {:?}", up(3.15));
}

/// A bar milled flat to its centre: the axis lies in its skin.
fn half() -> Vec<Triangle> {
    bar(&[(-6.0, -6.0), (6.0, -6.0), (6.0, 0.0), (-6.0, 0.0)])
}

#[test]
fn a_cut_into_a_flat_at_the_centre_is_held() {
    // Upright, a 2 mm ball beside the axis on the flat Z0.
    let at = |z: f64| pass(&half(), 1.0, [[-2.0, 3.0, z], [2.0, 3.0, z]], [0.0, 0.0, 1.0], 0.02);
    assert!(at(0.01).is_empty(), "0.010 mm over it");
    assert_eq!(at(-0.5), GOUGE, "0.5 mm into it");
}

/// The stretches on the rays at the stations `xs` and the angles `degs`
/// from +Y about the axis, to 0.001 mm.
fn stretches(part: &[Triangle], xs: &[f64], degs: &[f64]) -> Vec<Vec<(f64, f64)>> {
    let ray = |i: usize, j: usize| ([xs[i], 0.0, 0.0], [0.0, degs[j].to_radians().cos(), degs[j].to_radians().sin()]);
    let (p, s) = super::cast(part, vec![(0..part.len()).collect(); xs.len()], degs.len(), ray, [1.0, 0.7, 0.4]);
    let mm = |v: f64| (v * 1e3).round() / 1e3;
    (0..p.len()).map(|k| s.on(k, p[k]).map(|(a, b)| (mm(a), mm(b))).collect()).collect()
}

const AXIS: f64 = f64::NEG_INFINITY;

#[test]
fn the_stretches_of_a_ray_are_the_part_on_it() {
    // Over the floor, through the floor, the slot and the land beside it,
    // and past the slot. tan 60 = 1.7321.
    let part = bar(&slotted(6.0, 2.0, 3.0));
    let got = stretches(&part, &[0.0], &[90.0, 60.0, 30.0]);
    assert_eq!(got, [vec![(AXIS, 3.0)], vec![(AXIS, 3.464), (4.0, 6.928)], vec![(AXIS, 6.928)]]);
    // Two slots with a rib of 0.1 mm between them: the ray up meets the
    // floor and, 0.1 mm wide, the rib without a gap between.
    let rib = [(-6.0, -6.0), (6.0, -6.0), (6.0, 6.0), (3.0, 6.0), (3.0, 3.0), (0.05, 3.0), (0.05, 6.0), (-0.05, 6.0), (-0.05, 3.0), (-3.0, 3.0), (-3.0, 6.0), (-6.0, 6.0)];
    assert_eq!(stretches(&bar(&rib), &[0.0], &[90.0, 80.0]), [vec![(AXIS, 6.0)], vec![(AXIS, 3.046)]]);
    // A bar that does not hold the axis, its slot towards it.
    let off: Vec<_> = slotted(3.0, 1.0, 1.0).iter().map(|&(y, z)| (y, 8.0 - z)).collect();
    assert_eq!(stretches(&bar(&off), &[0.0], &[90.0, 80.0, 0.0]), [vec![(7.0, 11.0)], vec![(5.759, 11.17)], vec![]]);
}

#[test]
fn a_ray_on_an_edge_or_in_a_walls_plane_is_read_from_beside_it() {
    // The bar's corner, the slot's top corners, and a slot whose wall lies
    // in the plane of the ray up: the ray reads one side of the wall.
    let part = bar(&slotted(6.0, 2.0, 3.0));
    let top = (6.0f64 / 2.0).atan().to_degrees();
    for (deg, end) in [(45.0, 8.485), (225.0, 8.485), (top, 6.325), (180.0 - top, 6.325)] {
        let got = stretches(&part, &[0.0], &[deg]);
        assert_eq!(got[0].first().map(|s| s.0), Some(AXIS), "{deg}: {got:?}");
        assert!(got[0].iter().all(|s| s.1 <= end), "{deg}: {got:?}");
    }
    let wall = bar(&[(-6.0, -6.0), (6.0, -6.0), (6.0, 6.0), (3.0, 6.0), (3.0, 3.0), (0.0, 3.0), (0.0, 6.0), (-6.0, 6.0)]);
    let got = stretches(&wall, &[0.0], &[89.0, 90.0, 91.0]);
    assert_eq!((&got[0], &got[2]), (&vec![(AXIS, 3.0)], &vec![(AXIS, 6.001)]));
    assert!(got[1] == [(AXIS, 3.0)] || got[1] == [(AXIS, 6.0)], "{got:?}");
}

#[test]
fn a_ray_that_starts_in_the_skin_is_read_from_beside_it() {
    // Down through the part and up through air, off the flat at the axis.
    let got = stretches(&half(), &[0.5], &[270.0, 240.0, 90.0]);
    assert_eq!(got, [vec![(0.0, 6.0)], vec![(0.0, 6.928)], vec![]]);
}

#[test]
fn only_the_station_with_the_hole_is_left_out() {
    let mut part = piece(&slotted(6.0, 2.0, 3.0), -4.0, 0.0);
    part.extend_from_slice(&piece(&slotted(6.0, 2.0, 3.0), 0.0, 4.0)[2..]);
    let got = stretches(&part, &[-2.0, 2.0], &[90.0, 270.0]);
    assert_eq!(got, [vec![(AXIS, 3.0)], vec![(AXIS, 6.0)], vec![], vec![]]);
}
