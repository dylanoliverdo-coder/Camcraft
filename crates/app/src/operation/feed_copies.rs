//! The shank and the holder on a feed, at each copy of a pattern folder (#9342).
//!
//! The laws (c), (c4) and (c5) read a feed at the first place of the path. The post writes the path at each enabled copy, and there
//! the shank or the holder can go into stock that the first place does not have. So each feed with a part of the stack under the top
//! of the stock is read at each copy: first against the solids that stand there, and where they do not clear it, against the grid of
//! [`super::rapid_copies`], less what the program cut there before this copy and less the own cuts of the path.
//!
//! - A block that only an operation of another folder shows is read too, also for a path in no folder (#9280).
//! - It only adds findings, after the acquittals: those read the solid of the first place.
//! - The block of the first place is not read again: the laws there have done it, on the highest stock of all copies.
//! - What cannot be read holds each such feed.
//!
//! Provenance: our own reading of the shop rule "holder and shank stay clear of standing stock", for the document model of #3012.

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::stock_sim::{Columns, Dexel};
use crate::verify::{self, FeedsThere, VerifyContext, Warning};

use super::rapid_copies::{AtCopies, CutAt, SHOWN, V, past_the_first, side, whose};

/// The most scans whose grid is kept: a place inside a plate of parts, its four sides and its four corners are nine.
const MOST_READ: usize = 9;

/// How each note of this reading goes on after the name of its copy ([`whose`]).
const SAID: &str = ": the shank or the holder goes into the stock there on a feed";
const UNREAD: &str = "the stock at the copies of the pattern folder cannot be read, so each feed with the shank or the holder under the stock top is held";

/// The note of this reading on a path, for the text of the refusal.
pub(super) fn copy_said(notes: &[String]) -> Option<&str> {
    notes.iter().map(String::as_str).find(|n| n.starts_with(UNREAD) || (n.starts_with("copy ") || n.starts_with(SHOWN)) && n.contains(SAID))
}

/// Name each feed whose shank or holder goes into stock at a copy. The note names the first such copy. `first` is the stock of the
/// first place; `near`: the solids at each copy, `None` where they cannot be read; `all_in_it`: do the moves meet nothing at a copy
/// that they do not meet at the first place?
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    (places, cuts, first): (&[(u32, V)], Option<CutAt<'_>>, &[Triangle]),
    near: Option<&AtCopies>,
    all_in_it: &dyn Fn(&[usize]) -> bool,
    warns: &mut Vec<Warning>,
) -> Option<String> {
    // A copy can stand lower than the first place.
    let tops = near.iter().flat_map(|n| n.solids.iter().flatten()).flat_map(|t| [t.a.z, t.b.z, t.c.z]);
    let cx = &VerifyContext { stock_top_z: tops.fold(cx.stock_top_z, f64::max), ..cx.clone() };
    let mut open = verify::feed_suspects(path, cx);
    open.retain(|at| !warns.iter().any(|w| matches!(w, Warning::ShankHit { at: i, .. } | Warning::SweepHit { at: i, .. } if i == at)));
    if open.is_empty() {
        return None;
    }
    let Some(near) = near else {
        return if all_in_it(&open) { None } else { unread(open, warns) };
    };
    let mut met: Vec<Vec<usize>> = Vec::with_capacity(near.solids.len());
    for (solid, unmoved) in near.solids.iter().zip(&near.unmoved) {
        if camcraft_motion::cancel::check_inner().is_err() {
            return unread(open, warns);
        }
        met.push(if *unmoved { Vec::new() } else { verify::feeds_unproved(path, cx, solid, &open) });
    }
    if met.iter().all(Vec::is_empty) {
        return None;
    }
    let cell = side(path, cx, &open);
    // The mesh error grows the stock and not the tool: what a cut took is exact.
    let exact = VerifyContext { model_excess: 0.0, stock_top_z: cx.stock_top_z + cx.model_excess, ..cx.clone() };
    let reader = FeedsThere::new(path, &exact, bodies);
    let mut said = None;
    // The feeds and the grid of the last scans. In a row of parts each inner copy has the same neighbours.
    let mut read: Vec<(Vec<usize>, Dexel)> = Vec::new();
    for (k, ((n, at), mine)) in places.iter().zip(&near.of).enumerate() {
        let here = || mine.iter().filter(|k| !met[**k].is_empty());
        let mut struck: Vec<usize> = here().flat_map(|k| met[*k].iter().copied()).filter(|i| open.binary_search(i).is_ok()).collect();
        struck.sort_unstable();
        struck.dedup();
        if struck.is_empty() {
            continue;
        }
        let solids: Vec<&[Triangle]> = here().map(|k| near.solids[*k].as_slice()).collect();
        let grid = match past_the_first(path, cx, (&struck, cell), (&solids, first), |dex| match cuts {
            Some(cuts) => cuts(k, dex),
            None => dex,
        }) {
            Ok(None) => continue,
            Ok(Some(grid)) => grid,
            Err(_) => return unread(open, warns),
        };
        // The same feeds over the same grid: the scan of that copy found them clear, or they are not open now.
        if read.iter().any(|(feeds, seen)| *feeds == struck && same_grid(seen, &grid)) {
            continue;
        }
        let hit = reader.hits(&struck, &Columns::of_grid(&grid));
        if read.len() == MOST_READ {
            read.remove(0);
        }
        read.push((struck, grid));
        if !hit.is_empty() && said.is_none() {
            said = Some(format!("{}{SAID} - use a longer tool or a thinner holder, or cut that stock ahead at each copy", whose(places, *n, *at)));
        }
        open.retain(|i| !hit.contains(i));
        warns.extend(hit.into_iter().map(named));
    }
    said
}

/// Is each column of the two the same, to the last bit?
fn same_grid(a: &Dexel, b: &Dexel) -> bool {
    let of = |d: &Dexel| ([d.x0, d.y0, d.cell, d.stock_z].map(f64::to_bits), d.nx, d.ny);
    of(a) == of(b) && (0..a.nx * a.ny).all(|k| a.top_at(k).to_bits() == b.top_at(k).to_bits())
}

fn named(at: usize) -> Warning {
    Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }
}

/// The stock at the copies cannot be read, so no such feed is clear.
fn unread(open: Vec<usize>, warns: &mut Vec<Warning>) -> Option<String> {
    warns.extend(open.into_iter().map(named));
    Some(format!("{UNREAD} - use a longer tool"))
}
