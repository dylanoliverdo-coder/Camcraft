//! Issue #9365: a side that a cut made, in the box over a carried stock.
//!
//! A side-on or a tilted turn reads the body again, one ray at each column
//! centre. A face that an earlier setup cut level is a side then. It can stand up
//! to half a cell past the last column with metal, and the box ended there: up to
//! 0.25 mm in the metal with 12 mm tools. A rapid that went past there had no
//! finding, and the job posted.
//!
//! `Body::side_reach` finds that face from the exact record of the cuts, also where
//! it is no level face: the top of a cusp or a slope can stand between two grid
//! lines (#9392), and so can a tooth between two walls or a ridge with steep flanks
//! (#9670). Each side of the box moves out to it. Where the body has no
//! record, or only a film stands there, the side moves by the half cell. No side
//! moves in, and none moves past the uncut stock. The top of a face that a turn
//! leans still reads as its columns do between two rows (#9351).
//!
//! Provenance: our own design notes (a cell-centre sample is no proof of air,
//! #6260); no vendor material consulted.

use std::sync::Arc;

use super::super::{Bounds, Chain};
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarryTurn};

/// Float noise of a face (mm).
const NOISE: f64 = 1e-6;

/// Did a setup before the last one cut, and does a turn of the chain read the body
/// again? No other box has a side that this module moves.
pub(in crate::rest) fn applies(chain: &Chain) -> bool {
    chain.cut_before() && chain.segments.iter().filter_map(|s| s.turn.as_ref()).any(CarryTurn::re_read)
}

/// The box that holds the metal of `body`; without a limit where only films stand.
/// Each operation of a setup asks for the same body, so its box is kept with it.
pub(in crate::rest) fn held(body: &Arc<Body>) -> Bounds {
    let far = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    crate::rest::carried_cache::side_reach(body).unwrap_or((Point3::new(-far.x, -far.y, -far.z), far))
}

/// The box that holds two boxes.
pub(in crate::rest) fn both((a0, a1): Bounds, (b0, b1): Bounds) -> Bounds {
    (
        Point3::new(a0.x.min(b0.x), a0.y.min(b0.y), a0.z.min(b0.z)),
        Point3::new(a1.x.max(b1.x), a1.y.max(b1.y), a1.z.max(b1.z)),
    )
}

/// The box that two boxes share.
pub(in crate::rest) fn shared((a0, a1): Bounds, (b0, b1): Bounds) -> Bounds {
    (
        Point3::new(a0.x.max(b0.x), a0.y.max(b0.y), a0.z.max(b0.z)),
        Point3::new(a1.x.min(b1.x), a1.y.min(b1.y), a1.z.min(b1.z)),
    )
}

/// The box of the columns with each side in X and Y out to `held`, by `half` a cell
/// where that has no limit, and not past `rim`, the uncut stock. The top is read at
/// the centres. A ridge between two lines can stand more than `half` out (#9392).
pub(super) fn out((lo, hi): Bounds, (h0, h1): Bounds, half: f64, (b0, b1): Bounds) -> Bounds {
    // `held` ends less than half a cell inside the columns where the uncut stock ends
    // in their last cell. Further inside, it left a column of film out: then the half
    // cell holds.
    let step = |past: f64| if past > NOISE - half && past.is_finite() { past.max(0.0) } else { half };
    let low = |at: f64, held: f64, rim: f64| (at - step(at - held)).max(rim);
    let high = |at: f64, held: f64, rim: f64| (at + step(held - at)).min(rim);
    (
        Point3::new(low(lo.x, h0.x, b0.x), low(lo.y, h0.y, b0.y), lo.z),
        Point3::new(high(hi.x, h1.x, b1.x), high(hi.y, h1.y, b1.y), hi.z),
    )
}

/// The salt of such a chain: a path that was judged against the short box reads
/// Stale one time (the #3704 law).
pub(super) fn write_salt(chain: &Chain, h: &mut impl std::hash::Hasher) {
    if !skip_salt() && applies(chain) {
        h.write(b"carried-cut-side-9365");
        if !skip_cusp_salt() {
            h.write(b"carried-cut-side-9392");
            if !skip_thin_salt() {
                h.write(b"carried-cut-side-9670");
                if !skip_ramp_salt() {
                    // The side of a ball or a bull-nose ramp, and a skin at the side of
                    // the blank (#9887).
                    h.write(b"carried-cut-side-9887");
                    if !skip_slanted_salt() {
                        // Thin metal between two walls that are not parallel (#10215).
                        h.write(b"carried-cut-side-10215");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SIDE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9392 alone.
    static SKIP_CUSP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9670 alone.
    static SKIP_THIN_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9887 alone.
    static SKIP_RAMP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #10215 alone.
    static SKIP_SLANTED_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_slanted_salt() -> bool {
    SKIP_SLANTED_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_slanted_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_ramp_salt() -> bool {
    SKIP_RAMP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_ramp_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_thin_salt() -> bool {
    SKIP_THIN_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_thin_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_cusp_salt() -> bool {
    SKIP_CUSP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_cusp_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SIDE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "cut_side_tests.rs"]
mod tests;
