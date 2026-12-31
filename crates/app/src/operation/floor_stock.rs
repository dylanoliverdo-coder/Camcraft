//! Signed floor allowances. Provenance: P. Smid, CNC Programming Handbook, 3rd ed.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{fold_height, OpFrame, OpParams, SrcRef};

const NONFINITE: &str = "Floor stock must be finite";
const CUT_NONFINITE: &str = "Floor stock must give a finite cut level";
const CUT_AT_TOP: &str = "Floor stock puts the last cut at or above Top Z";

impl OpParams {
    /// Signed axial allowance on the floor, in mm.
    #[must_use]
    pub fn floor_stock(&self) -> Option<f64> {
        match self {
            Self::Face { floor_stock, .. }
            | Self::Contour { floor_stock, .. }
            | Self::Pocket { floor_stock, .. } => Some(*floor_stock),
            _ => None,
        }
    }

    pub(crate) fn floor_stock_refusal(&self) -> Option<String> {
        self.floor_stock().filter(|stock| !stock.is_finite()).map(|_| NONFINITE.into())
    }

    /// A Face floor allowance needs an authored top for the depth check.
    /// Keep this separate from file validation so an existing Face can open for repair.
    #[must_use]
    pub fn face_floor_stock_refusal(&self) -> Option<&'static str> {
        matches!(self, Self::Face { floor_stock, top_z: None, .. } if *floor_stock != 0.0)
            .then_some("Face floor stock requires Top Z. Set Top Z to use floor stock.")
    }
}

/// Shift a resolved bottom along the operation's tool axis.
/// Preview callers only need a finite plane; invalid allowances stand down here
/// intentionally and are refused by name in `heights_gate`, `offset`, and
/// `posting::review_problem_of`.
pub(super) fn shift_bottom(params: &OpParams, bottom: f64) -> Option<f64> {
    offset(params, Some(bottom), None).ok().flatten()
}

pub(super) fn offset(params: &OpParams, bottom: Option<f64>, top: Option<f64>) -> Result<Option<f64>, String> {
    let Some(stock) = params.floor_stock().filter(|stock| *stock != 0.0) else {
        return Ok(bottom);
    };
    if !stock.is_finite() {
        return Err(NONFINITE.into());
    }
    let cut = bottom.map(|z| z + stock).filter(|z| z.is_finite()).ok_or_else(|| CUT_NONFINITE.to_owned())?;
    if top.is_some_and(|z| cut >= z) {
        return Err(CUT_AT_TOP.into());
    }
    Ok(Some(cut))
}

/// Refuse an invalid allowance at edit time when the height references resolve.
pub(crate) fn floor_stock_depth_refusal(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> Option<String> {
    params.floor_stock().filter(|s| *s != 0.0)?;
    if let Some(why) = params.floor_stock_refusal() {
        return Some(why);
    }
    let opframe = OpFrame::new(setup.map(str::to_owned), params.tilt());
    let frame = opframe.checked_frame().ok()?;
    let (top, bottom) = match params {
        OpParams::Face { top_z, cut_z, .. } => (*top_z, *cut_z),
        OpParams::Contour { top_z, bottom_z, .. } | OpParams::Pocket { top_z, bottom_z, .. } => {
            (Some(*top_z), *bottom_z)
        }
        _ => return None,
    };
    let resolve = |height| fold_height(world, setup, src, frame.as_ref(), height);
    offset(params, Some(resolve(bottom)?), top.and_then(resolve)).err()
}

/// Keep the original stamp bytes for a zero allowance.
pub(super) fn write_stamp(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let Some(stock) = params.floor_stock().filter(|stock| *stock != 0.0) {
        h.write(b"floor_stock");
        h.write_u64(stock.to_bits());
    }
}
