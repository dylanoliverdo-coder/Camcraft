//! Issue #7469: law (d4)'s acquittal of a non-centre-cutting feed plunge
//! that ends over stock the program ahead already cut. Our own design
//! notes; no vendor material consulted.

use super::prior::prior_surface;
use super::rapids::footprint;
use super::types::Warning;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::stock_sim::Columns;

/// #7469 review: the missed zone (#5681) keeps main's disc and its
/// conviction - the rim margin and the acquittals are the prism
/// footprint's alone. A descent whose disc stands on the zone is never
/// acquitted here (a flange in a hole drilled ahead included): the
/// block reads the zone's touch alone, not metal above the tip, so the
/// refusal is stricter than `main` - a low flange below the tip, where
/// `main` finds no metal and posts, is refused as well. The strict
/// answer stays; the follow-up issue carries the metal-above-the-tip
/// read.
#[derive(Clone, Copy, Debug)]
pub struct MissedZone<'a> {
    /// The stock's silhouette less its sliced footprint.
    pub region: &'a Region,
    /// The disc radius law (d4) reads the missed zone at (#5681).
    pub disc: f64,
}

impl MissedZone<'_> {
    /// Whether any sample of the descent's disc, centred at `c`, stands
    /// in the missed zone.
    pub fn blocks(&self, c: Point2) -> bool {
        footprint(c, self.disc).any(|(q, _)| self.region.contains(q))
    }
}

/// `warns` without the convictions of law (d4)'s feed plunge of a tool
/// that is not centre-cutting (#7469) that the program ahead of this
/// operation already made safe. Law (d4) reads the real stock under the
/// tool's disc against this op's own rest; the operations ahead of it in
/// the same setup have cut too, and their grid `prior` is the third term
/// of that reading. The conviction stands exactly while the prior surface
/// under the disc is above the descent's tip - metal stands between the
/// tip and the top for a tool with no edge at its centre to cut.
///
/// Read conservatively over the whole footprint, the dive's own rule
/// (the rule of `acquit_by_prior`, in `prior`): the prior surface is the HIGHEST grid column the
/// tool's radius covers, so a hole that clears the disc's core but not
/// its rim keeps the conviction - the rim still has uncut stock, and a
/// tool that does not cut at its centre cannot take it. Cells off the
/// grid are outside the stock (air); a disc that covers no cell, or a
/// cell whose height is not a number, leaves the conviction standing -
/// an unknown prior is the raw stock. A carried stock has no sure grid
/// (#7236), and this finding holds the post, so its conviction stands
/// there as the rapid law's does. A dive whose disc stands on the
/// missed zone ([`MissedZone`]) is never acquitted (#7469 review): the
/// zone keeps main's disc; its refusal is stricter than `main` where
/// no metal stands above the tip. An arc move is not the plunge law's
/// shape: a full-turn helix ends at the XY it started from, so the
/// acquittal does not re-read it (#7469 review).
pub fn acquit_center_cut_by_prior(path: &Toolpath, prior: &Columns<'_>, tool_r: f64, z_tol: f64, zone: Option<MissedZone<'_>>, warns: &mut Vec<Warning>) {
    warns.retain(|w| {
        let Warning::CenterCutPlunge { at } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        // The arc check: a full-turn helix ends at the XY it started
        // from, so its endpoints read as an axial descent; the plunge
        // law convicts straight descents only (#7469 review).
        let feed_descent = m.kind != MoveKind::Rapid
            && m.arc.is_none()
            && dx * dx + dy * dy <= z_tol * z_tol
            && m.to.z < m.from.z - z_tol;
        if !feed_descent {
            return true; // not the plunge law's shape: keep the word
        }
        if zone.is_some_and(|z| z.blocks(Point2::new(m.to.x, m.to.y))) {
            return true; // the missed zone keeps main's verdict (#7469)
        }
        // The `partial_cmp` form is the law's own fail-closed
        // `!(.. <= ..)`: a height no number can read is no acquittal.
        match prior_surface(prior, Point2::new(m.to.x, m.to.y), tool_r) {
            Some(top) => (top - m.to.z).partial_cmp(&z_tol).is_none_or(|o| o.is_gt()),
            None => true,
        }
    });
}

#[cfg(test)]
#[path = "prior_center_cut_tests.rs"]
mod tests;
