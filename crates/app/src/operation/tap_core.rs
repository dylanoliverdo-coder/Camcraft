//! Issue #266 (and #6125, a tap drill paired with its thread): a tap's feed moves judged at its thread's core - generate's re-reading of the cutting laws' `Gouge` convictions with `tool_law::cutting_radius` (ISO 724 basic minor diameter); our own reading of tapping practice (a tap rides a hole drilled at tap-drill size and cuts only the thread band), no vendor material consulted.

use crate::drilling::CycleChoice;
use crate::geometry::Triangle;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind};
use crate::verify::{TappedHole, Warning, inside_the_tapped_wall};

/// The tool a tap's cutting moves are judged as: `tool` with its
/// diameter cut to its thread's minor (core) diameter, or `None` when
/// the re-reading does not apply - not a Tap-kind tool, not a Z drill
/// cycle (a thread mill or a cross hole keeps its full verdict), or a
/// pitch too coarse to leave a core (`cutting_radius` refuses it, and
/// the full-diameter verdict stands: it can only over-report).
///
/// #6125: a plain drill paired with its thread (`pair`, the diameter
/// allowance [`super::tap_pair::pair_of`] gives: the thread's 6H TD1) is
/// judged the same way, at its diameter less that allowance: it may cut
/// the hole's wall inside the thread's minor-diameter band and no further.
#[must_use]
pub(super) fn core_tool(tool: &Tool, params: &OpParams, pair: Option<f64>) -> Option<Tool> {
    if let Some(allow) = pair.filter(|_| tool.kind != ToolKind::Tap) {
        let diameter = tool.diameter - allow;
        return (matches!(params, OpParams::Drill { .. }) && diameter.is_finite() && diameter > 0.0 && diameter < tool.diameter)
            .then(|| Tool { diameter, ..tool.clone() });
    }
    if tool.kind != ToolKind::Tap {
        return None;
    }
    // A tap rides a tap-drill hole only in a tapping cycle; a Tap-kind
    // tool forced into a Drill/Peck/Bore cycle keeps its full verdict.
    if !matches!(
        params,
        OpParams::Drill { cross, cycle: CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap | CycleChoice::Auto, .. }
            if cross.is_empty()
    ) {
        return None;
    }
    let core = super::tool_law::cutting_radius(tool).ok()?;
    let diameter = core * 2.0;
    (diameter.is_finite() && diameter > 0.0 && diameter < tool.diameter)
        .then(|| Tool { diameter, ..tool.clone() })
}

/// Drop each `Gouge` in `warns` that the same laws, run with the tap's
/// core (`judge`, handed [`core_tool`]'s tool), do not raise. Only the
/// cutting verdict is re-read: a tap in a hole narrower than its core,
/// or in solid metal, gouges at the core too and stays convicted; every
/// other warning (rapids, shank, holder, fixtures) keeps the full
/// diameter's verdict, because a tap must never rapid into its thread
/// band.
///
/// The solid law reports a move once - `Gouge` when the flutes hit,
/// else the body - so a full-diameter `Gouge` can hide a shank, neck or
/// holder collision on the same move (#1289 review: a Ø6 shank on an M6
/// tap fed past its flute length into a Ø5 hole). For every move whose
/// `Gouge` is dropped, the core run's body verdicts on that move
/// (`ShankHit`, `SweepHit`, `HolderHit`, `FixtureHit`) are carried in,
/// one per kind and move: the acquittal covers the thread band only.
///
/// #6125: a paired drill (`pair`: its allowance and its `path`) re-reads
/// the same way the `RapidInPart` of a rapid that stays on a hole's axis:
/// its retract runs in the kerf its own feed cut, inside the thread's
/// minor band. A rapid between holes, and a tap's rapids, keep the full
/// verdict.
pub(super) fn acquit(
    warns: &mut Vec<Warning>,
    tool: &Tool,
    params: &OpParams,
    pair: Option<(f64, &crate::cl::Toolpath)>,
    judge: impl FnOnce(&Tool) -> Vec<Warning>,
) {
    let on_axis = |at: usize| {
        let (Some((_, path)), OpParams::Drill { holes, .. }) = (pair, params) else { return false };
        let near = |h: &crate::drilling::Hole, x: f64, y: f64| (h.xy.x - x).hypot(h.xy.y - y) <= super::tap_pair::PAIR_AXIS_TOL;
        // Both ends on ONE hole's axis: a rapid from one hole to the next
        // has both ends on an axis too, but not on the same one.
        path.moves.get(at).is_some_and(|m| holes.iter().any(|h| near(h, m.from.x, m.from.y) && near(h, m.to.x, m.to.y)))
    };
    let rapids = pair.is_some() && tool.kind != ToolKind::Tap;
    let reread = |w: &Warning| match w {
        Warning::Gouge { .. } => true,
        Warning::RapidInPart { at } => rapids && on_axis(*at),
        _ => false,
    };
    if !warns.iter().any(reread) {
        return;
    }
    let Some(core) = core_tool(tool, params, pair.map(|(allow, _)| allow)) else { return };
    let at_core = judge(&core);
    let dropped: Vec<usize> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::Gouge { at } | Warning::RapidInPart { at } if reread(w) && !at_core.contains(w) => Some(*at),
            _ => None,
        })
        .collect();
    warns.retain(|w| !reread(w) || at_core.contains(w));
    for w in at_core {
        let Some(key) = body_key(&w) else { continue };
        if dropped.contains(&key.1) && !warns.iter().any(|k| body_key(k) == Some(key)) {
            warns.push(w);
        }
    }
}

/// #10189: whether an operation is a tap whose verdict reads its own wall.
pub(super) fn has_own_wall(tool: &Tool, params: &OpParams) -> bool {
    tool.kind == ToolKind::Tap && core_tool(tool, params, None).is_some()
}

/// #10189: put back each `Gouge` that a tap makes, at its full diameter, in
/// metal that its thread does not own: a facet that stands nearer the axis
/// than the wall of the tapped hole (a smaller lower hole of a stepped one;
/// [`crate::verify::inside_the_tapped_wall`]). [`acquit`] reads the core over
/// the whole part, and a core that fits the smaller hole hides that cut.
///
/// `model` is each body that can draw the hole, `judged` each one that the
/// solid law read, and `judge` runs that law with the full tap on the facets
/// it is handed. `path` is in their frame. Nothing happens for a tool that has no core reading.
pub(super) fn keep_past_own_wall(
    warns: &mut Vec<Warning>,
    tool: &Tool,
    params: &OpParams,
    path: &crate::cl::Toolpath,
    model: &[&[Triangle]],
    judged: &[&[Triangle]],
    judge: impl FnOnce(&[Triangle]) -> Vec<Warning>,
) {
    if !has_own_wall(tool, params) {
        return;
    }
    let holes = tapped_holes(tool, params, path);
    let inside: Vec<Triangle> = judged.iter().flat_map(|f| inside_the_tapped_wall(&holes, model, f)).collect();
    if inside.is_empty() {
        return;
    }
    for w in judge(&inside) {
        if matches!(w, Warning::Gouge { .. }) && !warns.contains(&w) {
            warns.push(w);
        }
    }
}

/// The holes of a tap as its wall law reads them. `path` is in their frame.
fn tapped_holes(tool: &Tool, params: &OpParams, path: &crate::cl::Toolpath) -> Vec<TappedHole> {
    let OpParams::Drill { holes, .. } = params else { return Vec::new() };
    let deepest = |h: &crate::drilling::Hole| {
        let here = path.moves.iter().filter(|m| (m.to.x - h.xy.x).hypot(m.to.y - h.xy.y) <= super::tap_pair::PAIR_AXIS_TOL);
        here.map(|m| m.to.z).reduce(f64::min).unwrap_or(h.floor_z)
    };
    holes
        .iter()
        .map(|h| TappedHole {
            xy: [h.xy.x, h.xy.y],
            radius: h.radius,
            thread_radius: tool.diameter / 2.0,
            entry_z: h.entry_z,
            floor_z: h.floor_z,
            bottom_z: deepest(h),
        })
        .collect()
}

/// The ways round of a tap that cuts past its own wall (#10189), for the first
/// of its holes with metal in it. The diameter is the narrowest place that the
/// tap passes: a record with it names that place as the tapped hole, so the job
/// posts. It is said only where the core of the tap fits there.
fn ways(tool: &Tool, params: &OpParams, path: &crate::cl::Toolpath, model: &[&[Triangle]]) -> String {
    const STOP: &str = " - a tap cuts its thread in one hole only: stop it above a smaller hole on the same axis";
    let holes = tapped_holes(tool, params, path);
    let cut = holes.iter().find(|h| model.iter().any(|m| !inside_the_tapped_wall(&[**h], model, m).is_empty()));
    let width = cut.and_then(|h| crate::verify::narrowest_width(h, model));
    match (width, core_tool(tool, params, None)) {
        (Some(d), Some(core)) if d >= core.diameter => format!(
            "{STOP}, or set the diameter of the hole to its drill size if the smaller hole is the one to tap: \
             the narrowest place that the tap passes is {d:.2} mm wide"
        ),
        _ => STOP.to_owned(),
    }
}

/// The bodies of a job in its own frame, as a generation judges them: the source
/// where it is a part (the stock draws no hole, and its top is over each one),
/// the kept parts and the neighbours.
fn bodies(job: &super::GenJob) -> [Vec<Triangle>; 3] {
    use super::generate::{DepthLaw, depth_law_of};
    let local = |f: &[Triangle]| job.frame.as_ref().map_or_else(|| f.to_vec(), |frame| frame.local_facets(f));
    let part = depth_law_of(&job.params, &job.src, job.part_solid) == DepthLaw::Contain;
    [if part { local(&job.material.facets) } else { Vec::new() }, local(&job.keep_parts), local(&job.neighbour_parts)]
}

/// #10189: [`keep_past_own_wall`] at the post, on the bodies as they stand
/// now. The own wall is read from the bodies that a generation reads (the
/// source, the kept parts and the neighbours), and each body that a
/// generation judges is judged: a body that comes, moves or goes can change
/// which wall is the tap's own, also for the source. So the post and a new
/// generation give one verdict. `path` is in the frame of the job, and
/// `upright` says that its move numbers are those of the posted path.
pub(super) fn own_wall_problem(
    world: &flecs_ecs::prelude::World,
    (name, op): (&str, &crate::operation::Operation),
    job: &super::GenJob,
    path: &crate::cl::Toolpath,
    cutter: &crate::verify::Cutter,
    upright: bool,
) -> Option<String> {
    use super::generate::{DepthLaw, contain_into, stock_to_leave_of};
    use super::keep_law;
    if !has_own_wall(&job.tool, &job.params) {
        return None;
    }
    let local = |f: &[Triangle]| job.frame.as_ref().map_or_else(|| f.to_vec(), |frame| frame.local_facets(f));
    let [source, kept, beside] = bodies(job);
    let model: [&[Triangle]; 3] = [&source, &kept, &beside];
    let stl = stock_to_leave_of(&job.params).max(0.0);
    let cut = |judged: &[&[Triangle]]| {
        let mut warns = Vec::new();
        keep_past_own_wall(&mut warns, &job.tool, &job.params, path, &model, judged, |inside| {
            let mut w = Vec::new();
            contain_into(&mut w, path, inside, cutter, DepthLaw::Keep, stl, job.material.excess, job.material.file_tolerance, &job.params, &[]);
            w
        });
        warns.into_iter().next()
    };
    let first = cut(&model)?;
    let (body, w) = keep_law::kept_parts_named(world, op.setup.as_deref(), &job.params, &job.src, job.part_solid)
        .into_iter()
        .find_map(|(part, facets)| cut(&[&local(&facets)]).map(|w| (format!("part '{part}'"), w)))
        .unwrap_or_else(|| ("the part of its source".to_owned(), first));
    let what = if upright { format!(" ({w})") } else { String::new() };
    Some(format!(
        "{name} now cuts {body}{what}, past the wall of the hole that it taps - a part moved, or was added or removed, since it was generated; regenerate it{}",
        ways(&job.tool, &job.params, path, &model)
    ))
}

/// #10189: what the post and the verify findings say after a tap's `Gouge`:
/// the ways round. A counterbore that is not wider than the thread, with a
/// record at the nominal radius, has the shape of a smaller lower hole, so the
/// user has to say which hole is tapped. Empty for each other warning and tool.
/// `path` is the generated path of the operation `name`.
pub(crate) fn way_round(world: &flecs_ecs::prelude::World, w: &Warning, (name, op): (&str, &crate::operation::Operation), path: &crate::cl::Toolpath) -> String {
    let tap = || crate::model::find_by_name(world, &op.tool).and_then(|e| crate::model::tool_of(world, &e));
    if !matches!(w, Warning::Gouge { .. }) || !tap().is_some_and(|t| has_own_wall(&t, &op.params)) {
        return String::new();
    }
    // A job that cannot be read again has its own refusal.
    let Ok(job) = super::collect_job(world, op, name) else { return String::new() };
    let [source, kept, beside] = bodies(&job);
    let local = job.frame.as_ref().map(|f| super::kept_rejudge::local_path(f, path));
    ways(&job.tool, &job.params, local.as_ref().unwrap_or(path), &[&source, &kept, &beside])
}

/// A body verdict's kind and move: the warnings a fluted-edge `Gouge`
/// can mask on its move. `None` for every other warning.
fn body_key(w: &Warning) -> Option<(u8, usize)> {
    match w {
        Warning::ShankHit { at, .. } => Some((0, *at)),
        Warning::SweepHit { at, .. } => Some((1, *at)),
        Warning::HolderHit { at, .. } => Some((2, *at)),
        Warning::FixtureHit { at, .. } => Some((3, *at)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "tap_core_tests.rs"]
mod tests;
