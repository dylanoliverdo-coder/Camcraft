//! The unit tests of the fit guard of a blended lap (#8184, #8831).
//! Provenance: plane geometry; no vendor material consulted.

use super::*;

/// The parts of a fit of 40 chords of a circle about `o` of radius `r`
/// from angle `a0` over `sw`.
fn arc_parts(o: Point2, r: f64, a0: f64, sw: f64) -> Vec<FitPart> {
    let pts: Vec<(Point2, f64)> = (0..=40).map(|k| a0 + sw * f64::from(k) / 40.0).map(|t| (Point2::new(o.x + r * t.cos(), o.y + r * t.sin()), 0.0)).collect();
    let parts = fit_lap(&pts).expect("fit").out().cloned().expect("out");
    assert!(parts.iter().all(|p| p.arc().is_some()), "an arc fit");
    parts
}

fn square(h: f64, at: Point2) -> Vec<(Point2, Point2)> {
    let xy = [(-h, -h), (h, -h), (h, h), (-h, h)];
    let sel = Selection::points(xy.iter().map(|&(x, y)| Point2::new(at.x + x, at.y + y)).collect(), true).expect("selection");
    wall_edges(&sel)
}

/// The distance by 20001 points of each arc: never below the exact one,
/// and above it by little.
fn sampled(parts: &[FitPart], edges: &[(Point2, Point2)]) -> f64 {
    let pts = parts.iter().filter_map(FitPart::arc).flat_map(|a| (0..=20_000).map(move |k| a.point(f64::from(k) / 20_000.0).0));
    pts.map(|q| edges.iter().map(|&(c, d)| pt_seg(q, c, d)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_blended_lap_whose_one_fit_and_pieces_both_come_nearer_the_wall_is_refused_by_name() {
    // The sharp lap runs 1 mm off a wall; the blended run bows 0.003 mm
    // toward it between its joints, so the one fit and the fit piece by
    // piece both come nearer than the sharp fit.
    let wall = [(Point2::new(-5.0, 1.0), Point2::new(15.0, 1.0))];
    let sharp: Vec<(Point2, f64)> = (0..=10).map(|k| (Point2::new(f64::from(k), 0.0), 0.0)).collect();
    let mut run = sharp.clone();
    run[5].0.y = 0.003;
    let floor = nearest(&fit_run(&mut Carry::default(), &sharp, "the lap", 0, fit_lap).expect("sharp fit"), &wall);
    let piecewise = fit_pieces(&mut Carry::default(), &run, &[4, 6], 0).expect("pieces");
    assert!(nearest(&piecewise, &wall) < floor, "the pieces come nearer");
    let e = blended_fit(&mut Carry::default(), &run, &sharp, &[4, 6], (&wall, 1.0), 0).expect_err("nearer than the sharp lap");
    assert_eq!(e.reason(), BLEND_CUTS_WALL);
    // The sharp run itself, with the same joints, fits.
    blended_fit(&mut Carry::default(), &sharp, &sharp, &[4, 6], (&wall, 1.0), 0).expect("the sharp run");
}

/// #8831: each wall edge holds its own distance, not the least one of the
/// lap; an edge past the reach of the tool holds the reach.
#[test]
fn each_wall_edge_has_its_own_floor_and_none_over_the_reach() {
    let edge = |y: f64| (Point2::new(-5.0, y), Point2::new(15.0, y));
    // The sharp lap on y = 0: 2.995 off one wall, 3 off the next, 5 off the last.
    let walls = [edge(-2.995), edge(3.0), edge(5.0)];
    let line = |y: f64| vec![FitPart::Line(Point2::new(0.0, y), Point2::new(10.0, y))];
    let held = Walls::of(&walls, &line(0.0), 3.0);
    assert!(held.clear(&line(0.0)), "the sharp lap itself");
    assert!(!held.clear(&line(0.003)), "2.997 off the second wall, which had 3, over the 2.995 of the first");
    assert!(!held.clear(&line(-0.001)), "nearer the first wall");
    // Where every wall is over the reach, the floor is that of the whole lap.
    let far = Walls::of(&walls[2..], &line(0.0), 3.0);
    assert!(!far.clear(&line(0.003)), "the least distance of the whole lap stays a floor");
    let both = [edge(-3.0), edge(5.0)];
    let split = |y: f64| [line(0.0), line(y)].concat();
    let held = Walls::of(&both, &line(0.0), 3.0);
    assert!(held.clear(&split(2.0)) && !held.clear(&split(2.001)), "toward the far wall, up to the reach");
}

#[test]
fn a_sharp_lap_with_no_fit_to_measure_refuses_the_blend_by_name() {
    let wall = [(Point2::new(-5.0, 1.0), Point2::new(15.0, 1.0))];
    let run: Vec<(Point2, f64)> = (0..=10).map(|k| (Point2::new(f64::from(k), 0.0), 0.0)).collect();
    for sharp in [&run[..0], &run[..1]] {
        let e = blended_fit(&mut Carry::default(), &run, sharp, &[4, 6], (&wall, 1.0), 0).expect_err("nothing to measure");
        assert_eq!(e.reason(), BLEND_CUTS_WALL);
        assert!(e.text().contains("the sharp lap has no fit"), "{}", e.text());
    }
}

#[test]
fn the_nearest_of_an_arc_to_the_walls_is_exact() {
    let o = Point2::new(0.0, 0.0);
    // Inside a square, outside one, across one, and a box whose corner is nearest.
    let cases = [
        (arc_parts(o, 3.0, 0.2, 1.0), square(10.0, o)),
        (arc_parts(o, 3.0, -0.5, 1.0), square(1.0, Point2::new(6.0, 0.0))),
        (arc_parts(o, 3.0, -0.5, 1.0), square(1.0, Point2::new(3.0, 0.0))),
        (arc_parts(o, 3.0, 3.0, -1.0), square(1.0, Point2::new(-3.0, 4.0))),
        (arc_parts(o, 3.0, 2.0, 1.5), square(0.5, Point2::new(0.0, 0.5))),
    ];
    for (k, (parts, walls)) in cases.iter().enumerate() {
        let exact = nearest(parts, walls);
        let s = sampled(parts, walls);
        // At a crossing the samples miss 0 by up to half their spacing.
        let slack = if exact == 0.0 { 2e-4 } else { 1e-6 };
        assert!(exact <= s + 1e-12 && s - exact < slack, "case {k}: exact {exact}, sampled {s}");
        // As emitted (the centre on the lattice) the arc moves by under 1e-6.
        let emitted = walls.iter().map(|e| nearest_emitted(parts, e)).fold(f64::INFINITY, f64::min);
        assert!((emitted - exact).abs() < 2e-6, "case {k}: emitted {emitted}, exact {exact}");
    }
    assert!(nearest(&cases[2].0, &cases[2].1) == 0.0, "a crossing is 0");
    assert!((nearest(&cases[1].0, &cases[1].1) - 2.0).abs() < 1e-9, "the normal case");
}
