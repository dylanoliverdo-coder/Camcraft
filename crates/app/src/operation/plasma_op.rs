//! The Plasma Profile operation's seed and generation (#670): the op's
//! stored numbers resolved against the world (heights, the torch's
//! kerf), the picked contours or the model's through-silhouette as the
//! geometry, and `plasma::plasma_profile` run over them.
//!
//! Provenance: our own glue over the motion crate's plasma generator,
//! whose module head cites the public sources (Hypertherm's cut
//! direction guidance, the LinuxCNC Plasma Primer §13, Tormach's 1300PL
//! manual and PathPilot post guidelines).

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::slice;
use crate::machining2d::GenError;
use crate::plasma::{plasma_profile_with_overrides, PlasmaParams, SMALL_HOLE_DIA, SMALL_HOLE_FEED};
use crate::tools::{Tool, ToolKind};
use crate::verify::Warning;

use super::kinds::Carried;
use super::material::FOOTPRINT_SAMPLES;
use super::types::{OpParams, PlasmaComp, PlasmaOp};
use super::ResolvedHeights;

/// The plasma draft: the carried heights (plate top and bottom), the
/// torch's own kerf, computer compensation, arc leads of 5 mm in and
/// 3 mm out, the Primer's small-hole numbers, no overburn, and every
/// controller number blank (AutoFS decides).
pub(super) fn seed_plasma_profile(c: &Carried) -> OpParams {
    OpParams::PlasmaProfile(PlasmaOp {
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 5.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 0.0,
        feed: None,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: crate::path_picks::PathPicks::default(),
        rules: crate::plasma::PathRules::default(),
        tabs: None,
        leads: crate::plasma::LeadPlan::default(),
        chain_overrides: Vec::new(),
        finish: crate::sheet::ContourFinish::default(),
    })
}

/// The generator's numbers from the op's and the world's.
///
/// `model_excess` is how much coarser than promised the model the part
/// silhouette is read from is (#1053): the kerf law gives it back.
pub fn plasma_params(op: &PlasmaOp, tool: &Tool, hs: &ResolvedHeights, model_excess: f64, file_tolerance: bool) -> Result<PlasmaParams, GenError> {
    if tool.kind != ToolKind::Torch {
        return Err(GenError::Invalid(format!(
            "a plasma profile mounts a plasma torch, not a {} - its diameter is the kerf width",
            tool.kind
        )));
    }
    if let Some(why) = tool.torch_refusal() {
        return Err(GenError::Invalid(why));
    }
    let (Some(top), Some(bottom)) = (hs.top, hs.bottom) else {
        return Err(GenError::Invalid("plasma profile: the plate's top and bottom must both resolve".into()));
    };
    if !(top.is_finite() && bottom.is_finite()) || bottom > top {
        return Err(GenError::Invalid(format!(
            "plasma profile: the plate's bottom ({bottom:.3}) stands above its top ({top:.3})"
        )));
    }
    Ok(PlasmaParams {
        kerf: op.kerf.unwrap_or(tool.diameter),
        control_comp: op.comp == PlasmaComp::Control,
        reversed: op.reversed,
        lead_in: op.lead_in,
        lead_out: op.lead_out,
        small_hole_dia: op.small_hole_dia,
        small_hole_feed: op.small_hole_feed,
        overburn: op.overburn,
        thickness: top - bottom,
        feed: op.feed,
        clearance_z: hs.clearance,
        cut_z: top + op.cut_height.unwrap_or(0.0),
        pierce_height: op.pierce_height,
        cut_height: op.cut_height,
        pierce_delay: op.pierce_delay,
        model_excess,
        file_tolerance,
        rules: op.rules.clone(),
        tabs: op.tabs.as_ref().map(super::types::JetTabsOp::to_sheet),
        leads: op.leads.clone(),
        finish: op.finish,
    })
}

/// Generate: `picks` is the picked contours (closed rings, open runs)
/// when the source is a selection; otherwise `base` - the model's
/// through-silhouette - is cut whole, every ring of it a contour. The
/// kerf may never reach `facets`' silhouette, judged with that model's
/// excess given back (#1053). `plate` reads the outline of the setup's
/// stock; it is called only for an edge start (#4586).
pub(super) struct PlasmaInput {
    pub(super) sketch: Option<super::plasma_sketch::SketchPlasmaPlan>,
    pub(super) picks: Option<(Vec<Loop>, Vec<Vec<Point2>>)>,
}

pub(super) fn generate_plasma(
    op: &PlasmaOp,
    tool: &Tool,
    hs: &ResolvedHeights,
    input: PlasmaInput,
    base: impl FnOnce() -> Result<Region, GenError>,
    (facets, model_excess, file_tolerance): (&[Triangle], f64, bool),
    plate: impl FnOnce() -> Option<Region>,
) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let p = plasma_params(op, tool, hs, model_excess, file_tolerance)?;
    let part = if facets.is_empty() {
        Region::empty()
    } else {
        slice::project(facets, FOOTPRINT_SAMPLES)
            .map_err(|e| GenError::Invalid(format!("plasma profile: the part's silhouette is unreadable: {e}")))?
    };
    let (loops, chains, loop_overrides, notes) = match input.sketch {
        Some(plan) => {
            super::plasma_sketch::validate_plan(&plan, p.control_comp)?;
            (plan.loops, plan.chains, plan.loop_overrides, plan.notes)
        }
        None => {
            let (loops, chains) = match input.picks {
                Some(geom) => geom,
                None => (base()?.loops().to_vec(), Vec::new()),
            };
            (loops, chains, Vec::new(), Vec::new())
        }
    };
    // #3334: the operation's start and exit picks, in model XY.
    // #4586: an edge start leads in from off the plate (the stock outline).
    let plate = if op.leads.edge_start { plate() } else { None };
    let mut path = plasma_profile_with_overrides(&loops, &chains, &loop_overrides, &part, &p, &op.picks, plate.as_ref())?;
    if !notes.is_empty() {
        let mut combined = notes;
        combined.extend(path.notes);
        path.notes = combined;
    }
    Ok((path, Vec::new()))
}

/// The lead door with the mounted torch (#4586): a Plasma Profile whose
/// kerf is the torch's own is judged against that torch's diameter when
/// it is made, edited or re-tooled. `None` for every other kind, for a
/// tool that is no torch, and for sane leads.
#[must_use]
pub fn torch_leads_refusal(params: &OpParams, tool: Option<&Tool>) -> Option<String> {
    let OpParams::PlasmaProfile(op) = params else { return None };
    let torch = tool.filter(|t| t.kind == ToolKind::Torch).map(|t| t.diameter);
    op.leads_refusal_with(torch)
}

/// [`torch_leads_refusal`] with the op's tool read from the world by
/// name: the command door of every make, edit and re-tool.
pub fn torch_gate(world: &flecs_ecs::prelude::World, params: &OpParams, tool: &str) -> Result<(), String> {
    let def = crate::model::find_by_name(world, tool).and_then(|e| crate::model::tool_of(world, &e));
    torch_leads_refusal(params, def.as_ref()).map_or(Ok(()), Err)
}
