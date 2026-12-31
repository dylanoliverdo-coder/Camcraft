//! #10214: a closed contour stays clear of the other closed contours that it is given,
//! on the inside and on the outside, with and without "Do not touch".
//! Gate map: covers camcraft_motion::machining2d (contour_keep, contour_avoid, contour_region).
//! Provenance: our own tests over circles and boxes. No vendor material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region, point_segment_distance};
use camcraft_motion::machining2d::{ContourParams, GenError, KeepClear, KeepWall, Lead, Side, clear_of_cuts, closed_contour, closed_contour_clear};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const RADIUS: f64 = 1.5;
const GRAZE: f64 = 0.011;

fn circle(cx: f64, cy: f64, r: f64) -> Vec<Point2> {
    (0..256).map(|k| f64::from(k) * std::f64::consts::TAU / 256.0).map(|a| Point2::new(cx + r * a.cos(), cy + r * a.sin())).collect()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point2> {
    vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]
}

fn region(pts: &[Point2]) -> Region {
    Region::new(vec![Loop::new(pts.to_vec()).expect("loop")]).expect("region")
}

fn wall(name: &str, pts: Vec<Point2>) -> KeepWall {
    KeepWall::closed(name.into(), pts, 0.0)
}

fn cp(side: Side, lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * RADIUS,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// An item far from each cut: the emitter beside "Do not touch" runs, and clips nothing.
fn far_item() -> AvoidSpec {
    let at = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let tri = Triangle { a: at(500.0, 500.0), b: at(510.0, 500.0), c: at(500.0, 510.0) };
    let shape = ToolGeom { radius: RADIUS, nose_radius: 0.0, flute_len: 8.0, shank_radius: RADIUS, shank_len: 10.0, holder_radius: 12.0, holder_len: 20.0 };
    AvoidSpec { items: vec![AvoidItem { label: "far".into(), tris: vec![tri], edges: vec![] }], cutter: Cutter::flat(&shape), clearance: 0.1 }
}

/// How near the axis of the tool comes to the closed walk `pts` in the stock.
fn gap(path: &Toolpath, pts: &[Point2]) -> f64 {
    let mut near = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001).into_iter().filter(|(a, b)| a.z.min(b.z) <= 0.0) {
            for k in 0..=20 {
                let t = f64::from(k) / 20.0;
                let at = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
                for (i, &c) in pts.iter().enumerate() {
                    near = near.min(point_segment_distance(at, c, pts[(i + 1) % pts.len()]));
                }
            }
        }
    }
    near
}

fn cut(own: &[Point2], p: &ContourParams, avoid: Option<&AvoidSpec>, walls: &[KeepWall]) -> Result<Toolpath, GenError> {
    closed_contour_clear(&region(own), p, avoid, KeepClear { walls, own: None })
}

/// Cuts `own` beside `other`: without the wall the tool enters it, with the wall it does not.
fn moves_clear(tag: &str, own: &[Point2], other: &[Point2], p: &ContourParams) {
    let far = far_item();
    for avoid in [None, Some(&far)] {
        let tag = format!("{tag}, do not touch {}", avoid.is_some());
        let before = closed_contour(&region(own), p, avoid).expect("the cut alone");
        // The inside dive of the emitter beside "Do not touch" starts at the ring, so it was clear.
        let shown = gap(&before, other) < RADIUS - 0.1;
        assert!(shown || (p.side == Side::Inside && avoid.is_some()), "{tag}: the case shows nothing, the cut alone is clear");
        let path = cut(own, p, avoid, &[wall("beside", other.to_vec())]).unwrap_or_else(|e| panic!("{tag}: {e}"));
        let near = gap(&path, other);
        assert!(near >= RADIUS - GRAZE, "{tag}: the tool axis comes to {near:.3} mm of the wall");
        assert!(gap(&path, own) >= RADIUS - GRAZE, "{tag}: the cut enters its own wall");
    }
}

#[test]
fn an_inside_cut_enters_beside_an_island() {
    moves_clear("island", &circle(0.0, 0.0, 14.0), &circle(0.0, 0.0, 5.0), &cp(Side::Inside, Lead::None));
}

#[test]
fn an_outside_cut_keeps_its_leads_out_of_the_part_beside_it() {
    // The seam of the box is at its lowest edge, and its lead runs over the end of the edge.
    let own = rect(0.0, 0.0, 20.0, 20.0);
    let lead = Lead::Linear { length: 12.0 };
    let alone = closed_contour(&region(&own), &cp(Side::Outside, lead), None).expect("the cut alone");
    let out = alone.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to)
        .max_by(|a, b| off(&own, a.x, a.y).total_cmp(&off(&own, b.x, b.y))).expect("a lead");
    moves_clear("part", &own, &circle(out.x, out.y, 3.0), &cp(Side::Outside, lead));
}

/// How far (x, y) is from the walk `pts`.
fn off(pts: &[Point2], x: f64, y: f64) -> f64 {
    pts.iter().enumerate().map(|(i, &c)| point_segment_distance(Point2::new(x, y), c, pts[(i + 1) % pts.len()])).fold(f64::INFINITY, f64::min)
}

#[test]
fn an_outside_cut_in_a_window_keeps_its_leads_in_the_window() {
    moves_clear("window", &circle(0.0, 0.0, 5.0), &circle(0.0, 0.0, 12.0), &cp(Side::Outside, Lead::Linear { length: 12.0 }));
}

#[test]
fn a_gap_that_the_tool_does_not_fit_refuses_with_the_name() {
    for (side, own, other) in [(Side::Inside, 10.0, 8.0), (Side::Outside, 8.0, 10.0)] {
        let far = far_item();
        for avoid in [None, Some(&far)] {
            let walls = [wall("the ring beside", circle(0.0, 0.0, other))];
            let error = cut(&circle(0.0, 0.0, own), &cp(side, Lead::None), avoid, &walls).expect_err("no room");
            assert!(error.to_string().contains("the ring beside"), "{side:?}: {error}");
            assert!(error.ghost().is_some(), "{side:?}: the refusal shows the path that it refuses");
        }
    }
}

#[test]
fn a_wall_that_stands_in_no_air_of_the_cut_changes_nothing() {
    let own = circle(0.0, 0.0, 14.0);
    let same = wall("the same wall drawn twice", own.clone());
    let round = wall("a plate round it", rect(-14.0, -30.0, 30.0, 30.0));
    let hole = wall("a hole in the kept part", circle(0.0, 0.0, 13.0));
    // An undersize wall: the ring stands nearer than the tool radius to its own wall.
    for leave in [0.0, -0.3] {
        let inside = ContourParams { stock_to_leave: leave, ..cp(Side::Inside, Lead::None) };
        let outside = ContourParams { stock_to_leave: leave, ..cp(Side::Outside, Lead::Linear { length: 4.0 }) };
        for (p, walls) in [(&inside, [same.clone(), round.clone()]), (&outside, [same.clone(), hole.clone()])] {
            let alone = closed_contour(&region(&own), p, None).expect("the cut alone");
            let kept = cut(&own, p, None, &walls).unwrap_or_else(|e| panic!("{:?} {leave}: {e}", p.side));
            assert_eq!(kept, alone, "{:?} {leave}", p.side);
        }
    }
}

#[test]
fn the_own_wall_is_not_read() {
    let own = circle(0.0, 0.0, 14.0);
    let walls = [wall("own", own.clone()), wall("far", circle(200.0, 0.0, 5.0))];
    let p = cp(Side::Outside, Lead::Linear { length: 4.0 });
    let kept = closed_contour_clear(&region(&own), &p, None, KeepClear { walls: &walls, own: Some(0) }).expect("clear");
    assert_eq!(kept, closed_contour(&region(&own), &p, None).expect("alone"));
}

fn feeds(path: &Toolpath) -> Vec<Move> {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).cloned().collect()
}

/// Do two feeds of the paths cross, away from their ends?
fn cross(a: &Toolpath, b: &Toolpath) -> bool {
    let chords = |p: &Toolpath| feeds(p).iter().flat_map(|m| m.segments3(0.005)).map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y))).collect::<Vec<_>>();
    let all = chords(b);
    chords(a).iter().any(|&(a, b)| all.iter().any(|&(c, d)| camcraft_motion::geo2d::segments_cross(a, b, c, d)))
}

#[test]
fn the_leads_of_an_island_do_not_cross_the_entry_of_its_window() {
    let (window, island) = (circle(0.0, 0.0, 14.0), circle(0.0, 0.0, 5.0));
    let first = cut(&window, &cp(Side::Inside, Lead::None), None, &[wall("island", island.clone())]).expect("the window");
    let p = cp(Side::Outside, Lead::Linear { length: 8.0 });
    let walls = [wall("window", window)];
    let keep = KeepClear { walls: &walls, own: None };
    let second = closed_contour_clear(&region(&island), &p, None, keep).expect("the island");
    assert!(cross(&second, &first), "the case shows nothing: the two paths do not cross");
    let second = clear_of_cuts(second, &region(&island), &p, None, keep, &first.moves).expect("the island again");
    assert!(!cross(&second, &first), "the lead of the island crosses the entry of the window");
    // With no wall beside it the cut keeps its path, as before.
    let alone = closed_contour(&region(&island), &p, None).expect("alone");
    assert_eq!(clear_of_cuts(alone.clone(), &region(&island), &p, None, KeepClear::default(), &first.moves).expect("kept"), alone);
    // A hole in the island stands in no air of the cut: it is no such wall.
    let hole = [wall("a hole in the island", circle(0.0, 0.0, 2.0))];
    let keep = KeepClear { walls: &hole, own: None };
    assert_eq!(clear_of_cuts(alone.clone(), &region(&island), &p, None, keep, &first.moves).expect("kept"), alone);
}
