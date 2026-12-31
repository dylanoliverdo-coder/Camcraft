//! The open-edge law of a picked 2D Pocket (#5185), world-free: a wall
//! adds nothing, an open edge is passed by the reach, and the growth
//! never enters the part material.

use super::*;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let p = |x: f64, y: f64| Point2::new(x, y);
    Region::new(vec![Loop::new(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]).expect("loop")]).expect("region")
}

/// An 80 x 40 block with a 50 x 15 notch open to its Y 0 side: the
/// notch floor, and the material that stands round it.
fn notch() -> (Region, Region) {
    let floor = rect(15.0, 0.0, 65.0, 15.0);
    let walls = rect(0.0, 0.0, 80.0, 40.0).difference(&floor).expect("walls");
    (floor, walls)
}

#[test]
fn a_closed_pocket_has_no_open_edge_and_stays_as_picked() {
    let floor = rect(15.0, 5.0, 65.0, 20.0);
    let walls = rect(0.0, 0.0, 80.0, 40.0).difference(&floor).expect("walls");
    assert_eq!(grow_past_open(&floor, &walls, 12.9).expect("law"), None);
    // The picked ring and the part's section differ by tessellation
    // noise along the walls: still no open edge.
    let noisy = rect(0.0, 0.0, 80.0, 40.0).difference(&rect(14.99, 4.99, 65.01, 20.01)).expect("walls");
    assert_eq!(grow_past_open(&floor, &noisy, 12.9).expect("law"), None);
}

#[test]
fn an_open_edge_is_passed_by_the_reach_and_the_walls_stay() {
    let (floor, walls) = notch();
    let (r, leave) = (6.35, 0.2);
    let reach = 1.5 * r + leave;
    let g = grow_past_open(&floor, &walls, reach).expect("law").expect("an open edge");
    // No growth enters the part.
    assert!(g.intersect(&walls).expect("clip").area().abs() < 1e-6, "the growth enters the part");
    // The floor is kept whole, and the growth reaches past the open
    // edge by the reach, across the whole open span.
    assert!(floor.difference(&g).expect("clip").area().abs() < 1e-6, "the floor is kept");
    let past = g.intersect(&rect(15.0, -reach, 65.0, 0.0)).expect("clip").area().abs();
    assert!((past - 50.0 * reach).abs() < 0.1, "past the open edge: {past}");
    // The tool centre (the planner's erosion by the radius and the
    // leave) passes the open edge by half a radius and holds on each wall.
    let centre = g.offset(-(r + leave)).expect("erode");
    assert!(centre.contains(Point2::new(40.0, -0.5 * r + 0.05)), "the centre passes the open edge by half the radius");
    assert!(!centre.contains(Point2::new(40.0, -0.5 * r - 0.05)), "and by no more");
    // Past the edge it stays between the walls' ends: never round one.
    assert!(!centre.contains(Point2::new(15.0, -0.5 * r)) && !centre.contains(Point2::new(65.0, -0.5 * r)), "the centre rounds the end of a wall");
    for wall_side in [Point2::new(15.0 + r + leave - 0.05, 1.0), Point2::new(65.0 - r - leave + 0.05, 1.0), Point2::new(40.0, 15.0 - r - leave + 0.05)] {
        assert!(!centre.contains(wall_side), "the centre enters a wall's leave at {wall_side:?}");
    }
}

#[test]
fn growth_beyond_a_thin_wall_is_not_the_pockets() {
    // A closed pocket with a 2 mm wall to the outside on its Y 0 side:
    // the reach jumps the wall, and the piece beyond it is dropped.
    let floor = rect(15.0, 2.0, 65.0, 15.0);
    let walls = rect(0.0, 0.0, 80.0, 40.0).difference(&floor).expect("walls");
    assert_eq!(grow_past_open(&floor, &walls, 12.9).expect("law"), None);
}

#[test]
fn a_reach_that_is_not_usable_grows_nothing() {
    let (floor, walls) = notch();
    for reach in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(grow_past_open(&floor, &walls, reach).expect("law"), None, "reach {reach}");
    }
}

#[test]
fn a_face_with_no_wall_is_not_an_open_pocket() {
    // The top of a slab: no part material stands on its outline. A boss
    // inside it, or a part beside it, is not a wall of it.
    let top = rect(0.0, 0.0, 40.0, 40.0);
    let boss = rect(15.0, 15.0, 25.0, 25.0);
    let beside = rect(45.0, 0.0, 60.0, 40.0);
    for blocked in [Region::empty(), boss.clone(), boss.union(&beside).expect("union")] {
        assert_eq!(grow_past_open(&top, &blocked, 12.9).expect("law"), None);
    }
}
