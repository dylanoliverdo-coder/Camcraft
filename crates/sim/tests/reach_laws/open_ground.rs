//! Ground that a program ahead cleared, for the controls of the reach laws
//! (#9000). Law (c5) reads the open stock under a band wider than the
//! cutter, so a control that must be clean may not run its shank through
//! the raw block: the block is cut to a floor first, and only what the
//! control is about still stands.
//!
//! Provenance: our own fixture; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (wide_reach, prior).

use camcraft_sim::cl::Toolpath;
use camcraft_sim::stock_sim::{Columns, Dexel, Stock};
use camcraft_sim::verify::{VerifyContext, Warning, verify_bodies_with_prior};

/// A rectangle `[x0, y0, x1, y1]`.
pub(super) type Rect = [f64; 4];

/// The verdict on `path` after a program ahead cut the block `block` to
/// Z 0, all but the columns over `stands`, which end at its height.
pub(super) fn verify_after_clearing(path: &Toolpath, cx: &VerifyContext, block: Rect, stands: (Rect, f64)) -> Vec<Warning> {
    let [x0, y0, x1, y1] = block;
    let ([sx0, sy0, sx1, sy1], top) = stands;
    let mut stock = Stock::Column(Dexel::block(x0, y0, x1, y1, cx.stock_top_z, 0.5).expect("grid"));
    let inside = |c: camcraft_sim::geo2d::Point2| (sx0..=sx1).contains(&c.x) && (sy0..=sy1).contains(&c.y);
    stock.set_tops(|_, c, _| if inside(c) { top } else { 0.0 }).expect("a column stock");
    let Stock::Column(dex) = stock else { panic!("a column stock") };
    verify_bodies_with_prior(path, cx, &[], || Some(Columns::of_grid(&dex)), cx.z_tol)
}
