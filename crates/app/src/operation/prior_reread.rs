//! Issue #6260: generate's re-read of a convicted dive, feed plunge and undercut against the program ahead, on the sure prior grid of #6224 (`PriorCell::sure`); our own design notes (a cell-centre sample is no proof of air), no vendor material consulted.

use crate::cl::Toolpath;
use crate::stock_sim::Columns;
use crate::tools::ToolGeom;
use crate::verify::{self, Cutter, Warning};

use super::drill_prior::PriorCell;
use super::material::{GOUGE_TOL, Z_TOL};

/// The program ahead cut too (#96 review): a dive the column law
/// convicted against the raw block, and a feed plunge the depth law
/// convicted against this op's own floor (#3679), are re-read against
/// what the setup's earlier operations SURELY left standing. A
/// centre-sampled grid reads a ridge narrower than its cell as cut, so
/// it is no proof of air (#6260). No sure grid: the convictions stand.
/// Cut only when one of these laws convicted: the simulation is the
/// costly half, and a clean path needs no second word.
pub(super) fn acquit_dives(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, warns: &mut Vec<Warning>) {
    if !warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. } | Warning::PlungeTooDeep { .. })) {
        return;
    }
    let Some(dex) = prior.sure() else {
        // The turned centre grid cannot prove clearance. A full face
        // across the *uncut* transformed envelope can still bound a
        // vertical approach. Keep feed, traverse and reach laws separate.
        if warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. }))
            && warns.iter().all(|w| match w {
                Warning::RapidInStock { at } => path.moves.get(*at).is_some_and(|m| {
                    m.axis.is_none() && m.rotary.is_none() && m.arc.is_none()
                        && m.from.x == m.to.x && m.from.y == m.to.y && m.from.z > m.to.z
                }),
                _ => true,
            })
            && let Some(top) = prior.faced_approach()
        {
            verify::acquit_by_prior(path, &Columns::of_grid(&top), tool_r, Z_TOL, warns);
        }
        if warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. }))
            && let Some(grid) = prior.indexed_plunge_grid()
        {
            // Visit every cell intersected by the disc, even if its
            // centre is outside. Never use this proof to clear a rapid.
            let reach = tool_r + Z_TOL + grid.cell * std::f64::consts::FRAC_1_SQRT_2;
            verify::acquit_plunge_by_prior(path, &Columns::of_grid(&grid), reach, Z_TOL, warns);
            // Cells straddling an earlier wall cannot prove a narrow margin.
            // Check the *whole* footprint against the recorded straight feeds.
            // Never suppress a rapid, tool-body finding or uncertain approach.
            if path.comps.is_empty() {
                warns.retain(|w| match *w {
                    Warning::PlungeTooDeep { at, limit_mm, .. } =>
                        !path.moves.get(at).is_some_and(|m| prior.contour_covers(m, tool_r, limit_mm)),
                    _ => true,
                });
            }
        }
        return;
    };
    let prior = Columns::of_grid(dex);
    verify::acquit_by_prior(path, &prior, tool_r, Z_TOL, warns);
    verify::acquit_plunge_by_prior(path, &prior, tool_r, Z_TOL, warns);
}

/// #1444: an undercut's Z-move and neck convictions re-read against
/// what the program ahead SURELY left - a slot cut earlier for the neck,
/// a pocket cut earlier for the entry - on the sure grid (#6260). No
/// sure grid: the convictions stand.
pub(super) fn acquit_undercut(path: &Toolpath, geom: &ToolGeom, cutter: Cutter, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    let ours = |w: &Warning| matches!(w, Warning::UndercutLift { .. } | Warning::ShankHit { part: false, .. });
    if !warns.iter().any(ours) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    let judged = Cutter::judged(geom, Some(cutter));
    verify::acquit_undercut_by_prior(path, &judged, &Columns::of_grid(dex), Z_TOL, GOUGE_TOL, warns);
}

#[cfg(test)]
#[path = "prior_reread_tests.rs"]
mod tests;
