//! Detect holes uses the bounded Bore ring plan (#1566).
//! Provenance: concentric floor-band coverage from the motion kernel;
//! detection and generation share the same cutter reach and ring budget.

use flecs_ecs::prelude::World;

use crate::drilling::{Hole, THROUGH_CLEAR};
use crate::machining2d::{BoreStrategy, bore_leaves_core, helix_leaves_core, max_bore_diameter, max_helix_bore_diameter};
use crate::model;
use crate::operation::OpParams;

/// Detect holes' answer: the params to store, and one sentence per hole
/// the op's kind could not take (#1556).
#[derive(Clone, Debug, PartialEq)]
pub struct DetectedHoles {
    pub params: OpParams,
    pub skipped: Vec<String>,
    /// One sentence per hole kept but drilled undersize: wider than the
    /// Drill op.s drill (#2496). A pilot drill is valid, so they stay.
    pub undersize: Vec<String>,
    /// One sentence per counterbore ring a Bore op took as its own hole
    /// (#6535): the ring's diameter, depth and the hole it sits over.
    pub counterbores: Vec<String>,
}

/// A Bore op's freshly detected list, cut to the holes its ring plan
/// clears; every other kind passes untouched. All holes too wide is a
/// refusal naming each one - an empty Bore op is never stored.
pub(super) fn skip_unborable(world: &World, name: &str, params: &mut OpParams) -> Result<Vec<String>, String> {
    let OpParams::Bore { holes, stock_to_leave, break_through, strategy, .. } = params else {
        return Ok(Vec::new());
    };
    let Some((d, corner)) = op_tool_size(world, name) else {
        return Ok(Vec::new());
    };
    let helical = *strategy != BoreStrategy::Rings;
    let skipped = keep_borable(holes, d, corner, *stock_to_leave, break_through.unwrap_or(THROUGH_CLEAR), helical);
    if holes.is_empty() {
        return Err(format!("no hole this Bore op can make: {}", skipped.join("; ")));
    }
    Ok(skipped)
}

/// The diameter and corner radius of the tool the named operation
/// holds, when both exist.
fn op_tool_size(world: &World, name: &str) -> Option<(f64, f64)> {
    let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e))?;
    model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t))
        .map(|t| (t.diameter, t.corner_r))
}

/// Keep holes whose floor band and radial ring count the kernel supports,
/// or (`helical`, #2830) whose floor one helix clears to the centre.
/// Invalid tool values stay for the named generator validation doors.
pub(super) fn keep_borable(holes: &mut Vec<Hole>, tool_diameter: f64, corner: f64, leave: f64, run: f64, helical: bool) -> Vec<String> {
    let sane = tool_diameter.is_finite()
        && tool_diameter > 0.0
        && corner.is_finite()
        // The kernel's own corner door (its float allowance included).
        && corner >= 0.0
        && corner <= tool_diameter * 0.5 + 1e-6
        && leave.is_finite()
        && leave >= 0.0;
    if !sane {
        return Vec::new();
    }
    let mut skipped = Vec::new();
    holes.retain(|h| {
        let through = h.through.then_some(run);
        if helical {
            let keep = !h.radius.is_finite() || !helix_leaves_core(h.radius, tool_diameter, corner, leave, through);
            if !keep {
                let max = max_helix_bore_diameter(tool_diameter, corner, leave, through);
                skipped.push(format!(
                    "the {:.3} mm hole at ({:.3}, {:.3}) was skipped: wider than the {max:.3} mm one helix of a \
                     {tool_diameter:.3} mm tool clears - use the Rings strategy or a larger tool",
                    h.radius * 2.0,
                    tidy(h.xy.x),
                    tidy(h.xy.y)
                ));
            }
            return keep;
        }
        let keep = !h.radius.is_finite() || !bore_leaves_core(h.radius, tool_diameter, corner, leave, through);
        if !keep && let Some(note) = too_narrow(h, tool_diameter, leave) {
            skipped.push(note);
        } else if !keep {
            let max = max_bore_diameter(tool_diameter, corner, leave, through);
            skipped.push(format!(
                "the {:.3} mm hole at ({:.3}, {:.3}) was skipped: wider than the {max:.3} mm a \
                 {tool_diameter:.3} mm tool clears within 4096 rings, or its floor reach is too small - \
                 use a flat end mill, a larger tool, or a pocket operation",
                h.radius * 2.0,
                tidy(h.xy.x),
                tidy(h.xy.y)
            ));
        }
        keep
    });
    skipped
}

/// The skip note for a hole the cutter cannot enter (#7047): the same
/// mouth test as the Bore generator (`R - (r + leave) <= 0`). It names
/// the hole, the tool and the largest tool that fits, never a larger
/// tool. None when the cutter fits and the ring or reach note applies.
fn too_narrow(h: &Hole, tool_diameter: f64, leave: f64) -> Option<String> {
    if h.radius - (tool_diameter * 0.5 + leave) > 0.0 {
        return None;
    }
    let (dia, x, y) = (h.radius * 2.0, tidy(h.xy.x), tidy(h.xy.y));
    let fit = dia - 2.0 * leave;
    let fix = if fit > 0.0 {
        format!("use a tool smaller than {fit:.3} mm")
    } else {
        "lower the stock to leave".to_string()
    };
    Some(format!(
        "the {dia:.3} mm hole at ({x:.3}, {y:.3}) was skipped: a {tool_diameter:.3} mm tool with {leave:.3} mm \
         stock to leave does not fit inside it - {fix}, or drill the hole"
    ))
}

/// A coordinate as the note prints it: float noise under the printed
/// precision reads 0.000, never -0.000.
fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn hole(dia: f64, through: bool) -> Hole {
        Hole { xy: Point2::new(5.0, -3.0), radius: dia * 0.5, entry_z: 0.0, floor_z: -4.0, through, stepped: false }
    }

    #[test]
    fn detect_keeps_wide_bores_with_square_and_bull_nose_tools() {
        for (dia, corner) in [(4.0, 0.0), (12.0, 2.0)] {
            let mut holes = vec![hole(74.3, false), hole(74.3, true)];
            assert!(keep_borable(&mut holes, dia, corner, 0.5, THROUGH_CLEAR, false).is_empty());
            assert_eq!(holes.len(), 2);
        }
    }

    #[test]
    fn detect_names_holes_past_the_ring_budget() {
        let limit = max_bore_diameter(4.0, 0.0, 0.5, None);
        let mut holes = vec![hole(74.3, false), hole(limit + 0.02, false)];
        let skipped = keep_borable(&mut holes, 4.0, 0.0, 0.5, THROUGH_CLEAR, false);
        assert_eq!(holes.len(), 1);
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("4096"), "{skipped:?}");
    }

    #[test]
    fn detect_refuses_a_blind_ball_floor_but_keeps_the_through_hole() {
        let mut holes = vec![hole(24.0, false), hole(24.0, true)];
        let skipped = keep_borable(&mut holes, 6.0, 3.0, 0.0, THROUGH_CLEAR, false);
        assert_eq!(holes.len(), 1);
        assert!(holes[0].through);
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("floor"), "{skipped:?}");
    }

    #[test]
    fn detect_for_a_helical_bore_skips_the_holes_one_helix_cannot_clear() {
        // #2830: a Ø6 flat end mill clears 12 mm with one helix.
        let mut holes = vec![hole(11.0, false), hole(12.0, true), hole(14.0, false)];
        let skipped = keep_borable(&mut holes, 6.0, 0.0, 0.0, THROUGH_CLEAR, true);
        assert_eq!(holes.len(), 2);
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("14.000 mm hole") && skipped[0].contains("12.000 mm one helix"), "{skipped:?}");
        assert!(skipped[0].contains("Rings strategy"), "{skipped:?}");
    }

    /// #7047: an 8 mm tool skips the 6 mm through hole and keeps the
    /// 10 mm and 12 mm recesses. The note names both sizes and the
    /// place, and asks for a smaller tool, never a larger one.
    #[test]
    fn detect_names_a_hole_narrower_than_the_tool_and_keeps_the_wide_recesses() {
        let mut holes = vec![hole(10.0, false), hole(6.0, true), hole(12.0, false)];
        let skipped = keep_borable(&mut holes, 8.0, 0.0, 0.0, THROUGH_CLEAR, false);
        let kept: Vec<f64> = holes.iter().map(|h| h.radius * 2.0).collect();
        assert_eq!(kept, vec![10.0, 12.0]);
        assert_eq!(
            skipped,
            vec![
                "the 6.000 mm hole at (5.000, -3.000) was skipped: a 8.000 mm tool with 0.000 mm stock to leave \
                 does not fit inside it - use a tool smaller than 6.000 mm, or drill the hole"
                    .to_string()
            ]
        );
    }

    /// The fit limit is the generator's mouth door: `R - (r + leave) <= 0`
    /// skips, a hole a hair wider keeps.
    #[test]
    fn detect_skips_a_hole_at_the_fit_limit_and_keeps_one_just_past_it() {
        for (dia, leave, fit) in [(8.0, 0.0, "8.000"), (8.2, 0.1, "8.000")] {
            let mut holes = vec![hole(dia, false), hole(dia + 0.002, false)];
            let skipped = keep_borable(&mut holes, 8.0, 0.0, leave, THROUGH_CLEAR, false);
            assert_eq!(holes.len(), 1, "{dia} {leave}");
            assert!((holes[0].radius * 2.0 - (dia + 0.002)).abs() < 1e-9);
            assert_eq!(skipped.len(), 1);
            assert!(skipped[0].contains(&format!("use a tool smaller than {fit} mm")), "{skipped:?}");
            assert!(!skipped[0].contains("larger tool") && !skipped[0].contains("4096"), "{skipped:?}");
        }
    }

    /// A stock to leave that fills the hole has no smaller tool to name.
    #[test]
    fn detect_names_a_stock_to_leave_that_fills_the_hole() {
        let mut holes = vec![hole(2.0, false)];
        let skipped = keep_borable(&mut holes, 1.0, 0.0, 1.0, THROUGH_CLEAR, false);
        assert!(holes.is_empty());
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("the 2.000 mm hole") && skipped[0].contains("a 1.000 mm tool"), "{skipped:?}");
        assert!(skipped[0].contains("lower the stock to leave"), "{skipped:?}");
        assert!(!skipped[0].contains("smaller than"), "{skipped:?}");
    }

    /// The ring-budget note keeps its own text: the cutter fits there.
    #[test]
    fn detect_keeps_the_ring_budget_note_apart_from_the_fit_note() {
        let limit = max_bore_diameter(4.0, 0.0, 0.5, None);
        let mut holes = vec![hole(limit + 0.02, false)];
        let skipped = keep_borable(&mut holes, 4.0, 0.0, 0.5, THROUGH_CLEAR, false);
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("4096") && !skipped[0].contains("does not fit"), "{skipped:?}");
    }
}
