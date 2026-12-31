//! Issue #7112: a mark's depth convictions against the raw stock, re-read on the surface the setup's earlier operations SURELY left (a faced top): the mark budget is measured from the surface the mark is cut into - our own design notes on the dexel model; no vendor material consulted.

use super::prior::prior_surface;
use super::types::Warning;

use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// The sagitta an arc is read at; its chords stand inside the arc by at
/// most this, so each disc is widened by it.
const CHORD: f64 = 1e-3;

/// A move read in more sub-steps than this keeps its conviction.
const MAX_STEPS: f64 = 100_000.0;

/// `warns` without the `Gouge` convictions of a mark on the stock that
/// the program ahead already made legal: the move's tip stands no more
/// than `budget` (less `tol`) under the HIGHEST column of `prior` that
/// the cutter's disc of radius `tool_r` covers, at every sub-step.
///
/// Every point of the cutter stands at or above its tip, and every
/// column under the disc at or below that highest one, so the cutter is
/// nowhere more than `budget` under the stock as the program ahead left
/// it. `prior` must be the sure grid (each column an upper bound of its
/// cell). A disc that covers no column, a height that is not a number,
/// a posed move or an input that is not a finite length leaves the
/// conviction standing: an unknown prior is the raw stock.
pub fn acquit_marks_by_prior(path: &Toolpath, prior: &Columns<'_>, tool_r: f64, budget: f64, tol: f64, warns: &mut Vec<Warning>) {
    let sane = |v: f64| v.is_finite() && v >= 0.0;
    if !(sane(tool_r) && tool_r > 0.0 && sane(budget) && sane(tol)) {
        return;
    }
    warns.retain(|w| {
        let Warning::Gouge { at } = *w else { return true };
        path.moves.get(at).is_none_or(|m| !within_budget(m, prior, tool_r, budget, tol))
    });
}

/// Whether the whole of `m` stands within `budget` of the prior surface.
fn within_budget(m: &Move, prior: &Columns<'_>, tool_r: f64, budget: f64, tol: f64) -> bool {
    if m.axis.is_some_and(|a| !(a[0].abs() < 1e-9 && a[1].abs() < 1e-9 && a[2] > 0.0)) {
        return false; // a posed tool is no column reading
    }
    let step = prior.cell().max(CHORD);
    m.segments3(CHORD).into_iter().all(|(a, b)| {
        let len = (b.x - a.x).hypot(b.y - a.y);
        let n = (len / step).ceil().max(1.0);
        if !(n.is_finite() && n <= MAX_STEPS) {
            return false;
        }
        let at = |t: f64| (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
        let steps = n as usize;
        (0..steps).all(|i| {
            let (p, q) = (at(i as f64 / n), at((i + 1) as f64 / n));
            let mid = Point2::new(0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1));
            let reach = tool_r + 0.5 * (q.0 - p.0).hypot(q.1 - p.1) + CHORD;
            prior_surface(prior, mid, reach).is_some_and(|top| p.2.min(q.2) >= top - budget - tol)
        })
    })
}

#[cfg(test)]
#[path = "prior_mark_tests.rs"]
mod tests;
