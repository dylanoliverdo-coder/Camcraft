//! Rotary Offset's window on a bar lying flat (#4687): which heights name
//! an axial station. Own rule from the issue; no outside source.

use super::types::Height;

/// The up-component below which a fitted axis lies flat (the motion
/// kernel's `LEAN_MIN`).
const LYING: f64 = 0.0175;

/// The (top, bottom) pair the kernel gets. A standing axis reads the
/// resolved world heights as before. On a laid axis a world height
/// names no station, so only a `Fixed` height is a station; any other
/// reference (model, stock, selection, work offset) leaves its side open.
pub(super) fn laid_stations(
    axis_z: f64,
    top: (&Height, f64),
    bottom: (&Height, f64),
) -> (f64, f64) {
    if axis_z.abs() >= LYING {
        return (top.1, bottom.1);
    }
    let side = |h: (&Height, f64), open: f64| if h.0.is_fixed() { h.1 } else { open };
    (side(top, f64::MAX), side(bottom, -f64::MAX))
}
