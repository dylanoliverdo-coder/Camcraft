//! A feed straight down of a tool that does not cut at its centre, at each copy of a pattern folder (#9347).
//!
//! The planner and law (d4) read the stock at the first place of the path. The post writes the path at each enabled copy, and there
//! the same feed can go into solid. So each such feed is read at each copy, against the solids that stand there
//! ([`crate::verify::PlungesThere`]): the raw stock by its own facets, less what the program cut there before this copy.
//!
//! - The kinds are those whose planner refuses such a feed at the first place. A drill, a tap, a bore and a thread mill are not read.
//! - The post writes the copies by their number, so what this path cuts at a lower copy is cut.
//! - A block that only an operation of another folder shows is read too, also for a path in no folder (#9367).
//! - The block of the first place is not read again at that place: the planner and the laws there have done it.
//! - What cannot be read holds each such feed that ends under the stock top.
//!
//! Provenance: our own reading of the shop rule "a tool with no edge at its centre does not plunge into solid", for the document
//! model of #3012.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::stock_sim::Dexel;
use crate::tools::Tool;
use crate::verify::{self, PlungesThere, StockThere, VerifyContext, Warning};

use super::OpParams;
use super::rapid_copies::{AtCopies, CutAt, SHOWN, V, sub, whose};

/// The most cells along one side of the grid under one feed.
const MOST_CELLS: f64 = 1000.0;
/// How each note of this reading goes on after the name of its copy ([`whose`]).
const SAID: &str = ": a tool that does not cut at its centre feeds straight down into stock";
const UNREAD: &str = "the stock at the copies of the pattern folder cannot be read, so each feed straight down of a tool that does not cut at its centre is held";

/// Is a feed straight down into stock a fault for `params` with `tool`?
pub(super) fn reads(params: &OpParams, tool: &Tool) -> bool {
    !tool.center_cutting
        && matches!(
            params,
            OpParams::Face { .. }
                | OpParams::Contour { .. }
                | OpParams::Pocket { .. }
                | OpParams::Slot { .. }
                | OpParams::Adaptive2D { .. }
                | OpParams::Offset2D { .. }
                | OpParams::Circular { .. }
                | OpParams::TrochoidalSlot { .. }
                | OpParams::Pocket3D { .. }
                | OpParams::Finish3D { .. }
        )
}

/// [`reads`] for the tool of that name.
pub(super) fn reads_named(world: &World, tool_name: &str, params: &OpParams) -> bool {
    crate::model::find_by_name(world, tool_name).and_then(|e| crate::model::tool_of(world, &e)).is_some_and(|t| reads(params, &t))
}

/// The note of this reading on a path, for the text of the refusal.
pub(super) fn copy_said(notes: &[String]) -> Option<&str> {
    notes.iter().map(String::as_str).find(|n| n.starts_with(UNREAD) || (n.starts_with("copy ") || n.starts_with(SHOWN)) && n.contains(SAID))
}

/// Name each feed straight down that goes into stock at a copy. The note names the first such copy. `near`: the solids at each copy,
/// `None` where they cannot be read; `all_in_it`: do the moves meet nothing at a copy that they do not meet at the first place?
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    (places, cuts): (&[(u32, V)], Option<CutAt<'_>>),
    near: Option<&AtCopies>,
    all_in_it: &dyn Fn(&[usize]) -> bool,
    warns: &mut Vec<Warning>,
) -> Option<String> {
    let error = cx.model_excess.max(0.0);
    let tops = near.iter().flat_map(|n| n.solids.iter().flatten()).flat_map(|t| [t.a.z, t.b.z, t.c.z]);
    let top = tops.fold(cx.stock_top_z, f64::max) + error;
    // The mesh error grows the stock and not the tool: what a cut took is exact.
    let cx = &VerifyContext { model_excess: 0.0, stock_top_z: top, ..cx.clone() };
    let mut open = verify::feeds_straight_down(path, cx);
    open.retain(|at| !warns.iter().any(|w| matches!(w, Warning::CenterCutPlunge { at: i } if i == at)));
    if open.is_empty() {
        return None;
    }
    let Some(near) = near else {
        return if all_in_it(&open) { None } else { unread(open, warns) };
    };
    let reader = PlungesThere::new(path, cx, bodies);
    let mut said = None;
    for (k, ((n, at), mine)) in places.iter().zip(&near.of).enumerate() {
        let own_place = at.iter().all(|x| *x == 0.0);
        let there = mine.iter().filter_map(|s| near.solids.get(*s).zip(near.unmoved.get(*s)));
        let solids: Vec<&[Triangle]> = there.filter(|(_, unmoved)| !(own_place && **unmoved)).map(|(s, _)| s.as_slice()).collect();
        let before: Vec<V> = places.iter().take(k).map(|(_, c)| sub(*at, *c)).collect();
        let raw = StockThere { solids: &solids, error, before: &before, ahead: None };
        let mut grids: HashMap<[u64; 2], Option<Dexel>> = HashMap::new();
        let mut hit = Vec::new();
        for &i in &open {
            if camcraft_motion::cancel::check_inner().is_err() {
                return unread(open, warns);
            }
            if !reader.into_stock(i, &raw) {
                continue;
            }
            let cleared = path.moves.get(i).zip(cuts).is_some_and(|(m, cuts)| {
                let grid = grids.entry([m.to.x.to_bits(), m.to.y.to_bits()]).or_insert_with(|| under(cx, m.to.x, m.to.y).map(|uncut| cuts(k, uncut)));
                grid.as_ref().is_some_and(|ahead| !reader.into_stock(i, &StockThere { solids: &solids, error, before: &before, ahead: Some(ahead) }))
            });
            if !cleared {
                hit.push(i);
            }
        }
        if !hit.is_empty() && said.is_none() {
            said = Some(format!("{}{SAID} that stands there - use an entry with no plunge, a tool that cuts at its centre, or cut that stock ahead at each copy", whose(places, *n, *at)));
        }
        open.retain(|i| !hit.contains(i));
        warns.extend(hit.into_iter().map(|at| Warning::CenterCutPlunge { at }));
    }
    said
}

/// The stock at the copies cannot be read, so no such feed is clear.
fn unread(open: Vec<usize>, warns: &mut Vec<Warning>) -> Option<String> {
    warns.extend(open.into_iter().map(|at| Warning::CenterCutPlunge { at }));
    Some(format!("{UNREAD} - use an entry with no plunge, or a tool that cuts at its centre"))
}

/// Uncut stock under the tool at that place. The cells are small enough for a hole that is open for the tool to read as open.
fn under(cx: &VerifyContext, x: f64, y: f64) -> Option<Dexel> {
    let r = cx.tool.radius;
    let least = (2.0 * r / MOST_CELLS).max(0.02);
    let cell = (r / 8.0).min(0.5 * super::ENTRY_CLEARANCE).max(least);
    let half = r + 2.0 * cell;
    Dexel::block(x - half, y - half, x + half, y + half, cx.stock_top_z, cell).ok()
}
