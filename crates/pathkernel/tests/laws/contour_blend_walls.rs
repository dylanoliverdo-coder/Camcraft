//! #8831, the fit law of a blended contour lap for each wall by itself
//! (`docs/decisions/8831-blend-wall-floors.md`): as the path emits it, the fitted blended lap comes
//! no nearer to a wall edge than the fitted sharp lap does, or than the tool radius where the sharp
//! lap stays farther off that edge than the radius.
//!
//! The measure is independent of the stage: points sampled on each part, an arc about its centre on
//! the lattice of the path, at the radius of its start and at that of its end.
//! Provenance: plane geometry; no vendor material consulted.

use super::boundary_field::{TOL, p, poly};
use super::common::{square_region, tool};
use super::contour_recipe::leads;
use super::finish_lap::{LEAVE, center, loops_of};
use camcraft_pathkernel::boundary::corner_places;
use camcraft_pathkernel::engine::PlannerEngine;
use camcraft_pathkernel::finish::LeadKind;
use camcraft_pathkernel::fit::FitPart;
use camcraft_pathkernel::order::Direction;
use camcraft_pathkernel::recipe_contour::{ContourCleared, ContourPlan, ContourRecipe, contour_recipe};
use camcraft_pathkernel::{Bounds, MaterialSide, Point2, Region, Selection, Verdict, WorkPlane, region};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The tool radius of these laws (D6).
const R: f64 = 3.0;

/// The pocket of #8831: an inside corner at (2, 2), whose round sets the least distance of the
/// whole lap (2.995), and a chamfer from (-17, 20) to (-20, 17).
const POCKET: [(f64, f64); 7] = [(-20.0, -20.0), (20.0, -20.0), (20.0, 2.0), (2.0, 2.0), (2.0, 20.0), (-17.0, 20.0), (-20.0, 17.0)];

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn to_edge(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    dist(q, p(a.x + t * dx, a.y + t * dy))
}

/// Points of one part as the path emits it, 401 for a line and for each radius of an arc.
fn points(part: &FitPart) -> Vec<Point2> {
    let (from, to) = (part.from(), part.to());
    let steps = || (0..=400).map(|k| f64::from(k) / 400.0);
    let Some(arc) = part.arc() else {
        return steps().map(|t| p(from.x + t * (to.x - from.x), from.y + t * (to.y - from.y))).collect();
    };
    let on = |v: f64| (v * 1e6).round() / 1e6;
    let o = p(on(arc.centre().x), on(arc.centre().y));
    let a0 = (from.y - o.y).atan2(from.x - o.x);
    let turn = ((to.y - o.y).atan2(to.x - o.x) - a0).rem_euclid(TAU);
    let sweep = if arc.ccw() { turn } else { turn - TAU };
    [dist(from, o), dist(to, o)].into_iter().flat_map(|r| steps().map(move |t| p(o.x + r * (a0 + t * sweep).cos(), o.y + r * (a0 + t * sweep).sin()))).collect()
}

/// The least distance of the fitted laps of `plan` to each edge of the closed `wall`.
fn to_walls(plan: &ContourPlan, wall: &[Point2]) -> Vec<f64> {
    let pts: Vec<Point2> = plan.arcs.iter().flat_map(|a| a.lap.iter().flat_map(points)).collect();
    let edge = |i: usize| pts.iter().map(|q| to_edge(*q, wall[i], wall[(i + 1) % wall.len()])).fold(f64::INFINITY, f64::min);
    (0..wall.len()).map(edge).collect()
}

/// Each fitted lap of `plan` runs from the start of its finish lap to its end with no gap.
fn joined(plan: &ContourPlan) {
    for (lap, arcs) in plan.finish.laps.iter().zip(&plan.arcs) {
        let (pts, parts) = (lap.lap(), &arcs.lap);
        assert_eq!((parts.first().map(FitPart::from), parts.last().map(FitPart::to)), (pts.first().copied(), pts.last().copied()), "the ends of the lap");
        assert!(parts.windows(2).all(|w| w[0].to() == w[1].from()), "no gap: {parts:?}");
    }
}

/// The plan of `wall` roughed to the leave of 0.2, with the blend `rho`.
fn plan(wall: &[Point2], rho: Option<f64>, direction: Direction) -> Result<ContourPlan, String> {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let selection = Selection::face(wall.to_vec(), vec![]).unwrap();
    let plane = WorkPlane::setup_xy(-4.0).unwrap();
    let rough = region(&selection, MaterialSide::Inside, &bounds, plane, tool(R, false), LEAVE).unwrap();
    let (cuts, places) = (loops_of(center(&rough)), corner_places(&rough, LEAVE, TOL).unwrap());
    let rc = ContourRecipe {
        engine: PlannerEngine::New,
        selection: &selection,
        bounds: &bounds,
        plane,
        tool: tool(R, false),
        side: MaterialSide::Inside,
        direction,
        leave: LEAVE,
        tol: TOL,
        cleared: ContourCleared { cuts: &cuts, swept: center(&rough), places: &places },
        leads: leads(LeadKind::Arc, FRAC_PI_2, 0.0),
        entry: None,
        blend: rho,
    };
    match contour_recipe(&rc) {
        Ok(Verdict::Done { out, .. }) => Ok(out),
        Ok(v) => Err(format!("{v:?}")),
        Err(e) => Err(e.text().to_string()),
    }
}

#[test]
fn contour_blend_a_fitted_lap_comes_no_nearer_to_any_wall_edge_than_the_sharp_lap() {
    let wall = poly(&POCKET);
    let mut nearer = Vec::new();
    for direction in [Direction::Climb, Direction::Conventional] {
        let sharp = to_walls(&plan(&wall, None, direction).expect("the sharp lap plans"), &wall);
        // The least distance of the whole lap is the round at the inside corner; the chamfer has
        // the full radius, which that least distance would hide.
        assert!(sharp[2] < R - 0.004 && (sharp[5] - R).abs() < 1e-5, "{direction:?}: {sharp:?}");
        for rho in [0.5, 1.0, 1.5, 2.0, 2.5, 3.0] {
            let blended = plan(&wall, Some(rho), direction).unwrap_or_else(|e| panic!("{direction:?} blend {rho}: refused: {e}"));
            assert!(blended.blend.is_some_and(|b| b.turns > 0), "{direction:?} blend {rho}: turns are blended");
            joined(&blended);
            for (edge, (b, s)) in to_walls(&blended, &wall).into_iter().zip(&sharp).enumerate() {
                // 1e-5: the spacing of the sampled points.
                if b < s.min(R) - 1e-5 {
                    nearer.push(format!("{direction:?} blend {rho}, edge {edge}: {b:.4} against {s:.4}"));
                }
            }
        }
    }
    assert!(nearer.is_empty(), "nearer to a wall than the sharp lap: {nearer:#?}");
}
