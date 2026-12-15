//! The Center Punch operation's seed and generation (#4587): the op's
//! stored numbers resolved against the world (heights, the torch's
//! kerf, the machine's marking head), the picked contours or the
//! model's through-silhouette as the geometry, and
//! `sheet::punch::center_punch` run over them.
//!
//! Provenance: our own glue over the motion crate's generator, whose
//! module head cites the public sources (the SheetCam TNG manual for
//! the behaviour, Kasa's circle fit).

use crate::center_punch::{center_punch, PunchParams};
use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};
use crate::verify::Warning;

use super::kinds::Carried;
use super::types::{CenterPunchOp, MarkHead, OpParams};
use super::ResolvedHeights;

/// The draft: the carried heights, circles from 3 mm to 12 mm (the
/// holes a plasma pierce is too coarse for), a 0.25 s mark, the torch.
pub(super) fn seed_center_punch(c: &Carried) -> OpParams {
    OpParams::CenterPunch(CenterPunchOp {
        clearance_z: c.clearance,
        top_z: c.top,
        min_diameter: 3.0,
        max_diameter: 12.0,
        dwell: 0.25,
        head: MarkHead::Torch,
    })
}

/// Why a Center Punch that marks with the marking head cannot run on
/// this machine: the machine file states none. `has_head` is `None`
/// when no machine is mounted (nothing is known, nothing is refused
/// here - the post refuses by name).
#[must_use]
pub fn head_refusal(op: &CenterPunchOp, has_head: Option<bool>) -> Option<String> {
    (op.head == MarkHead::Marker && has_head == Some(false)).then(|| {
        "center punch: the operation marks with the marking head, but the machine file states no marking head (tooling.marking_head: dx, dy, on_code, off_code) - state one, or mark with the torch".to_owned()
    })
}

/// The generator's numbers from the op's and the world's.
pub fn punch_params(op: &CenterPunchOp, tool: &Tool, hs: &ResolvedHeights, has_head: Option<bool>) -> Result<PunchParams, GenError> {
    if tool.kind != ToolKind::Torch {
        return Err(GenError::Invalid(format!("a center punch mounts a plasma torch, not a {}", tool.kind)));
    }
    if let Some(why) = tool.torch_refusal() {
        return Err(GenError::Invalid(why));
    }
    if let Some(why) = head_refusal(op, has_head) {
        return Err(GenError::Invalid(why));
    }
    let Some(top) = hs.top else {
        return Err(GenError::Invalid("center punch: the plate's top must resolve".into()));
    };
    Ok(PunchParams {
        min_diameter: op.min_diameter,
        max_diameter: op.max_diameter,
        dwell: op.dwell,
        head: op.head == MarkHead::Marker,
        kerf: tool.diameter,
        clearance_z: hs.clearance,
        mark_z: top,
    })
}

/// Generate: `picks` is the picked closed contours when the source is a
/// selection; otherwise `base` - the model's through-silhouette - is
/// read whole, every ring of it a candidate circle.
pub(super) fn generate_center_punch(
    op: &CenterPunchOp,
    tool: &Tool,
    hs: &ResolvedHeights,
    picks: Option<Vec<Loop>>,
    base: impl FnOnce() -> Result<Region, GenError>,
    has_head: Option<bool>,
) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let p = punch_params(op, tool, hs, has_head)?;
    let loops = match picks {
        Some(loops) => loops,
        None => base()?.loops().to_vec(),
    };
    Ok((center_punch(&loops, &p)?, Vec::new()))
}
