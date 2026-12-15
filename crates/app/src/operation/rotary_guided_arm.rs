//! The Rotary Guided generate arm (#6462, slice 2 of #6460): the op's
//! numbers into the #6461 kernel (`multiaxis::rotary_guided`), then the
//! same gates the Rotary Flow arm runs on its path - the axis letter
//! (`rotary_gate::letter_gate`), the posed plunge audit
//! (`plunge_solid::audit_posed`), the spindle C stamp and its unwind
//! law on the retract cylinder (`rotary_gate::stamp_spindle_c`), and
//! the first rapid's traverse judge (`rotary_traverse`). The guides
//! are the op's picked chains, joined end to end by #6091's grouping
//! (`side_chains`): they steer the passes and never bound the area.
//! The kind's draft seed lives here too, beside the arm it feeds.
//!
//! Provenance: our own wiring of the kernel to the operation layer,
//! the Rotary Flow arm's shape (#2826); no vendor material consulted.

use super::*;

/// The kind's name in every refusal and note.
const KIND: &str = "Rotary Guided";

/// What the arm reads from the generation job besides the op's params.
pub(super) struct Ctx<'a> {
    pub tool: &'a crate::tools::Tool,
    pub tool_name: &'a str,
    pub facets: &'a [Triangle],
    pub stock: Option<&'a [Triangle]>,
    pub material: &'a Material,
    pub frame: Option<&'a crate::cl::TiltedFrame>,
    pub machine: Option<&'a (String, Vec<crate::machine::AxisLimits>)>,
    pub machine_kind: crate::machine::Kind,
    pub lathe_tool: bool,
    pub wcs_origin: [f64; 3],
    pub clearance: f64,
    pub retract: Option<f64>,
    pub work: &'a super::rotary_traverse::Work<'a>,
}

/// The guided seed (#6462): Rotary Flow's pace and heights - a ball
/// nose, climb on, Lift links - with no axial window (the model's
/// whole axial extent) and the radial pose (lead and lag at zero).
pub(super) fn seed_rotary_guided(c: &super::kinds::Carried) -> OpParams {
    OpParams::RotaryGuided {
        tolerance: 0.05,
        stepover: None,
        clearance_z: c.clearance,
        retract_z: None,
        feed: c.feed,
        plunge_feed: c.plunge,
        climb: true,
        lateral_shift: 0.0,
        axial_window: None,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        stated_axis: None,
    }
}

/// The sign that reads the axis's dominant component positive: the
/// axial window states stations so that an X axis reads WCS X, whichever
/// way the judged line points.
fn window_sign(d: crate::geometry::Point3) -> f64 {
    let m = [d.x, d.y, d.z].into_iter().fold(0.0f64, |m, v| if v.abs() > m.abs() { v } else { m });
    if m < 0.0 { -1.0 } else { 1.0 }
}

/// The op's axial window `[from, to]` (mm along the axis from the work
/// offset origin) as the kernel's window (mm along `ax` from its own
/// origin).
pub(super) fn kernel_window(w: [f64; 2], ax: &crate::multiaxis::axis::Axis, wcs: [f64; 3]) -> (f64, f64) {
    let s = window_sign(ax.dir);
    let o = crate::geometry::Point3::new(wcs[0], wcs[1], wcs[2]);
    let k = (o - ax.origin).dot(ax.dir);
    let (a, b) = (s * w[0] + k, s * w[1] + k);
    (a.min(b), a.max(b))
}

/// The Rotary Guided program for `params` over the guide `chains`,
/// gated as the Rotary Flow arm gates its band.
pub(super) fn generate(params: &OpParams, chains: Vec<Vec<Point3>>, cx: &Ctx<'_>) -> Result<Toolpath, GenError> {
    let OpParams::RotaryGuided {
        tolerance,
        stepover,
        feed,
        plunge_feed,
        climb,
        lateral_shift,
        axial_window,
        lead_deg,
        lag_deg,
        max_tilt_deg,
        ..
    } = params
    else {
        return Err(GenError::Invalid(format!("{KIND}: the arm was handed another kind's numbers")));
    };
    let tool = cx.tool;
    if tool.kind != crate::tools::ToolKind::BallNose {
        return Err(GenError::Invalid(format!("{KIND} needs a ball-nose tool, '{}' is a {}", cx.tool_name, tool.kind)));
    }
    // #2772: the stated axis first (the op's own, else the machine's
    // rotary lines through the work offset origin), judged by the
    // SCOPED law as Rotary Flow's is; nothing stated keeps the fit.
    let lines = crate::rotary_stated::lines_of(
        crate::rotary_stated::op_stated(params),
        cx.machine.map(|(_, r)| r.as_slice()),
        cx.wcs_origin,
    )
    .transpose()
    .map_err(|e| GenError::Invalid(format!("{KIND}: {e}")))?;
    if *lateral_shift != 0.0 && lines.is_none() {
        return Err(GenError::Invalid(format!(
            "{KIND}: a lateral shift needs a stated rotation axis (the operation's own, or the \
             machine's rotary) - a fitted axis states no front or back; state the axis, or set \
             the lateral shift to 0"
        )));
    }
    let ax = match &lines {
        Some(ls) => crate::multiaxis::axis_stated::judged_any_scoped(cx.facets, ls)?,
        None => crate::multiaxis::axis::fit(cx.facets)?,
    };
    let axis = crate::multiaxis::AxisControl { lead_deg: *lead_deg, lag_deg: *lag_deg, max_tilt_deg: Some(*max_tilt_deg) };
    let gp = crate::multiaxis::RotaryGuidedParams {
        tool,
        stepover: *stepover,
        tolerance: *tolerance,
        clearance: cx.clearance,
        retract: cx.retract,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        lateral_shift: *lateral_shift,
        window: axial_window.map(|w| kernel_window(w, &ax, cx.wcs_origin)),
        stock: cx.stock,
        min_lead: None,
        agree_deg: None,
        max_passes: None,
        // The kernel's link and band options (#6464, #6466) have no
        // operation field yet: the defaults keep the one-way, whole-turn
        // program that #6462 shipped.
        links: crate::multiaxis::RotaryGuidedLinks::default(),
        angular_band: None,
        radial_band: None,
    };
    // M13.5 B: the letter is the machine's - the line the kernel turns
    // the part about must be a rotary the mounted machine states.
    let spindle_c = super::rotary_gate::letter_gate(cx.machine, lines.as_ref().map(|_| &ax), cx.facets, KIND)?;
    let mut path = crate::multiaxis::rotary_guided(&chains, cx.facets, &ax, &gp, &axis)?;
    path.notes.push(guides_note(chains.len()));
    super::plunge_solid::audit_posed(KIND, tool.center_cutting, cx.stock, cx.material, cx.frame, &path, tool.diameter * 0.5)?;
    // Issue #33 / #2828: on the spindle's C the path states its angle,
    // and a limited C travel unwinds by whole turns at the Lift links
    // on the retract cylinder - Rotary Flow's proven law, the same
    // emitter's links. A pass whose own C span no whole-turn shift
    // fits inside the travel is refused by name there (`cl::unwind_c`).
    let path = super::rotary_gate::stamp_spindle_c(
        path,
        spindle_c,
        (cx.machine, super::rotary_gate::Unwind::Radial),
        *tolerance,
        KIND,
    )?;
    // #3096: the first rapid from the turret's index position.
    if let Some(ax) = spindle_c.filter(|_| super::rotary_traverse::answers(cx.machine_kind, cx.lathe_tool, params, true)) {
        super::rotary_traverse::judge_about(&path, KIND, &ax, tool, cx.work)?;
    }
    Ok(path)
}

/// The program's guides note: the picks join end to end into N guides.
fn guides_note(n: usize) -> String {
    format!("{KIND}: the picked chains join into {n} guide{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multiaxis::axis::Axis;

    fn x_axis(origin: Point3, sign: f64) -> Axis {
        Axis { origin, dir: Point3::new(sign, 0.0, 0.0) }
    }

    #[test]
    fn the_window_reads_wcs_x_whichever_way_the_line_points() {
        let wcs = [10.0, 0.0, 0.0];
        // Line through (0,0,0) pointing +X: station w is world x = 10 + w.
        assert_eq!(kernel_window([-5.0, 20.0], &x_axis(Point3::new(0.0, 0.0, 0.0), 1.0), wcs), (5.0, 30.0));
        // The same line pointing -X: along = -x, so x in [5, 30] reads [-30, -5].
        assert_eq!(kernel_window([-5.0, 20.0], &x_axis(Point3::new(0.0, 0.0, 0.0), -1.0), wcs), (-30.0, -5.0));
    }
}
