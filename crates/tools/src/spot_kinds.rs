//! Issue #897: the spot drill and center drill tool kinds - their numbers, rules, outline and the depth that a stated mouth diameter needs; the geometry is plain cone trigonometry and the public center-drill standards (ISO 866, DIN 333, ISO 2540 as general descriptions), no vendor material consulted.
//!
//! Neither kind adds a field. A spot drill reads `tip_angle` as its
//! point's included angle. A center drill reads `tip_angle` as the
//! included angle of the countersink cone behind its pilot,
//! `tip_diameter` as the pilot's diameter and `width` as the pilot's
//! length. Lengths run from the tool's tip, as on every kind.

use crate::tool_sanity::{FLAT_DRILL_ANGLE_TOL, is_flat_drill_angle};
use crate::tools::{Tool, ToolKind, add_pt};

/// A cone's half-angle tangent from an included angle, or `None` when
/// the angle draws no cone.
fn tan_half(angle: f64) -> Option<f64> {
    if !(angle.is_finite() && angle > 0.0 && angle < 180.0) {
        return None;
    }
    let t = (angle.to_radians() * 0.5).tan();
    (t.is_finite() && t > 0.0).then_some(t)
}

/// A center drill's pilot: its radius and length. `None` for another
/// kind or numbers that draw no pilot.
#[must_use]
pub fn pilot(t: &Tool) -> Option<(f64, f64)> {
    if t.kind != ToolKind::CenterDrill {
        return None;
    }
    let (pr, len, r) = (t.tip_diameter * 0.5, t.width, t.diameter * 0.5);
    (pr.is_finite() && pr > 0.0 && r.is_finite() && pr < r && len.is_finite() && len > 0.0).then_some((pr, len))
}

/// The first rule the spot drill or center drill breaks, in plain
/// words, or `None` (`Tool::why_not_sane` reads it).
#[must_use]
pub fn refusal(t: &Tool) -> Option<String> {
    let (d, a, fl) = (t.diameter, t.tip_angle, t.flute_len);
    match t.kind {
        ToolKind::SpotDrill => {
            if tan_half(a).is_none() {
                return Some(format!("a spot drill's point angle {a} degrees must be over 0 and under 180"));
            }
            // The one flat-drill rule (#3902, `Tool::is_flat_drill`): an angle
            // in the 180 band is a flat bottom. A spot drill has a point, so
            // its angle stays out of the band, and every path reads it as a cone.
            if is_flat_drill_angle(a) {
                return Some(format!(
                    "a spot drill's point angle {a} degrees is a flat bottom: it must be under 180 by more than {FLAT_DRILL_ANGLE_TOL}"
                ));
            }
            None
        }
        ToolKind::CenterDrill => {
            let (td, len) = (t.tip_diameter, t.width);
            if tan_half(a).is_none() {
                return Some(format!("a center drill's cone angle {a} degrees must be over 0 and under 180"));
            }
            if !(td > 0.0 && td < d) {
                return Some(format!("a center drill's pilot diameter {td} mm must be over 0 and under the {d} mm diameter"));
            }
            if !(len > 0.0 && len < fl) {
                return Some(format!("a center drill's pilot length {len} mm must be over 0 and under the {fl} mm flute length"));
            }
            None
        }
        _ => None,
    }
}

/// How deep below the entry plane a spot cut reaches a stated mouth
/// diameter `mouth` - a pure function of the tool's numbers.
///
/// A spot drill's cone is `mouth / 2 / tan(angle / 2)` deep. A center
/// drill runs its pilot's length first, then the cone from the pilot's
/// diameter out to `mouth`. A mouth wider than the tool, or a depth past
/// the flutes, or a mouth under a center drill's pilot, is an `Err` in
/// plain words: the cut would not be the one that was asked for.
///
/// # Errors
/// The reason, when the mouth cannot be cut with this tool.
pub fn spot_depth(t: &Tool, mouth: f64) -> Result<f64, String> {
    if !(mouth.is_finite() && mouth > 0.0) {
        return Err(format!("the spot diameter {mouth} mm must be over 0"));
    }
    let name = t.kind;
    if !t.diameter.is_finite() || mouth > t.diameter + 1e-9 {
        return Err(format!("the spot diameter {mouth} mm is wider than the {} mm of the {name}", t.diameter));
    }
    let depth = match t.kind {
        // A drill's point is the same cone: spotting to a diameter with a
        // drill that stands in for a spot drill reads the same law.
        ToolKind::SpotDrill | ToolKind::Drill => {
            // A flat-bottom drill (#3902, the 180 band) has no point to reach a
            // mouth; a spot drill in the band is refused as a tool already.
            if is_flat_drill_angle(t.tip_angle) {
                return Err(format!("a flat-bottom {name} has no point: it does not spot to a diameter"));
            }
            let th = tan_half(t.tip_angle).ok_or_else(|| format!("the {name} has no point angle"))?;
            0.5 * mouth / th
        }
        ToolKind::CenterDrill => {
            let (pr, len) = pilot(t).ok_or_else(|| format!("the {name} states no pilot"))?;
            let th = tan_half(t.tip_angle).ok_or_else(|| format!("the {name} has no cone angle"))?;
            if mouth < 2.0 * pr - 1e-9 {
                return Err(format!("the spot diameter {mouth} mm is under the {} mm pilot of the {name}", 2.0 * pr));
            }
            len + (0.5 * mouth - pr) / th
        }
        _ => return Err(format!("a {name} does not spot to a diameter - use a spot drill or a drill")),
    };
    if !depth.is_finite() || !t.flute_len.is_finite() || depth > t.flute_len + 1e-9 {
        return Err(format!("the spot diameter {mouth} mm needs {depth:.3} mm of depth, more than the {} mm flute length", t.flute_len));
    }
    Ok(depth)
}

/// Draw a center drill's pilot and cone into `p`, from the tip centre up
/// to the full radius. `false` when the numbers draw no pilot.
pub(crate) fn outline(t: &Tool, p: &mut Vec<(f64, f64)>) -> bool {
    let (Some((pr, len)), Some(th)) = (pilot(t), tan_half(t.tip_angle)) else {
        return false;
    };
    let r = t.diameter.max(0.0) * 0.5;
    let zc = t.flute_len.max(0.0);
    add_pt(p, 0.0, pr);
    add_pt(p, len.min(zc), pr);
    let top = (len + (r - pr) / th).min(zc);
    if top > len {
        add_pt(p, top, (pr + (top - len) * th).min(r));
    }
    true
}

/// Why a hole cycle cannot cut with this tool, or `None`. A center drill
/// is refused: the simulation and the gouge check read one cone from the
/// tip, so they would cut the pilot's length too deep. A later slice of
/// #897 teaches them the stepped outline.
#[must_use]
pub fn cycle_refusal(t: &Tool) -> Option<String> {
    (t.kind == ToolKind::CenterDrill).then(|| {
        "a center drill is not cut yet: no check reads its pilot and cone step - use a spot drill".to_string()
    })
}

#[cfg(test)]
#[path = "spot_kinds_tests.rs"]
mod tests;
