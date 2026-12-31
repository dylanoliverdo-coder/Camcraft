//! #7346: a 2D Contour whose lead-out (the last cut before a retract) ends
//! under stock that stands above the operation's Top: the move cuts that
//! stock deeper than one level, and no move law convicts it (the retract
//! rises through the slot the lead-out cut). The path says so by name.
//! Provenance: original shop-rule diagnostic over the #1559 entry read
//! (`top_stock`); no vendor material.

use super::top_stock::{disc, raw_top};
use super::{Point2, Triangle, Z_TOL};
use crate::cl::{MoveKind, Toolpath};
use crate::stock_sim::{Columns, Dexel};

/// The note's stable prefix.
pub const EXIT_STOCK_NOTE: &str = "Exit into stock:";

/// Push one [`EXIT_STOCK_NOTE`] for the first exit of `path` whose tool
/// disc stands under stock above `top`: the declared stock there, lowered
/// by the program ahead (`prior`). A disc that cannot be read says nothing
/// here (the move laws still judge the path).
pub(super) fn note(path: &mut Toolpath, top: Option<f64>, stock: &[Triangle], prior: Option<&Dexel>, tool_r: f64) {
    let Some(top) = top.filter(|z| z.is_finite()) else {
        return;
    };
    let found = path.moves.windows(2).find_map(|pair| {
        let (cut, up) = (&pair[0], &pair[1]);
        let retract = up.kind == MoveKind::Rapid && up.to.z > up.from.z + Z_TOL;
        if cut.kind == MoveKind::Rapid || !retract {
            return None;
        }
        let q = Point2::new(cut.to.x, cut.to.y);
        let raw = disc(q, tool_r).and_then(|d| raw_top(&d, stock).ok().flatten())?;
        let under = prior
            .and_then(|d| crate::verify::prior_surface(&Columns::of_grid(d), q, tool_r))
            .map_or(raw, |p| p.min(raw));
        (under > top + Z_TOL && under > cut.to.z + Z_TOL).then_some((q, under, cut.to.z))
    });
    if let Some((q, m, z)) = found {
        path.notes.push(format!(
            "{EXIT_STOCK_NOTE} a lead-out ends at X{:.3} Y{:.3} under stock standing to Z{m:.3}, over the operation's top Z{top:.3} - \
             it cuts {:.3} mm of that stock at Z{z:.3}; clear it first, or shorten or turn the lead",
            q.x,
            q.y,
            m - z
        ));
    }
}
