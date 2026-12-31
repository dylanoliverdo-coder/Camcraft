//! The NC simulation's stock cut of one section (#4990): the section's
//! cutter as the column model sweeps it - a counterbore's pilot and its
//! cutting face as two flat atoms, every other cutter as its one atom.
//! Provenance: CamCraft's own dexel column model; counterbore geometry
//! from machine-tool handbooks. No vendor material consulted.

use super::StockRapidSection;
use crate::cl::{ArcMove, ArcPlane, Move};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{subtract_moves, Dexel, SimOp};

/// Cut `moves` with the section's cutter (#4990): a counterbore's pilot
/// at the tip, and its cutting face one pilot length above it - two flat
/// atoms, so together they remove exactly the stepped solid. Every other
/// cutter is its one atom. The moves are upright here (the posed door).
pub(super) fn cut(dex: &mut Dexel, section: &StockRapidSection<'_>, moves: &[Move], chord_tol: f64) {
    let Some((pr, len)) = section.cutter.read_pilot() else {
        subtract_moves(dex, &section.op, moves, chord_tol);
        return;
    };
    let pilot = SimOp { radius: pr, ball: false, cone: None, corner: None, ..section.op };
    subtract_moves(dex, &pilot, moves, chord_tol);
    let face: Vec<Move> = moves
        .iter()
        .map(|m| {
            let up = |p: Point3| Point3::new(p.x, p.y, p.z + len);
            // An XZ or YZ arc's centre holds Z as its second coordinate.
            let arc = m.arc.map(|a| match a.plane {
                ArcPlane::Xy => a,
                ArcPlane::Xz | ArcPlane::Yz => ArcMove { center: Point2::new(a.center.x, a.center.y + len), ..a },
            });
            Move { from: up(m.from), to: up(m.to), arc, ..*m }
        })
        .collect();
    subtract_moves(dex, &section.op, &face, chord_tol);
}
