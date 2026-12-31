//! The cut of a V-carve into the faces of its region (#9229), against the
//! cone law worked by hand.
//! Provenance: our own fixtures; no vendor material.

use super::vcarve_faces::{CarveCone, cut_beside, cut_into};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};

fn cone(angle_deg: f64, depth: f64) -> CarveCone {
    CarveCone::of(angle_deg, 6.0, 10.0, 10.0 - depth).expect("a cone")
}

/// The square from (0, 0) to (`s`, `s`).
fn square(s: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(0.0, 0.0), p(s, 0.0), p(s, s), p(0.0, s)]).expect("a loop")]).expect("a region")
}

/// The four walls of the square, `run` wide in XY, from Z 10 to Z 10 - `depth`.
fn walls(s: f64, run: f64, depth: f64) -> Vec<Triangle> {
    let (o, i) = ([(0.0, 0.0), (s, 0.0), (s, s), (0.0, s)], [(run, run), (s - run, run), (s - run, s - run), (run, s - run)]);
    let (hi, lo) = (|p: (f64, f64)| Point3::new(p.0, p.1, 10.0), |p: (f64, f64)| Point3::new(p.0, p.1, 10.0 - depth));
    (0..4)
        .flat_map(|k| {
            let n = (k + 1) % 4;
            [Triangle::new(hi(o[k]), hi(o[n]), lo(i[n])), Triangle::new(hi(o[k]), lo(i[n]), lo(i[k]))]
        })
        .collect()
}

/// A pyramid in the middle of the square, `half` wide on each side.
fn pyramid(s: f64, half: f64, foot: f64, crest: f64) -> Vec<Triangle> {
    let m = s / 2.0;
    let c = [(m - half, m - half), (m + half, m - half), (m + half, m + half), (m - half, m + half)];
    let p = |k: usize| Point3::new(c[k % 4].0, c[k % 4].1, foot);
    (0..4).map(|k| Triangle::new(p(k), p(k + 1), Point3::new(m, m, crest))).collect()
}

fn run_of(deg: f64) -> f64 {
    1.0 / deg.to_radians().tan()
}

/// The flank of a 90 degree cone is 45 degrees: at the distance 1 from the
/// edge it is 1 mm deep, and the wall of `deg` is there `tan(deg)` deep.
#[test]
fn a_wall_flatter_than_the_flank_is_cut_and_a_steeper_one_is_not() {
    for deg in [31.0_f64, 35.0, 40.0] {
        let want = 1.0 - deg.to_radians().tan();
        let got = cut_into(&walls(4.0, run_of(deg), 1.0), &square(4.0), &cone(90.0, 1.0)).expect("judged").expect("a cut");
        assert!((got - want).abs() < 0.006, "{deg}: {got} for {want}");
    }
    for deg in [45.0, 46.0, 60.0, 89.0] {
        let got = cut_into(&walls(4.0, run_of(deg), 1.0), &square(4.0), &cone(90.0, 1.0)).expect("judged");
        assert_eq!(got, None, "{deg}");
    }
    // The flank of a 120 degree cone is 30 degrees from flat.
    let got = cut_into(&walls(4.0, run_of(31.0), 1.0), &square(4.0), &cone(120.0, 1.0)).expect("judged");
    assert_eq!(got, None, "a wider V-bit follows the wall");
}

/// The face is as steep as the flank, but it stands away from the edge.
#[test]
fn a_ridge_away_from_the_edge_is_cut_down_to_the_floor() {
    let ridge = pyramid(12.0, 2.0, 7.9, 9.9);
    let got = cut_into(&ridge, &square(12.0), &cone(90.0, 2.1)).expect("judged").expect("a cut");
    assert!((got - 2.0).abs() < 0.006, "{got}");
    // The height of the cone limits the cut: 6 mm wide at 150 degrees is 0.804 mm.
    let got = cut_into(&ridge, &square(12.0), &cone(150.0, 2.1)).expect("judged").expect("a cut");
    assert!((got - (0.803_85 - 0.1)).abs() < 0.006, "{got}");
    // Outside the region it is not cut.
    let away = ridge.iter().map(|t| {
        let to = |p: Point3| Point3::new(p.x + 12.0, p.y, p.z);
        Triangle::new(to(t.a), to(t.b), to(t.c))
    });
    assert_eq!(cut_into(&away.collect::<Vec<_>>(), &square(12.0), &cone(90.0, 2.1)).expect("judged"), None);
}

/// A flat ring round the square, from `gap` to `gap` + 4 beside it, at `z`.
fn ring(s: f64, gap: f64, z: f64) -> Vec<Triangle> {
    let at = |g: f64| [(-g, -g), (s + g, -g), (s + g, s + g), (-g, s + g)].map(|(x, y)| Point3::new(x, y, z));
    let (i, o) = (at(gap), at(gap + 4.0));
    (0..4)
        .flat_map(|k| {
            let n = (k + 1) % 4;
            [Triangle::new(o[k], o[n], i[n]), Triangle::new(o[k], i[n], i[k])]
        })
        .collect()
}

/// The flank of a 90 degree cone goes 1 mm out for each 1 mm over Top, and it
/// ends at the radius of 3 mm.
#[test]
fn land_over_top_beside_the_region_is_cut_by_the_flank() {
    let cut = |faces: &[Triangle], angle: f64| cut_beside(faces, &square(4.0), &cone(angle, 1.0)).expect("judged");
    for (gap, z, want) in [(0.0, 10.2, 0.2), (0.0, 12.0, 2.0), (0.5, 12.0, 1.5), (2.5, 20.0, 7.5)] {
        let got = cut(&ring(4.0, gap, z), 90.0).expect("a cut");
        assert!((got - want).abs() < 0.006, "{gap} {z}: {got} for {want}");
    }
    // At Top, past the flank, and past the radius.
    for (gap, z) in [(0.0, 10.0), (0.5, 10.4), (3.1, 20.0)] {
        assert_eq!(cut(&ring(4.0, gap, z), 90.0), None, "{gap} {z}");
    }
    // A wider V-bit goes out farther: 1.732 mm for each 1 mm.
    let got = cut(&ring(4.0, 0.5, 10.4), 120.0).expect("a cut");
    assert!((got - (0.4 - 0.5 / 3.0_f64.sqrt())).abs() < 0.006, "{got}");
}

/// Faces that lean out of the region like the flank, or more, are not cut. The
/// same faces are cut when they are steeper.
#[test]
fn a_face_that_leans_out_like_the_flank_is_not_cut() {
    let lean = |deg: f64| -> Vec<Triangle> {
        let to = |p: Point3| {
            let out = (-p.x).max(p.x - 4.0).max(-p.y).max(p.y - 4.0).max(0.0);
            Point3::new(p.x, p.y, 10.0 + out * deg.to_radians().tan())
        };
        ring(4.0, 0.0, 0.0).iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect()
    };
    for deg in [30.0, 45.0] {
        assert_eq!(cut_beside(&lean(deg), &square(4.0), &cone(90.0, 1.0)).expect("judged"), None, "{deg}");
    }
    let got = cut_beside(&lean(60.0), &square(4.0), &cone(90.0, 1.0)).expect("judged").expect("a cut");
    assert!((got - 3.0 * (3.0_f64.sqrt() - 1.0)).abs() < 0.02, "{got}");
}

/// The highest cut is inside the facet, where two edges are equally near: no
/// corner of the facet shows it. A plane 0.5 mm under Top, over the square.
#[test]
fn a_cut_in_the_middle_of_one_large_facet_is_found() {
    let p = |x: f64, y: f64| Point3::new(x, y, 9.5);
    let plane = [Triangle::new(p(-10.0, -10.0), p(30.0, -10.0), p(2.0, 30.0))];
    let got = cut_into(&plane, &square(4.0), &cone(90.0, 3.0)).expect("judged").expect("a cut");
    assert!((got - 1.5).abs() < 0.006, "{got}");
}

/// A face over Top is cut by the part of the cone under Top only, and a face
/// that goes on over Top beside the region is not cut.
#[test]
fn a_face_that_goes_over_top_beside_the_region_is_not_cut() {
    let p = Point3::new;
    let beside = [Triangle::new(p(0.0, 0.0, 10.0), p(0.0, 4.0, 10.0), p(-1.0, 2.0, 11.0))];
    assert_eq!(cut_into(&beside, &square(4.0), &cone(90.0, 1.0)).expect("judged"), None);
    let over = pyramid(12.0, 2.0, 11.0, 12.0);
    let got = cut_into(&over, &square(12.0), &cone(90.0, 1.0)).expect("judged").expect("a cut");
    assert!((got - 1.0).abs() < 0.006, "{got}");
}

/// The outline is a round of `n` chords, and the wall under it has its lower
/// corners at the middle of the chords, `run` farther in and 1 mm down.
fn round(n: usize, run: f64) -> (Region, Vec<Triangle>) {
    let at = |r: f64, k: f64| {
        let a = k * std::f64::consts::TAU / n as f64;
        (r * a.cos(), r * a.sin())
    };
    let hi = |k: usize| at(4.0, k as f64);
    let rim = (0..n).map(|k| Point2::new(hi(k).0, hi(k).1)).collect();
    let up = |k: usize| Point3::new(hi(k).0, hi(k).1, 10.0);
    let low = |k: usize| {
        let (x, y) = at(4.0 - run, k as f64 + 0.5);
        Point3::new(x, y, 9.0)
    };
    let wall = (0..n).flat_map(|k| [Triangle::new(up(k), up(k + 1), low(k)), Triangle::new(low(k), up(k + 1), low(k + 1))]);
    (Region::new(vec![Loop::new(rim).expect("a loop")]).expect("a region"), wall.collect())
}

/// The mesh of a round wall that the same V-bit left. The chords put parts of
/// it over the cone: 0.004 mm to the side is 0.014 mm deep at 30 degrees.
#[test]
fn the_chords_of_a_round_wall_that_the_same_v_bit_left_are_not_a_cut() {
    let cut = |n: usize, angle: f64, run: f64| {
        let (region, wall) = round(n, run);
        cut_into(&wall, &region, &cone(angle, 1.0)).expect("judged")
    };
    let own = |angle: f64| (angle.to_radians() * 0.5).tan();
    // 67 chords are 0.0044 mm off the round, and 46 are 0.0093 mm off.
    for (n, angle) in [(67, 30.0), (67, 60.0), (67, 90.0), (46, 60.0), (46, 90.0)] {
        assert_eq!(cut(n, angle, own(angle)), None, "{n} chords, {angle} degrees");
    }
    // A coarse mesh with a sharp V-bit is refused: a limit of the decision file.
    assert!(cut(46, 30.0, own(30.0)).is_some_and(|d| d < 0.03));
    // A wall that is flatter than the flank is cut, also with a sharp V-bit.
    let got = cut(67, 30.0, 0.3).expect("a cut");
    assert!((0.08..0.13).contains(&got), "{got}");
}

/// Two walls meet at a corner of the land. The carve goes round that corner as
/// a cone, and the walls meet in a line that is flatter than each of them.
#[test]
fn the_corner_of_the_land_needs_steeper_walls() {
    let p = Point2::new;
    let l = [p(0.0, 0.0), p(8.0, 0.0), p(8.0, 4.0), p(4.0, 4.0), p(4.0, 8.0), p(0.0, 8.0)];
    let region = Region::new(vec![Loop::new(l.to_vec()).expect("a loop")]).expect("a region");
    let cut = |deg: f64| {
        let i = 4.0 - run_of(deg);
        let q = Point3::new;
        let (a, c, b) = (q(8.0, 4.0, 10.0), q(4.0, 4.0, 10.0), q(4.0, 8.0, 10.0));
        let (la, lc, lb) = (q(8.0, i, 9.0), q(i, i, 9.0), q(i, 8.0, 9.0));
        let walls = [Triangle::new(a, c, lc), Triangle::new(a, lc, la), Triangle::new(c, b, lb), Triangle::new(c, lb, lc)];
        cut_into(&walls, &region, &cone(90.0, 1.0)).expect("judged")
    };
    let got = cut(45.0).expect("a cut");
    assert!((got - (1.0 - 0.5_f64.sqrt())).abs() < 0.008, "{got}");
    assert!(cut(53.0).is_some());
    // The line is as steep as the flank when the tangent of the walls is 1.414.
    assert_eq!(cut(55.0), None);
}
