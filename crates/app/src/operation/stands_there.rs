//! What stands at a place of the copies that is not proved to be on the part of the first place (#9809). One owner for each reader of
//! the copies: the uncut block that was put on the table, with its full height. That a setup reads a lower or a narrower stock says
//! nothing of a second block, whatever made it so: an own stock, or a carried one that an earlier setup faced or cut narrow.
//!
//! - The rapids, the feeds straight down and the shank and the holder on a feed ask it in [`judge`], after
//!   [`super::rapid_copies`]. That reading takes the stock top of the first part, and what is inside of its uncut block has been read
//!   there. Neither is so for a second block, so each one is read here by itself. It only adds findings.
//! - The first traverse asks it in [`super::blocks_beside`].
//! - Only a cut that the program made at that block makes it lower: one of an operation ahead in the setup, and one of an earlier setup whose
//!   own folder made it at that same place, with all its copies on and a path that is not out of date. The last counts in a carried stock
//!   only: behind an own stock it would free a job that was held.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use crate::cl::{TiltedFrame, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::Dexel;
use crate::verify::{self, VerifyContext, Warning};

use super::rapid_clip::ClippedBlocks;
use super::rapid_copies::{AtCopies, CutAt, MOST_FACETS, MOST_SOLIDS, SAME, V, box_round, sub, swept};
use super::rapid_stack::Span;

/// An uncut block, in the frame of the operation.
#[derive(Clone)]
pub(super) struct Uncut {
    /// Its shape, or the box round it where that is not known.
    pub(super) solid: Vec<Triangle>,
    /// The shape is known.
    pub(super) known: bool,
    /// How far it stands past its mesh.
    pub(super) error: f64,
    /// It stands behind an own stock in the same hold. Else it is the one that the stock of the setup was carried from.
    pub(super) behind: bool,
}

/// The uncut blocks that can stand at such a place, beside the stock that the setup reads. Empty where that stock is the block.
///
/// # Errors
/// The program ahead is refused, or a block cannot be read.
pub(super) fn uncut_blocks(world: &World, op_name: &str, setup: Option<&str>, behind: &ClippedBlocks) -> Result<Vec<Uncut>, String> {
    let mut out = Vec::new();
    if let Some(solid) = behind.standing().map_err(|()| format!("the stock of an earlier setup in the same hold {UNREAD}"))? {
        out.push(Uncut { solid: solid.to_vec(), known: true, error: behind.error, behind: true });
    }
    // The first of the solids is the uncut stock. The others are what a later setup declares, which can be wider than the part.
    if let Some(solids) = crate::rest::carried_solids(world, op_name, setup)? {
        let no_height = || format!("the stock of an earlier setup {UNREAD}");
        let (of, solid) = solids.into_iter().next().ok_or_else(no_height)?;
        let error = super::contour_stock::allowance(world, of.as_deref()).filter(|_| verify::closed_solids(std::slice::from_ref(&solid)));
        let solid = if error.is_some() { solid } else { box_round(&solid).ok_or_else(no_height)? };
        out.push(Uncut { solid, known: error.is_some(), error: error.unwrap_or(0.0), behind: false });
    }
    Ok(out)
}

const UNREAD: &str = "cannot be read, so the height of the block at a second place is not known";

impl Uncut {
    /// The same in the frame of a 3+2 plane.
    pub(super) fn in_plane(&self, frame: &TiltedFrame) -> Self {
        Self { solid: frame.local_facets(&self.solid), ..self.clone() }
    }
}

/// What [`judge`] takes of a path.
pub(super) struct There<'a> {
    /// Number and shift of each copy.
    pub(super) places: &'a [(u32, V)],
    /// The places that are not proved to be on the first part. None where they cannot be read.
    pub(super) unproved: Option<Vec<V>>,
    /// `Err`: such a block cannot be read, so no height is clear of it.
    pub(super) uncut: Result<&'a [Uncut], &'a String>,
    pub(super) cuts: Option<&'a crate::rest::CutsThere>,
    pub(super) plunges: bool,
    /// How much higher than the first one a block can stand. The stock top of the context has it already.
    pub(super) rise: f64,
}

/// The top of the highest uncut block beside a copy: no note of a rapid names a lower one.
pub(super) fn highest(uncut: Result<&[Uncut], &String>) -> f64 {
    uncut.unwrap_or_default().iter().flat_map(|u| &u.solid).flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

/// The rapids, the plunges and the feeds of `path` at each copy, against the uncut blocks there, also the one at the place of the copy
/// itself: the laws of the first place read the lower stock. What the program cuts from one block says nothing of another one, so of the blocks
/// near a copy each one is read by itself.
pub(super) fn judge(path: &Toolpath, cx: &VerifyContext, bodies: &[std::ops::Range<usize>], there: &There<'_>, warns: &mut Vec<Warning>) -> Vec<String> {
    if there.unproved.as_ref().is_some_and(Vec::is_empty) {
        return Vec::new();
    }
    let unknown = there.uncut.is_err();
    let uncut = there.uncut.unwrap_or_default();
    if uncut.is_empty() && !unknown {
        return Vec::new();
    }
    let top = uncut.iter().flat_map(|u| &u.solid).flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(if unknown { f64::INFINITY } else { f64::NEG_INFINITY }, f64::max);
    let error = uncut.iter().map(|u| u.error).fold(cx.model_excess.max(0.0), f64::max);
    let cx = &VerifyContext { model_excess: error, stock_top_z: cx.stock_top_z.max(top + there.rise), ..cx.clone() };
    let all: Vec<usize> = (0..path.moves.len()).collect();
    let layers = there.unproved.as_ref().filter(|_| !unknown && error.is_finite()).and_then(|blocks| layers((there.places, uncut), blocks, swept(path, cx, &all)));
    let mut read = |near: Option<&AtCopies>, rapid: Option<CutAt<'_>>, cuts: Option<CutAt<'_>>| {
        let no = |_: &[usize]| false;
        let rapids = super::rapid_copies::rapids(path, cx, bodies, (there.places, rapid, &[], None), near, &no, warns);
        let plunges = there.plunges.then(|| super::plunge_copies::judge(path, cx, bodies, (there.places, cuts), near, &no, warns)).flatten();
        let feeds = super::feed_copies::judge(path, cx, bodies, (there.places, cuts, &[]), near, &no, warns);
        rapids.into_iter().chain(plunges).chain(feeds).collect::<Vec<String>>()
    };
    let Some(layers) = layers else { return read(None, None, None) };
    let mut said = Vec::new();
    for layer in &layers {
        // #10200: only the rapid reading covers whole cells, so only it takes the columns that are cut to the box of the block.
        // The feeds and the plunges read columns at points: a column lowered to the edge would clear a holder beside it.
        let cut_at = |boxed: bool, k: usize, dex: Dexel| match (there.cuts, there.places.get(k), layer.blocks.get(k)) {
            (Some(cuts), Some((_, at)), Some(Some((block, false)))) => {
                let within = if boxed { footprint(&layer.near, k, cx.model_excess, dex.cell) } else { None };
                cuts.cut_block(*at, *block, within, dex)
            }
            (Some(cuts), Some((_, at)), _) => cuts.cut(*at, dex),
            _ => dex,
        };
        let (rapid, plain) = (|k: usize, dex: Dexel| cut_at(true, k, dex), |k: usize, dex: Dexel| cut_at(false, k, dex));
        for note in read(Some(&layer.near), Some(&rapid), Some(&plain)) {
            if !said.contains(&note) {
                said.push(note);
            }
        }
    }
    said
}

/// The plan box of the one block beside copy `k`, past it by the mesh error as the columns are grown by it.
fn footprint(near: &AtCopies, k: usize, error: f64, cell: f64) -> Option<[f64; 4]> {
    let [j] = near.of.get(k)?.as_slice() else { return None };
    let b = crate::setup_align::bounds(near.solids.get(*j)?.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    let by = (error.max(0.0) / cell).ceil() * cell;
    Some([b.min.x - by, b.min.y - by, b.max.x + by, b.max.y + by])
}

/// For each copy at most one of the uncut blocks beside it, as that copy has it.
#[derive(Default)]
struct Layer {
    near: AtCopies,
    /// The place of the block, for each copy, and if it stands behind an own stock.
    blocks: Vec<Option<(V, bool)>>,
    known: HashMap<(usize, [i64; 3]), usize>,
}

/// All of the uncut blocks beside the copies. `None` when that is too much to read, and when the work is cancelled.
fn layers((places, uncut): (&[(u32, V)], &[Uncut]), blocks: &[V], reach: Span) -> Option<Vec<Layer>> {
    let spans: Vec<Span> = uncut.iter().map(|u| Span::of(u.solid.iter().flat_map(|t| [t.a, t.b, t.c]))).collect();
    let (mut out, mut solids, mut facets) = (Vec::<Layer>::new(), 0usize, 0usize);
    for (n, (_, c)) in places.iter().enumerate() {
        camcraft_motion::cancel::check_inner().ok()?;
        let beside = blocks.iter().map(|b| (*b, sub(*c, *b)));
        let met = beside.flat_map(|(b, v)| uncut.iter().zip(&spans).enumerate().filter(move |(_, (_, own))| own.moved([-v[0], -v[1]]).meets(reach)).map(move |(k, (u, _))| (b, v, k, u)));
        for (i, (b, v, k, u)) in met.enumerate() {
            if out.len() == i {
                out.push(Layer::default());
            }
            let layer = out.get_mut(i)?;
            layer.near.of.resize(n + 1, Vec::new());
            layer.blocks.resize(n + 1, None);
            let at = *layer.known.entry((k, v.map(|x| (x / SAME).round() as i64))).or_insert(layer.near.solids.len());
            if at == layer.near.solids.len() {
                (solids, facets) = (solids + 1, facets.saturating_add(u.solid.len()));
                if solids > MOST_SOLIDS || facets > MOST_FACETS {
                    return None;
                }
                let to = |p: Point3| Point3::new(p.x - v[0], p.y - v[1], p.z - v[2]);
                layer.near.unmoved.push(false);
                layer.near.solids.push(u.solid.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect());
            }
            (layer.near.of[n], layer.blocks[n]) = (vec![at], Some((b, u.behind)));
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "stands_there_tests.rs"]
mod tests;
