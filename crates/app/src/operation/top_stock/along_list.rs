//! #7370: the list of the settings whose levels read the stock along the plan.
//! A lower first level takes away a pass at Top that can hide a fault of the
//! generator under it, so a setting is on the list only when a sweep of
//! generated paths showed no axial dive that the read over the box does not
//! have, and no move over the stepdown beyond the strips that the decision
//! file names (`docs/decisions/7370-level-read-over-sweep.md`, "Strips": a
//! foil about 5 micrometres wide). Each other setting keeps the read over
//! the box, and its moves. Provenance: our own design notes and
//! measurements; no vendor material.

use super::super::super::OpParams;
use crate::links::{Approach, Link, Links};
use crate::machining2d::{AdaptiveMethod, Lead, PassStart, Side};
use crate::machining3d::Entry3D;
use crate::tools::ToolKind;

/// Whether the levels of `params` read the stock along the plan. Each field
/// of a listed kind is named, so a new field does not compile before it has
/// its place here. A new value of a field, and a new kind, are not listed.
pub(in crate::operation) fn reads_along(params: &OpParams, area_is_default: bool, tool_kind: ToolKind) -> bool {
    if !area_is_default || !listed_tool(tool_kind) {
        return false;
    }
    match params {
        OpParams::Contour {
            floor_stock, stock_to_leave: _, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown: _, feed: _, plunge_feed: _,
            climb: _, side, lead, tolerance, tab_count, tab_width: _, tab_height: _, entry, helix_radius: _, blend_turns,
            blend_radius: _, links, tilt, chain_overrides, finish, finish_feed, picks,
        } => {
            let Approach { equal_steps, overlap, lead_out, ext_in, .. } = links.approach;
            matches!(entry, Entry3D::Ramp | Entry3D::Helix)
                && matches!(links.level, Link::Auto | Link::KeepDown | Link::Clearance | Link::Retract)
                && listed_lead_out(lead_out)
                && links.pass == Links::PLANAR.pass
                && listed_links(links, Approach { equal_steps, overlap, lead_out, ext_in, ..Approach::DEFAULT })
                && matches!(side, Side::Outside | Side::Auto)
                && matches!(lead, Lead::None | Lead::Linear { .. } | Lead::Perpendicular { .. })
                // The ramp follows the ring and the pass its fitted arcs: a wide
                // tolerance leaves a rim between them for the ramp (#8330).
                && *tolerance <= 0.01
                && *floor_stock == 0.0
                && *tab_count == 0
                && !*blend_turns
                && tilt.is_none()
                && chain_overrides.is_empty()
                && finish.is_none()
                && finish_feed.is_none()
                && *picks == Default::default()
        }
        OpParams::Offset2D {
            stepover: _, stock_to_leave: _, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown: _, feed: _, plunge_feed: _,
            climb: _, entry, helix_radius: _, links, blend_turns, blend_radius, corner_relief, tilt, pass_start, picks,
        } => {
            matches!(entry, Entry3D::Ramp | Entry3D::Helix)
                && listed_ladder(links)
                && !*blend_turns
                && !(*entry == Entry3D::Ramp && links.transition == Some(Entry3D::Helix))
                && blend_radius.is_none()
                && *corner_relief == Default::default()
                && tilt.is_none()
                && *pass_start == PassStart::Auto
                && *picks == Default::default()
        }
        OpParams::Adaptive2D {
            stepover: _, stock_to_leave: _, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown: _, feed: _, plunge_feed: _,
            climb: _, entry, helix_radius: _, links, optimal_load: _, method, troch: _, blend_turns, blend_radius, rest,
            corner_relief, tilt, pass_start, picks,
        } => {
            matches!(entry, Entry3D::Helix)
                && listed_ladder(links)
                && *method == AdaptiveMethod::Spiral
                && !*blend_turns
                && blend_radius.is_none()
                && rest.is_none()
                && *corner_relief == Default::default()
                && tilt.is_none()
                && *pass_start == PassStart::Auto
                && *picks == Default::default()
        }
        OpParams::Circular {
            center: _, radius: _, vault, pass_start, stepover: _, stock_to_leave: _, clearance_z: _, retract_z: _, top_z: _, bottom_z: _,
            stepdown: _, feed: _, plunge_feed: _, climb: _, entry, helix_radius: _, links, tilt, picks,
        } => {
            matches!(entry, Entry3D::Ramp | Entry3D::Helix)
                && listed_ladder(links)
                && !*vault
                && *pass_start == PassStart::Auto
                && tilt.is_none()
                && *picks == Default::default()
        }
        _ => false,
    }
}

/// The tool kinds that the listed 2D arms accept today. A new tool kind
/// must be considered explicitly even if the operation door accepts it.
#[allow(clippy::match_like_matches_macro)] // Exhaustiveness is intentional.
fn listed_tool(kind: ToolKind) -> bool {
    match kind {
        ToolKind::EndMill | ToolKind::BullNose => true,
        ToolKind::BallNose | ToolKind::Drill | ToolKind::Tap | ToolKind::Bore
        | ToolKind::Turning | ToolKind::Groove | ToolKind::Thread | ToolKind::Form
        | ToolKind::Taper | ToolKind::Probe | ToolKind::Torch | ToolKind::Waterjet
        | ToolKind::Laser | ToolKind::Electrode | ToolKind::ThreadMill
        | ToolKind::ThreadMillSingle | ToolKind::Wire | ToolKind::TSlot
        | ToolKind::Keyseat | ToolKind::Dovetail | ToolKind::Lollipop
        | ToolKind::FormMill | ToolKind::Reamer | ToolKind::Counterbore
        | ToolKind::SpotDrill | ToolKind::CenterDrill => false,
    }
}

/// Each of today's lead-out shapes was listed. A new shape needs a verdict.
fn listed_lead_out(lead: Option<Lead>) -> bool {
    match lead {
        None | Some(Lead::None | Lead::Linear { .. } | Lead::Arc { .. }
            | Lead::Tangential { .. } | Lead::Perpendicular { .. }) => true,
    }
}

/// The links of a 2D Offset, 2D Adaptive or Circular.
fn listed_ladder(links: &Links) -> bool {
    matches!(links.level, Link::KeepDown | Link::Clearance | Link::Retract)
        && matches!(links.pass, Link::KeepDown | Link::Clearance | Link::Retract)
        && listed_links(links, Approach::DEFAULT)
}

/// The descent to the next level, and an approach that is `approach` in
/// each field: a field that no sweep moved must have its default.
fn listed_links(links: &Links, approach: Approach) -> bool {
    let Links { transition, ramp_angle: _, helix_pitch, level: _, pass: _, max_stay_down, approach: stated } = links;
    matches!(transition, None | Some(Entry3D::Plunge | Entry3D::Ramp | Entry3D::Helix))
        && *helix_pitch == 0.0
        && *max_stay_down == 0.0
        && *stated == approach
}

#[cfg(test)]
#[path = "along_list_tests.rs"]
mod tests;
