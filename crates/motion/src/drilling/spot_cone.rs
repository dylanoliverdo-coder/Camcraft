//! #5776: a chamfer mill with a sharp point spots a hole. One 90 degree
//! head that spots and chamfers is then one tool: a Drill operation
//! spots with it and a 2D Chamfer breaks the rim with it, under one tool
//! number.
//!
//! Provenance: general spotting practice (a spot is a short plunge of a
//! pointed cone that centres the drill after it); our own law, read
//! against the cycle kernel in `cycle.rs` and `cross.rs`. No vendor
//! material consulted.
//!
//! The law. A chamfer mill runs the Spot cycle only: on Auto it spots
//! (the tool's kind speaks first, as a tap taps), and any other cycle
//! with it is refused by name at the hole. Its point must be sharp - a
//! flat or ball tip is no point to centre a drill on. The dimple stays
//! inside the cone: deeper, the full diameter would plunge.

use super::hole::{CycleChoice, AUTO_TOL};
use crate::cl::CycleKind;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

/// The one spotting rule: does the cycle cut a dimple at the mouth, and
/// not the hole to its floor? The user's Spot (its bottom defaults to
/// [`super::SPOT_DEPTH`] below the mouth), Spot to a diameter (#897, its
/// bottom is `spot_to_bottom`), or Auto with a chamfer mill (#5776). Auto
/// with a spot drill does not spot: it is refused by name (`cycle.rs`).
#[must_use]
pub fn spots(choice: CycleChoice, tool: ToolKind) -> bool {
    matches!(choice, CycleChoice::Spot | CycleChoice::SpotTo { .. })
        || (matches!(choice, CycleChoice::Auto) && tool == ToolKind::Taper)
}

/// The chamfer mill's hole law (#5776) on one hole: `kind` is the cycle
/// it runs and `depth` its plunge into material. `Ok` for any other
/// tool kind. `at` is the hole's mouth; the refusal names it.
pub(super) fn cone_refusal(tool: &Tool, kind: CycleKind, depth: f64, at: Point3) -> Result<(), GenError> {
    if tool.kind != ToolKind::Taper {
        return Ok(());
    }
    let (x, y) = (at.x, at.y);
    if !tool.tip_form.is_sharp() {
        return Err(GenError::invalid_at(
            format!(
                "a chamfer mill with a {} tip cannot spot the hole at ({x}, {y}): it has no point to centre a drill - \
                 use a chamfer mill with a sharp tip",
                tool.tip_form
            ),
            at,
        ));
    }
    if kind != CycleKind::Spot {
        return Err(GenError::invalid_at(
            format!(
                "a chamfer mill only spots: a {kind:?} cycle at ({x}, {y}) needs a drill, tap, boring bar or reamer - \
                 choose the Spot or Auto cycle, or another tool"
            ),
            at,
        ));
    }
    let a = tool.tip_angle;
    let tan_half = (a.to_radians() * 0.5).tan();
    let cone = tool.diameter * 0.5 / tan_half;
    if !(a > 0.0 && a < 180.0 && cone.is_finite() && cone > 0.0) {
        return Err(GenError::invalid_at(format!("a chamfer mill with a {a} degree cone cannot spot the hole at ({x}, {y})"), at));
    }
    if depth > cone + AUTO_TOL {
        let (depth, cone) = (mm(depth), mm(cone));
        return Err(GenError::invalid_at(
            format!(
                "the spot at ({x}, {y}) is {depth} mm deep and the chamfer mill's cone is {cone} mm long: \
                 its full diameter would plunge - spot {cone} mm deep or less"
            ),
            at,
        ));
    }
    Ok(())
}

/// A length as the refusal speaks it: to the micron, no trailing zeros.
fn mm(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
