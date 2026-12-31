//! #9921: the true round of a declared bar that lies on its side, for the shank and the holder on a feed (laws (c), (c4) and (c5)). Provenance: the section of a vertical line and a cylinder ([`super::round_bar`]); our own reading of the shop rule "holder and shank stay clear of standing stock"; no vendor material consulted.
//!
//! The mesh of a round stands inside of its circle. With a side of the mesh on
//! top, the bar is higher than its mesh: 0.24 mm at 100 mm diameter, 0.72 mm at
//! 300 mm. A shank or a neck that started between the two tops went through metal
//! with no finding. Law (d) reads the round since #9335. Here the laws of a feed
//! read it too:
//!
//! - an uncut column stands at the top of the bar ([`raised`]);
//! - the re-read by the solids has the round beside the mesh
//!   ([`super::acquit_kerf_by_stock_top`]), so off the crest a band is clear;
//! - a column that the program ahead did not cut stands at the round over its
//!   centre ([`uncut_to_the_round`]).
//!
//! A bar that stands upright has a flat, exact top, and each other stock has no
//! round: their verdicts do not change.

use super::RoundBar;
use super::kerf_reach::stands_down;
use super::types::VerifyContext;

use crate::stock_sim::{Columns, Dexel};

/// How far under the round inside of the mesh a column can read and be uncut, mm.
/// The heights of a turned mesh have this noise.
const NOISE: f64 = 1e-5;

/// The bar of `cx`, where it does not stand upright and the laws of a feed are read.
pub(super) fn lying(cx: &VerifyContext) -> Option<RoundBar> {
    cx.round_bar.filter(|bar| !bar.is_upright() && !stands_down(cx))
}

/// `cx` with the top of the stock at the true top of its bar. `None` where the top
/// is that high already, or there is no such bar.
pub(super) fn raised<'a>(cx: &VerifyContext<'a>) -> Option<VerifyContext<'a>> {
    let top = lying(cx)?.top();
    (top > cx.stock_top_z).then(|| VerifyContext { stock_top_z: top, ..cx.clone() })
}

/// The columns of `ahead` with the metal that the bar has over its mesh. A column
/// that is not under the round inside of the mesh counts as uncut. A cut that goes
/// less deep than the mesh error is thus not seen. `None` for a stock that is no
/// grid: the raw stock then stands.
pub(super) fn uncut_to_the_round(bar: RoundBar, ahead: &Columns<'_>) -> Option<Dexel> {
    let grid = ahead.grid()?;
    let inside = bar.inside();
    let tops: Vec<f64> = (0..grid.ny)
        .flat_map(|iy| (0..grid.nx).map(move |ix| (ix, iy)))
        .map(|(ix, iy)| {
            let (q, left) = (grid.center(ix, iy), grid.top_at(ix + iy * grid.nx));
            match bar.top_at(q) {
                // A height that is no number stays one: the reader refuses it.
                Some(top) if !left.is_nan() && inside.top_at(q).is_none_or(|mesh| left >= mesh - NOISE) => left.max(top),
                _ => left,
            }
        })
        .collect();
    Some(grid.with_tops(&tops))
}

#[cfg(test)]
#[path = "true_top_tests.rs"]
mod tests;
