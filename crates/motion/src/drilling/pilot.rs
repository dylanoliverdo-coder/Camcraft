//! Issue #4990: a piloted counterbore on a Z hole - its cutting face to the
//! stated depth, its pilot one pilot length deeper in a bore that is already
//! there. The rules are the counterbore practice of machine-tool handbooks
//! (Machinery's Handbook, counterboring: the pilot guides in the drilled
//! hole and does not cut); our own code, no vendor material consulted.

use super::hole::{FIT_TOL, Hole};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::Tool;

/// The tip depth of a piloted counterbore whose cutting face stops at
/// `face`: one pilot length deeper. `Ok(face)` for every other tool.
///
/// Refused by name: a pilot wider than the hole (a pilot is not a cutting
/// edge), and a pilot that would reach below a blind hole's floor (the
/// counterbore is deeper than its bore allows). `mouth` is where the
/// refusal points.
pub(super) fn tip_below_face(tool: &Tool, h: &Hole, face: f64, mouth: Point3) -> Result<f64, GenError> {
    let Some((pr, len)) = camcraft_tools::hole_kinds::pilot(tool) else { return Ok(face) };
    let (x, y) = (h.xy.x, h.xy.y);
    if pr > h.radius + FIT_TOL {
        return Err(GenError::invalid_at(
            format!(
                "counterbore pilot dia. {} will not enter the dia. {} hole at ({x}, {y}) - a pilot guides in a \
                 bore that is already there and does not cut; drill the hole to the pilot's size first, or use \
                 a counterbore with a smaller pilot",
                2.0 * pr,
                2.0 * h.radius
            ),
            mouth,
        ));
    }
    let tip = face - len;
    if !h.through && tip < h.floor_z - FIT_TOL {
        return Err(GenError::invalid_at(
            format!(
                "counterbore at ({x}, {y}) is too deep for its hole: the cutting face stops at Z {face}, so the \
                 {len} mm pilot reaches Z {tip}, below the hole's floor at Z {} - state a shallower counterbore \
                 depth, or drill the pilot bore deeper",
                h.floor_z
            ),
            mouth,
        ));
    }
    Ok(tip)
}

/// A cross (radial) hole reads no pilot yet: its chain has no face depth
/// and no pilot bore check, so a piloted counterbore is refused there by
/// name. The Z hole cuts it ([`tip_below_face`]).
pub(super) fn refuse_on_cross(tool: &Tool, at: Point3) -> Result<(), GenError> {
    match camcraft_tools::hole_kinds::pilot(tool) {
        Some((pr, len)) => Err(GenError::invalid_at(
            format!(
                "a piloted counterbore (pilot dia. {} x {len} mm) is not cut on a cross hole yet - cut it on a Z \
                 hole, or use a counterbore without a pilot",
                2.0 * pr
            ),
            at,
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;
    use crate::tools::ToolKind;

    /// An 11 mm counterbore with a 6 x 3 mm pilot (a 22 mm flute).
    fn piloted() -> Tool {
        let mut t = super::super::tests::drill_tool(11.0);
        (t.kind, t.tip_angle, t.tip_diameter, t.width, t.flute_len) = (ToolKind::Counterbore, 0.0, 6.0, 3.0, 22.0);
        t
    }

    fn hole(radius: f64, floor_z: f64) -> Hole {
        Hole { xy: Point2::new(1.0, 2.0), radius, entry_z: 10.0, floor_z, through: floor_z == 0.0, stepped: true }
    }

    #[test]
    fn the_tip_runs_one_pilot_length_below_the_face() {
        let at = Point3::new(1.0, 2.0, 10.0);
        assert_eq!(tip_below_face(&piloted(), &hole(3.0, 0.0), 6.0, at).ok(), Some(3.0));
        assert_eq!(tip_below_face(&piloted(), &hole(3.0, 3.0), 6.0, at).ok(), Some(3.0), "the tip may reach the floor");
        let plain = Tool { tip_diameter: 0.0, width: 0.0, ..piloted() };
        assert_eq!(tip_below_face(&plain, &hole(3.0, 0.0), 6.0, at).ok(), Some(6.0), "no pilot: the face is the tip");
    }

    #[test]
    fn a_pilot_that_does_not_fit_or_passes_the_floor_is_refused_by_name() {
        let at = Point3::new(1.0, 2.0, 10.0);
        let wide = tip_below_face(&piloted(), &hole(2.5, 0.0), 6.0, at).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(wide.contains("pilot dia. 6 will not enter the dia. 5 hole"), "{wide}");
        let deep = tip_below_face(&piloted(), &hole(3.0, 4.0), 6.0, at).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(deep.contains("too deep for its hole") && deep.contains("Z 3"), "{deep}");
        let cross = refuse_on_cross(&piloted(), at).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(cross.contains("piloted counterbore") && cross.contains("cross hole"), "{cross}");
        assert!(refuse_on_cross(&Tool { width: 0.0, tip_diameter: 0.0, ..piloted() }, at).is_ok());
    }
}
