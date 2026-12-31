//! The V-Carve operation's seed and its tool doors (#1443): the
//! operation's parameters and the mounted tool resolved into the motion
//! crate's `v_carve` call.
//!
//! Provenance: our own glue over `machining2d::v_carve`, whose module
//! head names its public sources (the medial axis transform papers and
//! the handbook cone law). No vendor material consulted.

use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::geometry::Triangle;
use crate::machining2d::{self, GenError, VCarveParams};
use crate::tools::{Tool, ToolKind};

use super::kinds::Carried;
use super::material::{Material, section};
use super::types::{Height, OpParams, SrcRef};
use super::ResolvedHeights;

#[path = "vcarve_stock.rs"]
pub(super) mod stock;
#[path = "vcarve_winding.rs"]
mod winding;

/// The kind's name in its refusals.
pub const LABEL: &str = "V-Carve";

/// The draft's maximum depth under its top, mm.
const SEED_DEPTH: f64 = 2.0;

/// The V-carve draft: the carried heights and feeds, a maximum depth of
/// 2 mm under the top, one level, and no flat clearing. The numbers are
/// a draft to edit.
pub(super) fn seed_vcarve(c: &Carried) -> OpParams {
    OpParams::VCarve {
        clearance_z: c.clearance,
        retract_z: None,
        top_z: c.top,
        bottom_z: Height::of(c.top.reference, c.top.offset - SEED_DEPTH),
        stepdown: c.stepdown,
        feed: c.feed,
        plunge_feed: c.plunge,
        flat_clear: false,
        flat_stepover: 0.25,
        tilt: c.tilt,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// The outline of a whole source at the section height `z` (#9097). The
/// carve is inside it, so a part with an engraving in it is refused by
/// name, never carved on its land. That a body tells its outside (#9200) is
/// judged before, in `stock::check`: it reads Bottom from the document.
///
/// # Errors
/// The section's own refusals, and a source that is not a carving shape.
pub(super) fn whole_outline(material: &Material, z: f64) -> Result<Region, GenError> {
    let outline = section(&material.facets, &material.bodies, z)?;
    machining2d::carving_shape(&material.facets, &outline, z)?;
    Ok(outline)
}

/// Generate the V-carve of `region` with `tool`. The tool must be a
/// cone (the V-bit), and its flute must cover the depth the cone cuts.
/// `facets` are the source in the frame of `region`: a carve of picks that
/// goes round a shape lower than the picked face says so (#9123).
///
/// # Errors
/// A tool that is not a V-bit, a flute shorter than the cut, a missing
/// height, and each refusal of the kernel, by name.
pub(super) fn carve(
    region: &Region,
    src: &SrcRef,
    facets: &[Triangle],
    tool: &Tool,
    tool_name: &str,
    hl: &ResolvedHeights,
    params: &OpParams,
) -> Result<Toolpath, GenError> {
    let OpParams::VCarve { stepdown, feed, plunge_feed, flat_clear, flat_stepover, .. } = params else {
        return Err(GenError::Invalid(format!("{LABEL} was handed another operation's parameters")));
    };
    if tool.kind != ToolKind::Taper {
        return Err(GenError::Invalid(format!(
            "{LABEL} cuts with the cone of a V-bit - it needs a chamfer mill (V-bit), '{}' is a {}",
            tool_name, tool.kind
        )));
    }
    let need = |z: Option<f64>, what: &str| {
        z.ok_or_else(|| GenError::Invalid(format!("{LABEL} needs {what}: set the height")))
    };
    let p = VCarveParams {
        angle_deg: tool.tip_angle,
        tool_diameter: tool.diameter,
        clearance_z: hl.clearance,
        retract_z: hl.retract,
        top_z: need(hl.top, "Top of Part Z")?,
        bottom_z: need(hl.bottom, "Bottom of Part Z")?,
        stepdown: *stepdown,
        feed: *feed,
        plunge_feed: *plunge_feed,
        flat_clear: *flat_clear,
        flat_stepover: *flat_stepover,
    };
    // The deepest the cone goes: the maximum depth, or the cone's own
    // height where that is less. The flute must cover it.
    let tan_half = p.tan_half();
    if tan_half.is_finite() && tan_half > 0.0 {
        let deepest = (p.top_z - p.bottom_z).min(p.cone_height());
        if tool.flute_len < deepest - 1e-9 {
            return Err(GenError::Invalid(format!(
                "the cone of '{}' has {} mm of flute, short of the {:.1} mm maximum depth of this {LABEL}",
                tool_name, tool.flute_len, deepest
            )));
        }
    }
    let mut path = machining2d::v_carve(region, &p)?;
    if matches!(src, SrcRef::Selection(_)) && machining2d::has_recess(region, facets, p.top_z) {
        path.notes.push(machining2d::RECESS_NOTE.to_owned());
    }
    Ok(path)
}
