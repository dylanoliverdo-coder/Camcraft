//! Closed placed DXF chains for 2D Chamfer (#4649).
//! Provenance: existing CamCraft sketch identity/placement and public chamfer-mill cone geometry.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region, SCALE};
use crate::machining2d::{self, ChamferParams, GenError, Side};

use super::contour_sketch::{SketchContourPlan, can_group_natural};
use super::contour_sketch_pick::collect_chains;
use super::{AreaCtx, FeatureSel, OpParams, SrcRef, apply_area_controls, dxf_outline, dxf_way_out, stitch};

// Depth budget in mm; geo2d's lattice unit is 1e-6 mm. See the #4649 decision.
const PAIR_GRID_DEPTH: f64 = 16e-6;

#[path = "chamfer_pair.rs"]
mod pair;

pub(crate) fn is_sketch_chamfer(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::Chamfer2D { .. })
        && (!crate::sketch_model::source_profiles(world, src).is_empty()
            // Typed sketch picks remain drawings when their profile is gone.
            // A failed source lookup cannot grant bevel credit to a cache.
            || matches!(src, SrcRef::Selection(items) if items.iter().any(|g|
                matches!(g.feature, FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)))))
}

pub(super) fn resolve_plan(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
) -> Result<SketchContourPlan, GenError> {
    let OpParams::Chamfer2D { tolerance, side, climb, .. } = params else {
        return Err(GenError::Invalid("not a 2D Chamfer operation".into()));
    };
    dxf_outline::refuse_broken_outline(world, src, dxf_outline::Cut::Chamfer)?;
    let items = collect_chains(world, src, *tolerance, *side, *climb, &[])?;
    let mut region_loops = Vec::with_capacity(items.len());
    // Validate the entire selection before making any path: an open chain
    // must not disappear from a mixed profile's generated result.
    for item in &items {
        if !item.closed {
            // #5621: a drawn open chain states no material side, and a
            // sketch chamfer gets no edge-break credit to judge it by.
            // Name the two selections that do cut an open edge, and the ends
            // of the chain: an outline with a small gap looks closed (#9574).
            let ends = dxf_outline::open_ends(world, &item.entity, item.chain_id).map(|s| format!(" {s}")).unwrap_or_default();
            return Err(GenError::Invalid(format!(
                "{} is an open sketch chain - 2D Chamfer cuts a drawn chain only when it is closed, \
                 because an open drawing gives no material side; to chamfer an open edge of the part, \
                 pick that edge on the model (an open model edge takes its side from the wall under it), \
                 or close the drawn chain.{ends} {}",
                item.label,
                dxf_way_out::FRAME
            )));
        }
        region_loops.push(Loop::new(item.pts.clone())?);
    }
    // Inspect singleton regions before their union can hide an internal edge,
    // and before Auto's per-profile nesting error can suggest a side change.
    // The planner cuts sampled regions, not the original analytic curves.
    // Check both overlap width and penetration into either sampled region:
    // a thin tongue can reach deeply even when it retains no inset disc.
    // Near-nested analytic curves can cross after sampling and refuse here;
    // acceptance is not a certificate about the original analytic curves.
    let regions = region_loops.iter().map(|ring| Region::new(vec![ring.clone()]))
        .collect::<Result<Vec<_>, _>>()?;
    for (item, region) in items.iter().zip(&regions) {
        if region.is_empty() {
            return Err(GenError::Invalid(format!(
                "{}: shape is too thin to keep on the grid - 2D Chamfer needs a nonempty sampled closed chain",
                item.label,
            )));
        }
    }
    let boxes = regions.iter().map(Region::bounds).collect::<Vec<_>>();
    // Lazy preparation preserves the existing separated-box skip. Every
    // region that needs a pair check gets one index, shared by all its pairs.
    let prepared = regions.iter().map(|_| std::cell::OnceCell::new()).collect::<Vec<_>>();
    for (index, region) in regions.iter().enumerate() {
        for (other, previous) in regions[..index].iter().enumerate() {
            if separated_boxes(boxes[index], boxes[other]) {
                continue;
            }
            let allowance = items[index].sample_error + items[other].sample_error + PAIR_GRID_DEPTH;
            if !allowance.is_finite() {
                return Err(GenError::Invalid(format!(
                    "{} and {}: cannot bound sketch sampling error",
                    items[other].label, items[index].label,
                )));
            }
            // A closed-polygon Boolean can erase a deep but very thin
            // crossing. Retained boundary witnesses must precede that exit.
            let a = prepared[index].get_or_init(|| pair::Prepared::new(region));
            let b = prepared[other].get_or_init(|| pair::Prepared::new(previous));
            let conflict = match (a, b) {
                (Ok(a), Ok(b)) => pair::boundary_conflict(a, b, allowance),
                _ => Err(()),
            }.map_err(|()| GenError::Invalid(format!(
                "{} and {}: cannot determine sampled boundary relation",
                items[other].label, items[index].label,
            )))?;
            if conflict {
                return Err(GenError::Invalid(format!(
                    "{} and {}: sampled boundaries conflict - 2D Chamfer needs nonconflicting sampled closed chains; change the drawing or selection",
                    items[other].label, items[index].label,
                )));
            }
            let intersection = region.intersect(previous)?;
            if intersection.is_empty() {
                continue; // no closed overlap and no retained-boundary witness
            }
            let ours = region.difference(previous)?;
            let theirs = previous.difference(region)?;
            let reason = match (!ours.is_empty(), !theirs.is_empty()) {
                (true, true) => {
                    // Retain the width refusal and also test penetration.
                    // Round erosion uses the existing one-grid-unit bridge.
                    // A remnant thinner than that grid can still disappear.
                    let wide = !intersection.offset_fine(-allowance / 2.0, 1e-6)?.is_empty();
                    let conflict = wide
                        || !region.intersect(&previous.offset_fine(-allowance, 1e-6)?)?.is_empty()
                        || !previous.intersect(&region.offset_fine(-allowance, 1e-6)?)?.is_empty();
                    conflict.then_some("sampled boundaries conflict")
                }
                (false, false) => Some("coincident sampled boundaries"),
                _ => {
                    let remainder = if !ours.is_empty() { &ours } else { &theirs };
                    // Strict containment leaves one shell and one hole. A
                    // contained strip that shares two sides can leave two
                    // shells, so loop count alone is not sufficient.
                    let mut holes = 0;
                    for ring in remainder.loops() {
                        let Some(ccw) = pair::grid_winding(ring.points()) else {
                            return Err(GenError::Invalid(format!(
                                "{} and {}: cannot determine sampled boundary winding",
                                items[other].label, items[index].label,
                            )));
                        };
                        holes += usize::from(!ccw);
                    }
                    (remainder.loops().len() != 2 || holes != 1)
                        .then_some("contained sampled boundaries share an edge")
                }
            };
            if let Some(reason) = reason {
                return Err(GenError::Invalid(format!(
                    "{} and {}: {reason} - 2D Chamfer needs nonconflicting sampled closed chains; change the drawing or selection",
                    items[other].label, items[index].label,
                )));
            }
        }
    }
    let mut inside = 0usize;
    for item in &items {
        let Some(side) = item.eff_side else {
            // The reason starts with the name of the chain.
            let why = item.auto_role_err.clone().unwrap_or_else(|| format!("{}: the chain has no unambiguous material side", item.label));
            return Err(GenError::Invalid(
                why.replace(dxf_way_out::CONTOUR, dxf_way_out::CHAMFER)
                    .replace(dxf_way_out::HATCH, dxf_way_out::HATCH_CHAMFER)
                    .replace(dxf_way_out::CROSSING, dxf_way_out::CROSSING_CHAMFER),
            ));
        };
        inside += usize::from(side == Side::Inside);
    }
    let notes = vec![format!(
        "DXF sketch chamfer: {} outside, {inside} inside closed chains",
        items.len().saturating_sub(inside)
    )];
    Ok(SketchContourPlan { items, region_loops, notes, others: Vec::new() })
}

// Use exactly the Boolean bridge's monotone quantizer on the normalized
// region extrema. A strict gap on this integer grid means no quantized
// segment or interior can meet; contact still takes the full Boolean path.
fn separated_boxes(a: Option<(Point2, Point2)>, b: Option<(Point2, Point2)>) -> bool {
    let (Some((amin, amax)), Some((bmin, bmax))) = (a, b) else { return false };
    let q = |v: f64| (v * SCALE).round() as i64;
    q(amax.x) < q(bmin.x) || q(bmax.x) < q(amin.x)
        || q(amax.y) < q(bmin.y) || q(bmax.y) < q(amin.y)
}

pub(super) fn account(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
) -> (Vec<String>, Option<String>, Option<bool>) {
    match resolve_plan(world, src, params) {
        Ok(plan) => {
            let first = plan.items.first().and_then(|item| item.eff_side);
            let inside = first.and_then(|side| {
                plan.items.iter().all(|item| item.eff_side == Some(side))
                    .then_some(side == Side::Inside)
            });
            (plan.notes, None, inside)
        }
        Err(error) => (Vec::new(), Some(error.to_string()), None),
    }
}

pub(super) fn generate_plan(
    plan: SketchContourPlan,
    cp: &ChamferParams,
    tolerance: f64,
    area: Option<AreaCtx>,
) -> Result<(Region, Toolpath), GenError> {
    let raw = plan.region()?.ok_or_else(|| GenError::Empty("no closed sketch chains to chamfer".into()))?;
    let region = apply_area_controls(raw, area.as_ref())?;
    let closed = plan.items.iter().collect::<Vec<_>>();
    if can_group_natural(&closed, cp.climb) {
        // Preserve the region's hole winding and the kernel's checks
        // against offset rides merging with neighboring selected loops.
        let mut path = machining2d::chamfer_with_tolerance(
            &region, &ChamferParams { inside: false, ..*cp }, tolerance,
        )?;
        path.notes.extend(plan.notes);
        return Ok((region, path));
    }

    let notes = plan.notes;
    let mut chains = Vec::with_capacity(plan.items.len());
    for item in plan.items {
        let raw = Region::new(vec![Loop::new(item.pts)?])?;
        let inside = item.eff_side == Some(Side::Inside);
        let mut local_area = area.clone();
        if let Some(ctx) = &mut local_area {
            ctx.contour_side(inside);
        }
        let region = apply_area_controls(raw, local_area.as_ref())?;
        chains.push(ChainRide { label: item.label, region, inside, climb: item.eff_climb });
    }
    check_neighbor_rides(&chains, cp.minimum_cone_radius)?;
    chains.sort_by(|a, b| b.region.area().abs().total_cmp(&a.region.area().abs()));
    let mut path = Toolpath::new(Vec::new());
    for chain in chains {
        let p = ChamferParams { inside: chain.inside, climb: chain.climb, ..*cp };
        let mut next = machining2d::chamfer_with_tolerance(&chain.region, &p, tolerance)
            .map_err(|error| error.after_moves(&path.moves))?;
        // stitch owns moves/cycles/compensation, not this planner's notes
        // or existing edge-break metadata. Preserve both for every loop.
        let breaks = std::mem::take(&mut next.breaks);
        let notes = std::mem::take(&mut next.notes);
        path = if path.moves.is_empty() { next } else { stitch(path, next) };
        path.breaks.extend(breaks);
        path.notes.extend(notes);
    }
    path.notes.extend(notes);
    Ok((region, path))
}

struct ChainRide {
    label: String,
    region: Region,
    inside: bool,
    climb: bool,
}

// Explicit sides and separate profiles cannot share an even-odd region:
// that would reinterpret an independently selected boss as a hole. Use
// the same offset geometry to retain their identities and reject rides
// whose swept offset bands overlap. The kernel still checks each ride's
// own loop count and surviving boundary spans.
fn check_neighbor_rides(chains: &[ChainRide], radius: f64) -> Result<(), GenError> {
    if radius == 0.0 || chains.len() < 2 {
        return Ok(());
    }
    let mut bands: Vec<Region> = Vec::with_capacity(chains.len());
    for (index, chain) in chains.iter().enumerate() {
        let shifted = chain.region.offset(if chain.inside { -radius } else { radius })?;
        let band = if chain.inside {
            chain.region.difference(&shifted)?
        } else {
            shifted.difference(&chain.region)?
        };
        for (other, previous) in bands.iter().enumerate() {
            if !band.intersect(previous)?.is_empty() {
                return Err(GenError::Invalid(format!(
                    "the tip offset of {radius} mm makes neighboring rides of {} and {} overlap; pick a smaller offset or select chains with more clearance",
                    chains[other].label, chains[index].label
                )));
            }
        }
        bands.push(band);
    }
    Ok(())
}

#[cfg(test)]
mod pair_tests {
    use super::*;

    #[test]
    fn box_broad_phase_keeps_quantized_contact_and_skips_only_a_strict_grid_gap() {
        let bounds = |x0, y0, x1, y1| Some((Point2::new(x0, y0), Point2::new(x1, y1)));
        let a = bounds(-1.0, -1.0, 0.0, 0.0);
        assert!(!separated_boxes(a, bounds(0.0, -1.0, 1.0, 0.0)), "edge contact");
        assert!(!separated_boxes(a, bounds(0.0, 0.0, 1.0, 1.0)), "point contact");
        assert!(!separated_boxes(a, bounds(0.4e-6, -1.0, 1.0, 0.0)), "gap rounds to contact");
        assert!(separated_boxes(a, bounds(1e-6, -1.0, 1.0, 0.0)), "strict X lattice gap");
        assert!(separated_boxes(bounds(0.0, 1e-6, 1.0, 1.0), a), "strict Y lattice gap");
        assert!(!separated_boxes(a, None), "empty regions use the normal empty Boolean");
    }

    #[test]
    fn remainder_winding_uses_the_exact_grid_at_both_translations() {
        for (x, y) in [(0.0, 0.0), (2968.0, 0.0), (0.0, 2968.0), (2968.0, 2968.0)] {
            let points = vec![Point2::new(x, y), Point2::new(x + 50e-6, y),
                Point2::new(x + 50e-6, y + 50e-6), Point2::new(x, y + 50e-6)];
            let ccw = Loop::new(points.clone()).expect("tiny square");
            let cw = Loop::new(points.into_iter().rev().collect()).expect("reversed tiny square");
            assert_eq!(pair::grid_winding(ccw.points()), Some(true));
            assert_eq!(pair::grid_winding(cw.points()), Some(false));
        }
    }
}
