//! Rule `path-tolerance`: every cutting move runs in exact-stop mode or under a blending tolerance at or below the machine's required path tolerance.
//! Provenance: clean-room, from the LinuxCNC G-code reference ("G61 Exact Path Mode", "G64 Path Blending") and RS-274/NGC (NISTIR 6556) modal group 13; CamCraft's own read-back contract (plan of #5761).

use super::check::Cancelled;
use super::flatten::Z_EPS;
use super::report::{Finding, RuleId};
use super::space::Ctx;
use crate::types::PathControlMode;

/// The walk of `path-tolerance`, against a required tolerance `required` (mm, finite, above 0).
/// Each stretch of cutting under one path-control statement is judged once, at its first cut.
pub(crate) fn rules_tolerance(ctx: &Ctx<'_>, required: f64, out: &mut Vec<Finding>) -> Result<(), Cancelled> {
    let events = &ctx.prog.path_tolerances;
    let mut ev = 0usize;
    let mut judged: Option<Option<usize>> = None;
    let total = ctx.trace.moves.len();
    for (ti, r) in ctx.trace.moves.iter().enumerate() {
        if ti % 4096 == 0 && (ctx.cancel)() {
            return Err(Cancelled { done: ti, total });
        }
        if !ctx.trace.cuts(ctx.prog, r) {
            continue;
        }
        while events.get(ev).is_some_and(|e| e.line <= r.line) {
            ev = ev.saturating_add(1);
        }
        let active = ev.checked_sub(1);
        if judged == Some(active) {
            continue;
        }
        judged = Some(active);
        let event = active.and_then(|i| events.get(i));
        match event.map(|e| (e.line, e.mode)) {
            Some((_, PathControlMode::ExactStop)) => {}
            Some((line, PathControlMode::Continuous { tolerance_mm: Some(t) })) => {
                if !(t > 0.0 && t <= required + Z_EPS) {
                    let what = format!("blends corners by {t:.4} mm; the machine needs {required:.4} mm or tighter");
                    out.push(ctx.finding(RuleId::PathTolerance, line, &what));
                }
            }
            None | Some((_, PathControlMode::Continuous { tolerance_mm: None })) => {
                let what = format!("cuts with no path tolerance; the machine needs {required:.4} mm or tighter");
                out.push(ctx.finding(RuleId::PathTolerance, r.line, &what));
            }
        }
    }
    Ok(())
}
