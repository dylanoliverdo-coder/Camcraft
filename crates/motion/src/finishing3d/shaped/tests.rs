//! #1531: the planner's own laws on small hand-worked parts. Each
//! expected value is worked out beside its test from the part's numbers
//! and the cutter's profile. None comes from a planner routine.
//!
//! Provenance: our own tests on synthetic parts.

use crate::geo2d::{Loop, Region};
use crate::geometry::{cube, Point3, Triangle};

use super::contact::{grow, Scan, CONTACT_PAD};
use super::{plan, Contour, Level, LoopCount, Schedule, ShapedTool};

/// Room for the pad and the chords: at most 100 mm of perimeter at
/// 0.0005 mm is 0.05 mm^2, and the joins' chords take some off again.
pub(super) const AREA_TOL: f64 = 0.1;

pub(super) const FLAT6: ShapedTool = ShapedTool { diameter: 6.0, corner: 0.0, flute: 30.0 };
pub(super) const BULL_R1: ShapedTool = ShapedTool { diameter: 8.0, corner: 1.0, flute: 30.0 };
pub(super) const BULL_R3: ShapedTool = ShapedTool { diameter: 8.0, corner: 3.0, flute: 30.0 };

pub(super) fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn block(min: Point3, max: Point3) -> Vec<Triangle> {
    cube(min, max).facets.to_vec()
}

/// The walls facing into a rectangular void (x0..x1, y0..y1, z0..z1),
/// with normals into the void, plus its floor, and its roof if `roof`.
fn void(min: Point3, max: Point3, roof: bool) -> Vec<Triangle> {
    let keep = |t: &Triangle| roof || t.normal().z < 0.5;
    block(min, max).iter().filter(|t| keep(t)).map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

/// A horizontal quad at `z`, facing up.
fn quad(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> [Triangle; 2] {
    [
        Triangle::new(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z)),
        Triangle::new(p(x0, y0, z), p(x1, y1, z), p(x0, y1, z)),
    ]
}

/// A 40 x 40 x 10 block with a centred square pocket `w` wide, down to
/// z 4. Every edge of the top ring is shared, so the mesh is closed.
pub(super) fn pocketed(w: f64) -> Vec<Triangle> {
    let (a, b) = (20.0 - w * 0.5, 20.0 + w * 0.5);
    let mut out: Vec<Triangle> =
        block(p(0.0, 0.0, 0.0), p(40.0, 40.0, 10.0)).into_iter().filter(|t| t.normal().z < 0.5).collect();
    out.extend(void(p(a, a, 4.0), p(b, b, 10.0), false));
    // The top face around the pocket: four strips that meet corner to
    // corner, with no vertex in the middle of another strip's edge.
    let (o, i) = (
        [p(0.0, 0.0, 10.0), p(40.0, 0.0, 10.0), p(40.0, 40.0, 10.0), p(0.0, 40.0, 10.0)],
        [p(a, a, 10.0), p(b, a, 10.0), p(b, b, 10.0), p(a, b, 10.0)],
    );
    for k in 0..4 {
        let n = (k + 1) % 4;
        out.push(Triangle::new(o[k], o[n], i[n]));
        out.push(Triangle::new(o[k], i[n], i[k]));
    }
    out
}

/// A 20 x 20 slab, `h` high, with an 8 x 8 boss in the middle, up to
/// z 10: one closed solid, with no face between the slab and the boss.
pub(super) fn slab_and_boss(h: f64) -> Vec<Triangle> {
    let mut out: Vec<Triangle> =
        block(p(0.0, 0.0, 0.0), p(20.0, 20.0, h)).into_iter().filter(|t| t.normal().z < 0.5).collect();
    out.extend(block(p(6.0, 6.0, h), p(14.0, 14.0, 10.0)).into_iter().filter(|t| t.normal().z > -0.5));
    let (o, i) = (
        [p(0.0, 0.0, h), p(20.0, 0.0, h), p(20.0, 20.0, h), p(0.0, 20.0, h)],
        [p(6.0, 6.0, h), p(14.0, 6.0, h), p(14.0, 14.0, h), p(6.0, 14.0, h)],
    );
    for k in 0..4 {
        let n = (k + 1) % 4;
        out.push(Triangle::new(o[k], o[n], i[n]));
        out.push(Triangle::new(o[k], i[n], i[k]));
    }
    out
}

fn area(c: &Contour) -> f64 {
    Loop::new(c.points.clone()).unwrap().area()
}

pub(super) fn near(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got}, want {want} within {tol}");
}

/// The plan at `tip`. The schedule runs from there to 0.001 lower, so
/// the level under test is its first one.
pub(super) fn at(facets: &[Triangle], tool: &ShapedTool, tip: f64) -> Level {
    let schedule = Schedule::new(tip, tip - 1e-3, 1.0).unwrap();
    plan(facets, tool, &schedule).unwrap().remove(0)
}

fn one_loop(level: &Level, want: f64, what: &str) {
    assert_eq!(level.kept(), LoopCount { outer: 1, holes: 0 }, "{what}");
    assert!(level.agrees(), "{what}: {level:?}");
    near(area(&level.contours[0]), want, AREA_TOL, what);
}

/// The largest X of the corner region (not the flank), with no pad.
fn corner_reach(facets: &[Triangle], tool: &ShapedTool) -> f64 {
    let ball = Scan::new(tool).ball(facets, 0.0).unwrap();
    grow(&ball, tool.core()).unwrap().bounds().unwrap().1.x
}

/// Flat core 3 and corner 1, in +X.
///
/// On the edge (0,0,0)-(-1,0,1), the reach is `3 - t + sqrt(1-(1-t)^2)`
/// at height t. It peaks at t = 1 - 1/sqrt(2) with 3 + sqrt(2) - 1. The
/// triangle's third corner is too far back to matter. A point at h = 1
/// has the full radius 4, so the vertex (2,0,1) reaches 6, and so does
/// a flat triangle through it. An edge from h = -1 to h = 3 has both
/// ends outside the ball and crosses its middle, so it reaches 4.
#[test]
fn the_corner_region_reaches_its_exact_support() {
    let sloped = [Triangle::new(p(0.0, 0.0, 0.0), p(-1.0, 0.0, 1.0), p(-3.0, 0.5, 0.5))];
    near(corner_reach(&sloped, &BULL_R1), 2.0 + 2f64.sqrt(), 3e-4, "edge between its ends");
    let vertex = [Triangle::new(p(2.0, 0.0, 1.0), p(0.0, 0.5, 1.5), p(0.0, -0.5, 0.5))];
    near(corner_reach(&vertex, &BULL_R1), 6.0, 3e-4, "vertex");
    let level = [Triangle::new(p(0.0, 0.0, 1.0), p(2.0, 0.0, 1.0), p(0.0, 2.0, 1.0))];
    near(corner_reach(&level, &BULL_R1), 6.0, 3e-4, "horizontal triangle");
    let crossing = [Triangle::new(p(0.0, 0.0, -1.0), p(0.0, 0.0, 3.0), p(-2.0, 0.5, -1.0))];
    near(corner_reach(&crossing, &BULL_R1), 4.0, 3e-4, "edge across the band");
}

/// A convex offset has the area `A + P r + pi r^2`.
///
/// At T = 5 the floor is only touched, so the loop runs around the 8 x 8
/// boss: 64 + 32 R + pi R^2. At T = 4.85 the cutter is 0.15 into the
/// slab, so the loop runs around the 20 x 20 slab. A flat has r = R. A
/// bull's slab edge is at h = 0.15, where
/// r = R - c + sqrt(c^2 - (c - 0.15)^2). The boss needs less room there:
/// its wall is 6 from the slab's edge, more than R.
#[test]
fn a_floor_on_a_level_is_cut_around_its_wall() {
    use std::f64::consts::PI;
    let part = slab_and_boss(5.0);
    for tool in [FLAT6, BULL_R1, BULL_R3] {
        let (r, c) = (tool.radius(), tool.corner);
        one_loop(&at(&part, &tool, 5.0), 64.0 + 32.0 * r + PI * r * r, "floor level");
        let rho = r - c + (c * c - (c - 0.15) * (c - 0.15)).max(0.0).sqrt();
        one_loop(&at(&part, &tool, 4.85), 400.0 + 80.0 * rho + PI * rho * rho, "below the floor");
    }
}

/// The limit in the module doc. The slab's top is 2 nm over the level,
/// so it is material, and the only loop goes around the slab. The boss's
/// loop is lost, but the counts agree. Contact is read 1 nm over the
/// level, so the slab's edge is at h = 1e-6 on a bull.
#[test]
fn a_face_just_over_a_level_hides_its_wall_loop() {
    let part = slab_and_boss(5.000002);
    for tool in [FLAT6, BULL_R1, BULL_R3] {
        let c = tool.corner;
        let rho = tool.radius() - c + (1e-6 * (2.0 * c - 1e-6)).max(0.0).sqrt();
        let want = 400.0 + 80.0 * rho + std::f64::consts::PI * rho * rho;
        one_loop(&at(&part, &tool, 5.0), want, "just over the level");
    }
}

/// A level at the top face only touches it, so it has no loop. A level
/// 0.001 lower has one. For the flat, its area is
/// 100 + 40 * 3 + 9 pi = 248.274.
#[test]
fn a_level_that_only_touches_the_top_has_no_loop() {
    let part = block(p(0.0, 0.0, 0.0), p(10.0, 10.0, 5.0));
    for tool in [FLAT6, BULL_R1, BULL_R3] {
        let top = at(&part, &tool, 5.0);
        assert!(top.contours.is_empty() && top.agrees(), "{top:?}");
        assert_eq!(at(&part, &tool, 4.999).kept(), LoopCount { outer: 1, holes: 0 });
    }
    one_loop(&at(&part, &FLAT6, 4.0), 220.0 + 9.0 * std::f64::consts::PI, "flat, below the top");
}

/// Cavities. A 20 mm pocket leaves a 14 x 14 square for the axis of a
/// 6 mm flat (area 196), down to the floor at z 4. Below the floor, or
/// in a 5.9 mm pocket, it can't fit. A void under a roof has no way in.
#[test]
fn a_pocket_keeps_its_inner_loop() {
    let part = pocketed(20.0);
    for tip in [6.0, 4.0] {
        let level = at(&part, &FLAT6, tip);
        assert_eq!(level.kept(), LoopCount { outer: 1, holes: 1 }, "T = {tip}");
        assert!(level.agrees(), "{level:?}");
        // Outer loops come first. A hole runs clockwise.
        assert!(!level.contours[0].hole && level.contours[1].hole);
        near(area(&level.contours[1]), -196.0, AREA_TOL, "inner loop");
    }
    assert_eq!(at(&part, &FLAT6, 3.9).kept(), LoopCount { outer: 1, holes: 0 }, "below the floor");
    assert_eq!(at(&pocketed(5.9), &FLAT6, 6.0).kept(), LoopCount { outer: 1, holes: 0 }, "too narrow");
    let mut closed = block(p(0.0, 0.0, 0.0), p(40.0, 40.0, 20.0));
    closed.extend(void(p(10.0, 10.0, 5.0), p(30.0, 30.0, 15.0), true));
    for tool in [FLAT6, BULL_R1] {
        assert_eq!(at(&closed, &tool, 8.0).kept(), LoopCount { outer: 1, holes: 0 }, "closed void");
    }
}

/// A 6.0005 mm pocket leaves 0.00025 mm on each side of a 6 mm flat.
/// The pad is larger than that, so only the bare region has the hole.
#[test]
fn a_loop_the_pad_closes_shows_in_the_count() {
    let level = at(&pocketed(6.0005), &FLAT6, 6.0);
    assert_eq!(level.bare, LoopCount { outer: 1, holes: 1 });
    assert_eq!(level.kept(), LoopCount { outer: 1, holes: 0 });
    assert!(!level.agrees());
    const { assert!(CONTACT_PAD > 2.5e-4) };
}

#[test]
fn bad_tools_and_schedules_are_refused() {
    let part = block(p(0.0, 0.0, 0.0), p(10.0, 10.0, 5.0));
    let schedule = Schedule::new(4.0, 3.0, 1.0).unwrap();
    let tool = |diameter, corner, flute| ShapedTool { diameter, corner, flute };
    for bad in [
        tool(8.0, 4.0, 30.0),
        tool(8.0, 5.0, 30.0),
        tool(8.0, -1.0, 30.0),
        tool(8.0, 1.0, 0.25),
        tool(8.0, 0.0, 0.0),
        tool(0.0, 0.0, 30.0),
        tool(f64::NAN, 0.0, 30.0),
        tool(8.0, f64::NAN, 30.0),
        tool(8.0, 1.0, f64::NAN),
    ] {
        assert!(plan(&part, &bad, &schedule).is_err(), "{bad:?}");
    }
    // A flute exactly as long as the corner is the limit, and is allowed.
    assert!(plan(&part, &tool(8.0, 1.0, 1.0), &schedule).is_ok());
    assert!(plan(&[], &FLAT6, &schedule).is_err());
    let broken = [Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, f64::NAN), p(0.0, 1.0, 0.0))];
    assert!(plan(&broken, &BULL_R1, &schedule).is_err());
    for (top, bottom, step) in
        [(1.0, 1.0, 0.1), (0.0, 1.0, 0.1), (1.0, 0.0, 0.0), (1.0, 0.0, f64::NAN), (8192.0, 0.0, 1.0)]
    {
        assert!(Schedule::new(top, bottom, step).is_err(), "{top} {bottom} {step}");
    }
    // Both ends count, so 8191 steps give 8192 levels.
    assert_eq!(Schedule::new(8191.0, 0.0, 1.0).unwrap().tips().len(), 8192);
}

/// 30 / 0.15 = 200 steps and 30 / 0.05 = 600, so there are 201 and 601
/// levels. Both include the floor (7.5) and the part top (22.5) exactly.
#[test]
fn the_schedule_has_every_level_and_exact_floors() {
    for (step, count) in [(0.15, 201), (0.05, 601)] {
        let s = Schedule::new(30.0, 0.0, step).unwrap();
        assert_eq!(s.tips().len(), count);
        assert_eq!((s.tips()[0], s.tips()[count - 1]), (30.0, 0.0));
        assert!(s.tips().contains(&7.5) && s.tips().contains(&22.5));
        assert_eq!(s.tips().iter().filter(|z| **z < 22.5).count(), (22.5 / step).round() as usize);
        near(s.tips()[count - 2] - s.tips()[count - 1], step, 1e-9, "last step");
    }
    let partial = Schedule::new(1.0, 0.0, 0.3).unwrap();
    assert_eq!(partial.tips(), [1.0, 0.7, 0.4, 0.1, 0.0]);
}

/// The region an empty model leaves is empty too, at any growth.
#[test]
fn growing_nothing_gives_nothing() {
    assert!(grow(&Region::empty(), 3.0).unwrap().is_empty());
    let floor = quad(0.0, 0.0, 10.0, 10.0, 0.0);
    // The ball only touches this floor at its tip height.
    assert!(Scan::new(&BULL_R1).ball(&floor, 0.0).unwrap().is_empty());
    assert!(!Scan::new(&BULL_R1).ball(&floor, -0.01).unwrap().is_empty());
}
