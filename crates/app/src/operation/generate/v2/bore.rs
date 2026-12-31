//! Bore under the V2 path planner (#4889): the job's inputs for
//! `machining2d::bore_v2`, built from the operation's parameters and the job
//! values that `generate` resolved, what stands at each hole and what a drill
//! ahead opened there, each option that the V2 planner does not honour refused
//! by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`.

use super::circular::{Gen, bands_of, job_refusal, max_ramp, standing, told};
use crate::cl::Toolpath;
use crate::drilling::Hole;
use crate::geo2d::{Point2, Region};
use crate::links::Links;
use crate::machining2d::{self, BoreHole, BoreParams, BoreV2Job, GenError, HoleFacts, PassStart, V2_BORE};
use crate::operation::OpParams;
use crate::operation::bore_ahead::drilled_radius;
use crate::operation::break_through::{Broke, deepest};
use crate::operation::drill_prior::PriorCell;
use crate::operation::heights::ResolvedHeights;
use crate::operation::planner_choice::V2_EXPERIMENTAL;
use crate::operation::top_stock::LevelStock;

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_BORE} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// The parameters of the kernel from the ones of the operation, and the order of the levels. The holes in the order of the
/// picks, the heights, the tool and the links are values of the job.
fn of_params(params: &OpParams, d: f64, links: Links, hl: &ResolvedHeights) -> Result<(BoreParams, PassStart), GenError> {
    let OpParams::Bore {
        clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stock_to_leave, stepdown, feed, plunge_feed, climb, tolerance, holes, links: _, break_through, strategy, pass_start, entry, picks: _,
    } = params
    else {
        return Err(GenError::Invalid("the V2 Bore planner was called for a different operation kind".to_string()));
    };
    let bore = |h: &Hole| BoreHole { xy: h.xy, radius: h.radius, top_z: h.entry_z, floor_z: hl.bottom.unwrap_or(h.floor_z), through: h.through, stepped: h.stepped };
    let p = BoreParams {
        // The picked first and last hole (#3328): no other pick exists on this page.
        holes: params.holes_in_pick_order(holes).map_err(GenError::Invalid)?.iter().map(bore).collect(),
        tool_diameter: d,
        corner_radius: 0.0,
        stock_to_leave: *stock_to_leave,
        stepdown: *stepdown,
        // #1557: the stated break-through, the one of the drill by default.
        through_allowance: break_through.unwrap_or(crate::drilling::THROUGH_CLEAR),
        clearance_z: hl.clearance,
        retract_z: hl.retract,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        tolerance: *tolerance,
        entry: *entry,
        helix_radius: 1.0,
        strategy: *strategy,
        links,
    };
    Ok((p, *pass_start))
}

/// True when V2 refuses no setting of this Bore by itself, so a V2 path of it can exist: the stamp (#8181) reads it. A
/// refused setting keeps the old path current under V2.
pub(in crate::operation) fn settings_planned(params: &OpParams) -> bool {
    let OpParams::Bore { mut links, .. } = *params else { return false };
    links.approach.stock_top = None; // a value of the job, not a setting
    let hl = ResolvedHeights { clearance: 1.0, top: Some(0.0), bottom: None, face_top: None, retract: None };
    of_params(params, 1.0, links, &hl).is_ok_and(|(p, start)| machining2d::bore_v2_settings(&p, start))
}

/// What stands at one hole at the start of the operation, and what a drill ahead opened there down to the lowest stock that
/// the hole cuts. The drill is read by its moves and its point: no slack, so a hole that is a little too narrow or too
/// short is never taken as open. The grid and the drills are the ones that each copy of a pattern folder has (#9212); where
/// the grid does not tell the stock of each place, the raw top counts (`told`).
fn facts_of(p: &BoreParams, h: &BoreHole, bands: &[machining2d::Band], (raw, bottom): (f64, f64), (ls, prior, g): (&LevelStock<'_>, &mut PriorCell, &Gen<'_>)) -> HoleFacts {
    let rc = h.radius - p.stock_to_leave - 0.5 * p.tool_diameter;
    let mut stands = |r: f64| if rc + r > 0.0 && told(g, h.xy, rc + r) { standing(ls, prior, raw, h.xy, rc + r) } else { raw };
    let tip = if h.through { h.floor_z - p.through_allowance } else { h.floor_z };
    let hole = Hole { xy: h.xy, radius: h.radius, entry_z: h.top_z, floor_z: h.floor_z, through: h.through, stepped: h.stepped };
    HoleFacts {
        stands: stands(0.5 * p.tool_diameter),
        beside: bands.iter().map(|b| stands(b.r)).collect(),
        open: g.planner.opened.open(|drills| drilled_radius(drills, &hole, tip.max(bottom))),
    }
}

/// The machined area, the V2 path and the break-through of one Bore job. `region` gives the area after each refusal of the
/// job. Each hole is read by itself: the highest stock over it and beside it, and the drills ahead.
pub(in crate::operation::generate) fn plan(
    params: &OpParams,
    g: Gen<'_>,
    (ls, prior): (&LevelStock<'_>, &mut PriorCell),
    region: impl FnOnce() -> Result<Region, GenError>,
) -> Result<(Region, Toolpath, Option<Broke>), GenError> {
    if let Some(why) = job_refusal(&g) {
        return Err(refuse(why));
    }
    let (p, pass_start) = of_params(params, g.d, g.links, &g.hl)?;
    let (Some(raw_top), Some((lo, _))) = (g.links.approach.stock_top, g.aabb) else { return Err(refuse("needs the top and the bottom of the stock")) };
    let area = region()?;
    let (flute, bands) = bands_of(&g);
    // The fixtures only, each as its box: the part is judged by the shared laws, as on the old planner.
    let (_, _, obstacles) = super::face::steel_of(&[], g.fixtures, g.names, [&[], &[]], f64::NEG_INFINITY);
    let holes: Vec<HoleFacts> = p.holes.iter().map(|h| facts_of(&p, h, &bands, (raw_top, lo.z), (ls, &mut *prior, &g))).collect();
    let proved = g.proved();
    let job = BoreV2Job { raw_top, stock_bottom: lo.z, flute, bands: &bands, max_ramp: max_ramp(g.tool), holes: &holes, obstacles: &obstacles, meshes: &proved };
    let mut path = machining2d::bore_v2(&p, pass_start, &job)?;
    if let (Some(top), [h, ..]) = (g.hl.top, p.holes.as_slice())
        && p.holes.iter().all(|h| (h.top_z - top).abs() > 1e-6)
    {
        path.notes.push(format!("{V2_BORE}: Top of Part (Z{top:.3}) is not used: each hole starts over the stock that stands at its own mouth (the first one at Z{:.3})", h.top_z));
    }
    path.notes.push(format!("{V2_EXPERIMENTAL} the path kernel planned this Bore; it can be shown and simulated, and it cannot be posted"));
    let run = p.through_allowance;
    let tips = p.holes.iter().filter(|h| h.through).map(|h| (Point2::new(h.xy.x, h.xy.y), h.floor_z - run));
    Ok((area, path, deepest(tips, run)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::OpType;

    fn seed(edit: impl Fn(&mut OpParams)) -> OpParams {
        let mut p = crate::operation::seed_params(OpType::Bore.ordinal());
        if let OpParams::Bore { holes, .. } = &mut p {
            *holes = vec![Hole { xy: Point2::new(1.0, 2.0), radius: 8.0, entry_z: 20.0, floor_z: 0.0, through: true, stepped: false }];
        }
        edit(&mut p);
        p
    }

    #[test]
    fn each_setting_that_v2_does_not_plan_is_no_planned_setting() {
        use crate::machining2d::BoreStrategy;
        use crate::machining3d::Entry3D;
        let helical = BoreStrategy::Helical { spring_pass: true };
        type Edit = fn(&mut OpParams);
        assert!(settings_planned(&seed(|_| ())));
        assert!(settings_planned(&seed(|p| if let OpParams::Bore { entry, .. } = p { *entry = Entry3D::Helix })));
        assert!(settings_planned(&seed(|p| if let OpParams::Bore { strategy, .. } = p { *strategy = BoreStrategy::Helical { spring_pass: true } })));
        let refused: [Edit; 5] = [
            |p| if let OpParams::Bore { entry, .. } = p { *entry = Entry3D::Ramp },
            |p| if let OpParams::Bore { pass_start, .. } = p { *pass_start = PassStart::Outside },
            |p| if let OpParams::Bore { entry, links, .. } = p { (*entry, links.approach.helix_angle) = (Entry3D::Helix, 45.0) },
            |p| if let OpParams::Bore { links, .. } = p { links.level = crate::links::Link::KeepDown },
            |p| if let OpParams::Bore { links, .. } = p { links.approach.compensation = crate::links::Compensation::Control },
        ];
        for (k, edit) in refused.into_iter().enumerate() {
            assert!(!settings_planned(&seed(edit)), "{k}");
        }
        let both = seed(|p| if let OpParams::Bore { strategy, entry, .. } = p { (*strategy, *entry) = (helical, Entry3D::Helix) });
        assert!(!settings_planned(&both) && !settings_planned(&crate::operation::seed_params(OpType::Pocket.ordinal())));
    }

    #[test]
    fn the_typed_numbers_reach_the_kernel() {
        let p = seed(|p| {
            let OpParams::Bore { break_through, stock_to_leave, stepdown, climb, tolerance, .. } = p else { return };
            (*break_through, *stock_to_leave, *stepdown, *climb, *tolerance) = (None, 0.3, 2.5, false, 0.004);
        });
        let hl = |bottom| ResolvedHeights { clearance: 40.0, top: Some(20.0), bottom, face_top: None, retract: Some(25.0) };
        let (k, start) = of_params(&p, 10.0, Links::PLANAR, &hl(None)).expect("a Bore");
        assert_eq!((k.through_allowance, k.stock_to_leave, k.stepdown, k.climb, k.tolerance, k.clearance_z, k.retract_z), (1.0, 0.3, 2.5, false, 0.004, 40.0, Some(25.0)));
        assert_eq!((k.holes[0].floor_z, k.holes[0].top_z, start), (0.0, 20.0, PassStart::Auto));
        assert_eq!(of_params(&p, 10.0, Links::PLANAR, &hl(Some(4.0))).expect("a Bore").0.holes[0].floor_z, 4.0, "a typed Bottom is the floor of each hole");
        let other = crate::operation::seed_params(OpType::Pocket.ordinal());
        assert!(of_params(&other, 10.0, Links::PLANAR, &hl(None)).is_err());
    }
}
