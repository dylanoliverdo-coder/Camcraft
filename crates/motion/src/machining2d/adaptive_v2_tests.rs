//! #7798: the step law of the V2 2D Adaptive and the refusals that need no
//! path. The toolpath laws are in the app
//! (`view_prefs/planner_compare_adaptive.rs`).

use super::*;
use crate::geo2d::{Loop as Ring, Point2};
use crate::links::Links;
use crate::machining2d::PocketStrategy;

fn params() -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.3,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

#[test]
fn the_spiral_step_holds_the_contact_angle_of_the_load_on_the_first_turn() {
    for (d, load, helix) in [(6.0, 0.3, 1.5), (6.0, 0.1, 3.0), (8.0, 0.5, 3.0), (6.0, 0.4, 0.5)] {
        let step = spiral_step(d, load, helix);
        assert!(step > 0.0 && step <= load * d, "{step}");
        // The contact angle of a tool at `helix + step` in stock from `helix + r`.
        let (r, x) = (0.5 * d, helix + step);
        let cos = ((helix + r).powi(2) - x * x - r * r) / (2.0 * x * r);
        assert!(cos >= 1.0 - 2.0 * load - 1e-9, "D{d} load {load} helix {helix}: cos {cos}");
    }
    assert!((spiral_step(6.0, 0.3, 1.5) - 0.862).abs() < 1e-3);
}

#[test]
fn the_trochoidal_method_and_islands_are_refused_by_name() {
    let refusal = |method: AdaptiveMethod, loops: Vec<Ring>| {
        let walls = Region::new(loops).expect("region");
        match adaptive_v2(&params(), method, &walls, &CornerRelief::default()) {
            Ok(path) => panic!("refused by name, got {} moves", path.moves.len()),
            Err(e) => e.to_string(),
        }
    };
    let troch = refusal(AdaptiveMethod::Trochoidal, vec![circle(0.0, 15.0)]);
    assert!(troch.contains("V2 adaptive does not plan the Trochoidal method yet"), "{troch}");
    let island = refusal(AdaptiveMethod::Spiral, vec![circle(0.0, 15.0), circle(0.0, 4.0)]);
    assert!(island.contains("does not plan islands yet"), "{island}");
}

/// #7894 review: above the bound the plan is made again at a smaller step,
/// at most `STEP_TRIES` times, then refused with the last judgement; a
/// later step that holds the load is the one returned.
#[test]
fn a_load_above_the_bound_is_planned_again_smaller_then_refused() {
    let mut steps = Vec::new();
    let e = hold_load(
        1.0,
        |s| {
            steps.push(s);
            Ok(s)
        },
        |s| Err(GenError::Invalid(format!("over at {s}"))),
    )
    .expect_err("refused");
    assert_eq!(steps.len(), STEP_TRIES, "{steps:?}");
    for (k, s) in steps.iter().enumerate() {
        assert!((s - STEP_SHRINK.powi(k as i32)).abs() < 1e-12, "{steps:?}");
    }
    assert!(e.to_string().contains(&format!("over at {}", steps[STEP_TRIES - 1])), "the last judgement: {e}");
    let (planned, step) = hold_load(1.0, Ok, |s| if *s > 0.7 { Err(GenError::Invalid("over".into())) } else { Ok(()) }).expect("held");
    assert!((step - STEP_SHRINK * STEP_SHRINK).abs() < 1e-12 && planned == step, "{step}");
}

/// #7894 review: the load refusal names the load and where it is.
#[test]
fn an_overload_is_refused_with_its_load_and_place() {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(15.0 * a.cos(), 15.0 * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    let at = |x: f64| crate::geometry::Point3::new(x, 0.0, -2.0);
    let slot = crate::cl::Move { kind: crate::cl::MoveKind::Feed, from: at(-8.0), to: at(8.0), feed: Some(600.0), arc: None, axis: None, rotary: None };
    let path = Toolpath { moves: vec![slot], ..Toolpath::default() };
    let e = check_load(&params(), &walls, &path).expect_err("a full-width slot").to_string();
    assert!(e.contains("V2 adaptive is refused: the moves load the tool to") && e.contains("above the optimal load 30.0 %"), "{e}");
    assert!(e.contains(" Z-2.000,"), "the place: {e}");
}

/// [`params`] with a wide helix and a large load: the spiral has few turns, so
/// that the load of the path is read in a short time (#9506).
fn few_turns() -> PocketParams {
    PocketParams { helix_radius: 2.5, optimal_load: 0.45, ..params() }
}

/// A stadium: straight walls at Y +-`r` from X -`half` to `half`, joined by
/// half circles of radius `r` about (+-`half`, 0), counter-clockwise.
pub(super) fn stadium(half: f64, r: f64) -> Ring {
    let mut pts = Vec::new();
    let n = 200;
    for k in 0..n {
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / f64::from(n);
        pts.push(Point2::new(half + r * a.cos(), r * a.sin()));
    }
    for k in 0..n {
        let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / f64::from(n);
        pts.push(Point2::new(-half + r * a.cos(), r * a.sin()));
    }
    Ring::new(pts).expect("stadium")
}

/// #7800: a pocket with straight walls is planned: its finish lap is G1
/// moves along the straight walls and G2/G3 moves round the ends, and no
/// move leaves the reach of a tool inside the walls.
#[test]
fn a_pocket_with_straight_walls_is_planned_with_line_moves_on_its_walls() {
    let (half, rad, r) = (5.5, 8.0, 3.0);
    let walls = Region::new(vec![stadium(half, rad)]).expect("region");
    let path = adaptive_v2(&few_turns(), AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect("planned");
    let feeds = || path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed);
    // The wall line at Y +-(rad - r), within the fit tolerance of the lap
    // polyline: one G1 move along it, longer than 10 mm.
    let at_wall = |y: f64| (y.abs() - (rad - r)).abs() <= 0.005;
    let on_wall = |m: &&crate::cl::Move| m.arc.is_none() && at_wall(m.from.y) && at_wall(m.to.y) && (m.to.x - m.from.x).abs() > 10.0;
    let lines: Vec<_> = feeds().filter(|m| m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1.0).collect();
    assert!(feeds().filter(on_wall).count() >= 2, "a line move on each straight wall: {lines:?}");
    assert!(feeds().any(|m| m.arc.is_some()), "the ends are arcs");
    for m in feeds() {
        for q in [m.from, m.to] {
            let off = (q.x.clamp(-half, half) - q.x).hypot(q.y);
            assert!(off <= rad - r + 0.005, "a move outside the reach of the tool: {q:?}");
        }
    }
}

fn circle(x: f64, r: f64) -> Ring {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect();
    Ring::new(pts).expect("loop")
}

/// #7800: two outlines are planned one after the other, each whole, and
/// the tool crosses between them only at the clearance plane.
#[test]
fn two_outlines_are_planned_one_after_the_other() {
    // Two levels, so that the order of the outlines and the levels shows.
    let p = PocketParams { stepdown: 1.0, optimal_load: 0.4, ..few_turns() };
    let walls = Region::new(vec![circle(-12.0, 7.0), circle(12.0, 7.0)]).expect("region");
    let path = adaptive_v2(&p, AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect("planned");
    let one = |x: f64| {
        let walls = Region::new(vec![circle(x, 7.0)]).expect("region");
        adaptive_v2(&p, AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect("one outline")
    };
    let (left, right) = (one(-12.0), one(12.0));
    let feeds = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed).count();
    assert_eq!(feeds(&path), feeds(&left) + feeds(&right), "each outline whole");
    let first_right = path.moves.iter().position(|m| m.to.x > 0.0 && m.kind == crate::cl::MoveKind::Feed).expect("the right outline");
    let feeds_in = |ms: &[crate::cl::Move], left: bool| ms.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed).all(|m| (m.to.x < 0.0) == left);
    assert!(feeds_in(&path.moves[..first_right], true) && feeds_in(&path.moves[first_right..], false), "the left outline first, whole, then the right one");
    for m in &path.moves {
        if (m.from.x < 0.0) != (m.to.x < 0.0) {
            assert!(m.kind == crate::cl::MoveKind::Rapid && m.from.z >= 10.0 - 1e-9 && m.to.z >= 10.0 - 1e-9, "a crossing below the clearance plane: {m:?}");
        }
    }
    // An outline that the recipe refuses names its place in the job: its
    // level and its outline, not its index among the levels of all outlines.
    let walls = Region::new(vec![circle(-12.0, 7.0), circle(12.0, 2.0)]).expect("region");
    let e = adaptive_v2(&p, AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect_err("too small for the tool").to_string();
    assert!(e.contains("is refused: at Z-1.000, in outline 2 of 2, "), "{e}");
    let walls = Region::new(vec![circle(20.0, 2.0)]).expect("region");
    let e = adaptive_v2(&params(), AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect_err("too small").to_string();
    assert!(!e.contains("in outline"), "one outline keeps its text: {e}");
}

/// #8778 review: in a job of several outlines a refused finish plunge and
/// an incomplete plan name their Z and their outline, and the converter
/// counts a level within its outline. One outline keeps its text.
#[test]
fn a_refused_finish_plunge_and_an_emit_refusal_name_their_outline() {
    let p = PocketParams { stepdown: 1.0, helix_radius: 0.5, optimal_load: 0.4, ..params() };
    let job = |loops: Vec<Ring>| adaptive_v2(&p, AdaptiveMethod::Spiral, &Region::new(loops).expect("region"), &CornerRelief::default()).expect_err("no plunge for the finish lap").to_string();
    let e = job(vec![circle(-12.0, 8.0), circle(12.0, 6.1)]);
    assert!(e.contains("V2 adaptive is refused: at Z-1.000, in outline 2 of 2, cannot start a finish lap in the area that the clearing cleared ("), "{e}");
    let e = job(vec![circle(12.0, 6.1)]);
    assert!(e.contains("V2 adaptive cannot start a finish lap in the area that the clearing cleared ("), "one outline keeps its text: {e}");
    let part = |of: &str| placed(refuse("could plan only part of the pocket, or only by a fallback"), -2.0, of).to_string();
    assert!(part(", in outline 3 of 3").contains("V2 adaptive is refused: at Z-2.000, in outline 3 of 3, could plan only part of the pocket"), "{}", part(", in outline 3 of 3"));
    assert_eq!(part(""), refuse("could plan only part of the pocket, or only by a fallback").to_string());
    assert_eq!(emit_place(3, Some(4), 3, 2), " (outline 2 of 2, level 1, step 5)");
    assert_eq!(emit_place(2, None, 3, 2), " (outline 1 of 2, level 3)");
}

/// #8778 review: a real refusal of the converter, on a hand-made plan of
/// four levels (two outlines of two levels), reaches `emitted` and names its
/// outline and its level within the outline. One outline keeps the text.
#[test]
fn a_refusal_of_the_converter_names_its_outline_and_its_level_within_it() {
    let plan = Plan::new(vec![]).expect("an empty plan");
    let flat = WorkPlane::setup_xy(-1.0).expect("plane");
    let tilted = WorkPlane::planar([0.0, 0.0, -2.0], [0.0, 0.6, 0.8], [1.0, 0.0, 0.0]).expect("plane");
    let refused_at = |planes: &[WorkPlane]| {
        let levels: Vec<LevelPlan<'_>> = planes.iter().map(|&plane| LevelPlan { plan: &plan, plane }).collect();
        let h = EmitHeights::new(10.0, 0.0).expect("heights");
        let f = EmitFeeds::new(600.0, 200.0, 200.0).expect("feeds");
        emit_levels(&levels, h, f).expect_err("the tilted plane is refused")
    };
    let e = refused_at(&[flat, flat, flat, tilted]);
    assert_eq!(e.level(), Some(3));
    let text = emitted(e, &[-1.0, -2.0], &[(), (), ()]).to_string();
    assert!(text.contains("is refused: kernel plan to toolpath: ") && text.contains("(outline 2 of 3, level 2)"), "{text}");
    let text = emitted(refused_at(&[flat, flat, flat, tilted]), &[-1.0, -2.0, -3.0], &[(), ()]).to_string();
    assert!(text.contains("(outline 2 of 2, level 1)"), "{text}");
    let text = emitted(refused_at(&[flat, tilted]), &[-1.0, -2.0], &[()]).to_string();
    assert!(text.contains("(level 2)") && !text.contains("outline"), "one outline keeps the converter's text: {text}");
}

/// #7800, #8858 review: a faceted wall that is neither round nor straight
/// (a 36-chord ellipse) is planned: each chord of the finish lap is one G1
/// move (the chord fallback of `fit_lap`), and no sample of a feed move
/// comes nearer a facet than the tool radius less the 0.005 mm fit.
#[test]
fn a_faceted_ellipse_is_planned_with_one_line_move_per_chord_and_no_gouge() {
    let (a, b, n, rot): (f64, f64, usize, f64) = (11.29, 10.89, 36, 0.7);
    let pts: Vec<Point2> = (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            let (x, y) = (a * t.cos(), b * t.sin());
            Point2::new(x * rot.cos() - y * rot.sin(), x * rot.sin() + y * rot.cos())
        })
        .collect();
    let p = PocketParams { tool_diameter: 8.73, stepover: 2.13, bottom_z: -3.72, stepdown: 1.92, helix_radius: 4.0, ..params() };
    let walls = Region::new(vec![Ring::new(pts.clone()).expect("ellipse")]).expect("region");
    let path = adaptive_v2(&p, AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect("planned");
    let feeds = || path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed);
    let level = |m: &&crate::cl::Move| (m.from.z - m.to.z).abs() < 1e-9;
    let lines = feeds().filter(level).filter(|m| m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1.0).count();
    assert!(lines >= n, "a line move for each of the {n} chords: {lines}");
    let r = 0.5 * p.tool_diameter;
    let edge_d = |x: f64, y: f64| {
        (0..n).map(|i| (pts[i], pts[(i + 1) % n])).map(|(u, v)| {
            let (dx, dy) = (v.x - u.x, v.y - u.y);
            let t = (((x - u.x) * dx + (y - u.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - u.x - t * dx).hypot(y - u.y - t * dy)
        }).fold(f64::INFINITY, f64::min)
    };
    for m in feeds().filter(level) {
        let steps = 40;
        for k in 0..=steps {
            let t = f64::from(k) / f64::from(steps);
            let (x, y) = match &m.arc {
                None => (m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t),
                Some(arc) => {
                    let c = arc.center;
                    let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
                    let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(std::f64::consts::TAU) } else { -(a0 - a1).rem_euclid(std::f64::consts::TAU) };
                    if sweep.abs() < 1e-9 {
                        sweep = if arc.ccw { std::f64::consts::TAU } else { -std::f64::consts::TAU };
                    }
                    let rad = (m.from.x - c.x).hypot(m.from.y - c.y);
                    (c.x + rad * (a0 + sweep * t).cos(), c.y + rad * (a0 + sweep * t).sin())
                }
            };
            assert!(edge_d(x, y) >= r - 0.005 - 1e-9, "a sample nearer a facet than R - 0.005: ({x}, {y}) at {}", edge_d(x, y));
        }
    }
}

/// #7800, #8858 review: two outlines with straight walls are planned one
/// after the other, each with its line moves, and the tool crosses between
/// them only at the clearance plane.
#[test]
fn two_stadium_outlines_are_planned_each_with_line_moves_on_its_walls() {
    let moved = |dy: f64| {
        let s = stadium(5.5, 8.0);
        Ring::new(s.points().iter().map(|q| Point2::new(q.x, q.y + dy)).collect()).expect("stadium")
    };
    let walls = Region::new(vec![moved(-12.0), moved(12.0)]).expect("region");
    let path = adaptive_v2(&few_turns(), AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).expect("planned");
    let long_lines = |low: bool| {
        path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed && m.arc.is_none() && (m.to.x - m.from.x).abs() > 10.0 && (m.to.y < 0.0) == low).count()
    };
    assert!(long_lines(true) >= 2 && long_lines(false) >= 2, "a line move on each straight wall of each outline");
    for m in &path.moves {
        if (m.from.y < 0.0) != (m.to.y < 0.0) {
            assert!(m.kind == crate::cl::MoveKind::Rapid && m.from.z >= 10.0 - 1e-9 && m.to.z >= 10.0 - 1e-9, "a crossing below the clearance plane: {m:?}");
        }
    }
}
