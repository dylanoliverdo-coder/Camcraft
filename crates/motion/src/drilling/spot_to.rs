//! Spot to a stated mouth diameter (#897): the cycle choice that carries
//! the diameter, and the bottom that the tool's point needs to reach it.
//!
//! Provenance: the depth is plain cone trigonometry (`tools::spot_kinds`),
//! the diameter-in-whole-micrometres form is the one the fine-bore choice
//! already uses. No vendor code consulted.

use super::hole::{CycleChoice, Hole};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::Tool;

/// The widest mouth a spot choice accepts, micrometres (500 mm). A larger
/// number is a typing error, refused by name.
pub const SPOT_MAX_MOUTH_UM: u32 = 500_000;

impl CycleChoice {
    /// Spot to a mouth diameter, millimetres. The diameter must be a
    /// finite number over 0 and at most 500 mm.
    ///
    /// # Errors
    /// The reason, in plain words.
    pub fn spot_to(mouth: f64) -> Result<Self, String> {
        if !(mouth.is_finite() && mouth > 0.0) {
            return Err(format!("the spot diameter {mouth} mm must be a number over 0"));
        }
        let um = (mouth * 1000.0).round();
        if um < 1.0 || um > f64::from(SPOT_MAX_MOUTH_UM) {
            return Err(format!("the spot diameter {mouth} mm must be from 0.001 to {} mm", SPOT_MAX_MOUTH_UM / 1000));
        }
        // In range by the checks above, so the cast is exact.
        Ok(CycleChoice::SpotTo { mouth_um: um as u32 })
    }

    /// The mouth diameter of a spot-to choice, millimetres; `None` for
    /// every other cycle.
    #[must_use]
    pub fn spot_mouth(&self) -> Option<f64> {
        match *self {
            CycleChoice::SpotTo { mouth_um } => Some(f64::from(mouth_um) / 1000.0),
            _ => None,
        }
    }
}

/// The bottom of one spot to a stated diameter: the hole's entry plane
/// less the depth the point needs. A depth below the hole's own floor is
/// refused - the cut would not be the one asked for, and the dimple is
/// never silently shortened.
pub(super) fn spot_to_bottom(tool: &Tool, choice: CycleChoice, h: &Hole) -> Result<f64, GenError> {
    let at = Point3::new(h.xy.x, h.xy.y, h.entry_z);
    let Some(mouth) = choice.spot_mouth().filter(|m| *m > 0.0) else {
        return Err(GenError::invalid_at("spot to a diameter with no diameter stated".to_string(), at));
    };
    let depth = camcraft_tools::spot_kinds::spot_depth(tool, mouth)
        .map_err(|why| GenError::invalid_at(format!("spot at ({}, {}): {why}", h.xy.x, h.xy.y), at))?;
    let bottom = h.entry_z - depth;
    if bottom < h.floor_z - 1e-9 {
        return Err(GenError::invalid_at(
            format!(
                "spot at ({}, {}) to dia. {mouth} needs {depth:.3} mm of depth, but the hole has {:.3} mm to its floor",
                h.xy.x,
                h.xy.y,
                h.entry_z - h.floor_z
            ),
            at,
        ));
    }
    Ok(bottom)
}
