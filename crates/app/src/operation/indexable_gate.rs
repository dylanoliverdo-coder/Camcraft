//! #6120: CAM operation safety guards for indexable milling cutters.
//! Enforces:
//! - Lead angle (`KAPR`): a cutter with a lead angle below 89 degrees (for
//!   example a 45-degree face mill or 15-degree high-feed mill) cannot cut a
//!   square shoulder wall in 2D wall operations.
//! - Maximum axial depth (`APMX`): refuses any axial stepdown (or single-pass
//!   face cut depth) that exceeds the cutter's effective `APMX` by name.
//! - Non-center-cutting plunge: refuses an explicit `Plunge` entry when the
//!   indexable body does not cut at the center.
//! - Maximum ramp / helix angle: refuses a `Ramp` or `Helix` entry that
//!   exceeds the cutter body's stated `max_ramp_angle_deg`.

use crate::machining3d::Entry3D;
use crate::tools::Tool;

use super::{GenError, OpParams, ResolvedHeights};

const EPS: f64 = 1e-6;

/// Check indexable cutter safety limits against `params` and resolved heights `hs`.
/// Solid tools (`tool.indexable.is_none()`) pass through unchanged.
pub(super) fn check(
    tool_name: &str,
    tool: &Tool,
    params: &OpParams,
    hs: &ResolvedHeights,
) -> Result<(), GenError> {
    let Some(facts) = &tool.indexable else {
        return Ok(());
    };
    let label = params.kind();

    // 1. Lead angle: a 45-degree face mill or 15-degree high-feed mill cannot
    //    cut a square 90-degree wall in 2D Contour / Pocket / Adaptive / Slot.
    if !facts.can_cut_square_shoulder() && cuts_square_wall(params) {
        let deg = facts.lead_angle_deg.unwrap_or(0.0);
        return Err(GenError::Invalid(format!(
            "tool '{tool_name}' has a {deg:.1}° lead angle and cannot cut a square shoulder in {label}; use a 90° shoulder mill or a Face operation"
        )));
    }

    // 2. APMX: axial stepdown (or single-pass face depth) must not exceed APMX.
    if let Some(depth) = axial_cut_depth(params, hs)
        && depth > facts.apmx + EPS
    {
        return Err(GenError::Invalid(format!(
            "tool '{tool_name}' has a maximum axial depth (APMX) of {:.3} mm, which is less than the {:.3} mm stepdown in {label}",
            facts.apmx, depth
        )));
    }

    // 3. Entry mode: non-center-cutting plunge refusal and max ramp/helix angle.
    if let Some(entry) = entry_of(params) {
        if !tool.center_cutting && entry == Entry3D::Plunge {
            return Err(GenError::Invalid(format!(
                "tool '{tool_name}': {} ({label})",
                camcraft_motion::approach::CENTER_CUT_REFUSAL
            )));
        }
        if let Some(max_deg) = facts.max_ramp_angle_deg {
            check_ramp_limit(tool_name, label, entry, params, max_deg)?;
        }
    }

    Ok(())
}

/// Operations that cut vertical 90-degree walls where a non-90° lead angle
/// leaves an angled shoulder or gouges the wall.
fn cuts_square_wall(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Contour { .. }
            | OpParams::Pocket { .. }
            | OpParams::Adaptive2D { .. }
            | OpParams::Offset2D { .. }
            | OpParams::Circular { .. }
            | OpParams::Slot { .. }
            | OpParams::TrochoidalSlot { .. }
    )
}

/// Axial depth per pass for milling operations that step down in Z.
fn axial_cut_depth(params: &OpParams, hs: &ResolvedHeights) -> Option<f64> {
    match params {
        OpParams::Face { stepdown, .. } => match stepdown {
            Some(sd) => Some(*sd),
            None => {
                let top = hs.face_top.or(hs.top)?;
                let bot = hs.bottom?;
                let d = (top - bot).max(0.0);
                (d > EPS).then_some(d)
            }
        },
        OpParams::Contour { stepdown, .. }
        | OpParams::Pocket { stepdown, .. }
        | OpParams::Adaptive2D { stepdown, .. }
        | OpParams::Offset2D { stepdown, .. }
        | OpParams::Circular { stepdown, .. }
        | OpParams::Pocket3D { stepdown, .. }
        | OpParams::Slot { stepdown, .. }
        | OpParams::TrochoidalSlot { stepdown, .. }
        | OpParams::Bore { stepdown, .. }
        | OpParams::MultiAxisRough { stepdown, .. }
        | OpParams::VCarve { stepdown, .. }
        | OpParams::Engrave { stepdown, .. }
        | OpParams::Trace { stepdown, .. } => Some(*stepdown),
        _ => None,
    }
}

/// The entry of the params, for the ops that state one. `pub(super)` since
/// #9114 review round 4: the tilted arm of `generate` reads it to name the
/// Plunge way round when a Ramp or Helix entry is refused.
pub(super) fn entry_of(params: &OpParams) -> Option<Entry3D> {
    match params {
        OpParams::Contour { entry, .. }
        | OpParams::Pocket { entry, .. }
        | OpParams::Adaptive2D { entry, .. }
        | OpParams::Offset2D { entry, .. }
        | OpParams::Circular { entry, .. }
        | OpParams::Pocket3D { entry, .. }
        | OpParams::Slot { entry, .. }
        | OpParams::Bore { entry, .. }
        | OpParams::RotaryOffset { entry, .. }
        | OpParams::MultiAxisRough { entry, .. } => Some(*entry),
        _ => None,
    }
}

fn check_ramp_limit(
    tool_name: &str,
    label: super::OpType,
    entry: Entry3D,
    params: &OpParams,
    max_deg: f64,
) -> Result<(), GenError> {
    let Some(links) = params.links() else {
        return Ok(());
    };
    match entry {
        Entry3D::Ramp => {
            if max_deg <= EPS {
                return Err(GenError::Invalid(format!(
                    "tool '{tool_name}' has a 0° maximum ramp angle and cannot ramp into solid material in {label}"
                )));
            }
            let req = links.approach.ramp_angle;
            if req > max_deg + EPS {
                return Err(GenError::Invalid(format!(
                    "tool '{tool_name}' has a maximum ramp angle of {max_deg:.1}°, which is less than the {req:.1}° ramp angle in {label}"
                )));
            }
        }
        Entry3D::Helix => {
            if max_deg <= EPS {
                return Err(GenError::Invalid(format!(
                    "tool '{tool_name}' has a 0° maximum ramp angle and cannot helix into solid material in {label}"
                )));
            }
            let req = links.approach.helix_angle;
            if req > max_deg + EPS {
                return Err(GenError::Invalid(format!(
                    "tool '{tool_name}' has a maximum ramp angle of {max_deg:.1}°, which is less than the {req:.1}° helix angle in {label}"
                )));
            }
        }
        _ => {}
    }
    Ok(())
}
