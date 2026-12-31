//! #9377: the blocks past the first one that the pattern folders show, as the first traverse reads them: a folder ahead, a later one of the setup,
//! or one of a later setup that carries the stock on (#9356). That rapid comes from an unknown X/Y, so it can go over each block on the
//! table. In a turned setup, or along a tilted axis, such a block can stand higher than the first one. Its points then raise the stock
//! top, and they ride the rotaries with the work.
//!
//! - A place counts, unless it is proved to be on the part of the first place. No proof is no credit. That holds for a copy of the
//!   operation itself too: that it cuts there does not say on which block.
//! - Where the blocks are uncut the proof is a point that is in the uncut stock and in its copy there: two blocks cannot be in one
//!   place. A pitch that is the size of the block, rounded, is two blocks (#9402). After an earlier setup the parts can be narrower, so the proof is the part that they left
//!   ([`OnTheTable`]), also where a setup with its own stock in the same hold starts a chain without their cuts.
//! - A setup in the same hold can declare a stock of another size than the block that stands (#9445). The block of another folder has
//!   the size of the one that stands, and that one must agree with the proof ([`super::rapid_clip::ClippedBlocks`]).
//! - An operation in no folder cuts the first block only. So a block at another place is never read smaller than the uncut stock that the
//!   chain of setups starts with: `carried` is only the box round what is left of the first one.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle};
use crate::operation::SrcRef;
use crate::rest::{OnTheTable, Proof, blocks_past_the_first};

/// The most facets, over all the places, that are read one by one. Over it each block is the box round it, and no place has a proof.
const MOST_FACETS: usize = 400_000;

/// The points of the stock of the setup, moved to each block that a place past the first one shows. No point of such a block is higher than the
/// highest of them, along any axis. Empty for a job with no such block. `carried` is the stock that `carried_stock::judged` puts in
/// place of the setup's own one.
///
/// # Errors
/// The program ahead is refused, or the block that stands cannot be read, so the blocks are not known.
pub(super) fn points(world: &World, op_name: &str, setup: Option<&str>, carried: Option<&(Vec<Triangle>, (Point3, Point3))>) -> Result<Vec<Point3>, String> {
    Ok(by_place(world, op_name, setup, carried)?.concat())
}

/// [`points`], one list for each block (#9727: the box round two blocks holds the air between them).
///
/// # Errors
/// As [`points`].
pub(super) fn by_place(world: &World, op_name: &str, setup: Option<&str>, carried: Option<&(Vec<Triangle>, (Point3, Point3))>) -> Result<Vec<Vec<Point3>>, String> {
    let places = blocks_past_the_first(world, op_name, setup)?;
    let (block, apart) = read(world, op_name, setup, carried, &places)?;
    Ok(apart.iter().map(|v| block.iter().map(|p| Point3::new(p.x + v[0], p.y + v[1], p.z + v[2])).collect()).collect())
}

/// The places past the first one that show a block of their own, for a law that reads the solid at each of them (#10026). A place that is
/// proved to be on the part of the first one shows none, as in [`points`]. Where the proof cannot be read, each place counts.
///
/// # Errors
/// The program ahead is refused, so the places are not known.
pub(super) fn apart(world: &World, op_name: &str, setup: Option<&str>, carried: Option<&(Vec<Triangle>, (Point3, Point3))>) -> Result<Vec<[f64; 3]>, String> {
    let places = blocks_past_the_first(world, op_name, setup)?;
    Ok(read(world, op_name, setup, carried, &places).map_or_else(|_| places.iter().map(|(v, _)| *v).collect(), |(_, apart)| apart))
}

/// The points of the block that stands at a place past the first one, and the ones of `places` that are not proved to be on the first part.
fn read(world: &World, op_name: &str, setup: Option<&str>, carried: Option<&(Vec<Triangle>, (Point3, Point3))>, places: &[([f64; 3], Proof)]) -> Result<(Vec<Point3>, Vec<[f64; 3]>), String> {
    if places.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let own;
    let (facets, aabb) = match carried {
        Some((facets, aabb)) => (Some(facets), Some(*aabb)),
        None => {
            own = crate::setup_stock::effective_stock_facets(world, setup);
            (own.as_ref(), crate::setup_stock::effective_stock_aabb(world, setup).map(|b| (b.min, b.max)))
        }
    };
    let few = |f: &[Triangle]| f.len().saturating_mul(places.len()) <= MOST_FACETS;
    let exact = facets.filter(|f| few(f) && crate::model_fidelity::stock_fidelity_known(world, setup));
    let mut block = super::first_traverse::rides_of(exact.map(Vec::as_slice), aabb, &[]);
    // The mesh of a declared round stands inside its circle, so a bar beside can be higher than its mesh (#9400). A carried bar is a
    // box round that mesh, so the round comes from the declared stock.
    let round = crate::setup_stock::effective_stock_facets(world, setup).and_then(|f| super::round_top::declared(world, setup, Some(&f), &SrcRef::Stock, &[]));
    if let Some(bar) = round {
        let solid = bar.solid();
        if few(&solid) {
            block.extend(bar.rims());
        } else if let Some(round) = super::rapid_copies::box_round(&solid) {
            block.extend(round.iter().flat_map(|t| [t.a, t.b, t.c]));
        }
    }
    let behind = super::rapid_clip::ClippedBlocks::of(world, &crate::rest::BehindClip::of(world, op_name, setup));
    // One owner says what stands there (#9809).
    let blocks = super::stands_there::uncut_blocks(world, op_name, setup, &behind)?;
    for b in &blocks {
        let round = if few(&b.solid) { None } else { super::rapid_copies::box_round(&b.solid) };
        // It can stand past its mesh by the error of the mesh, to each side. For a carried bar the rims have that.
        let e = if b.behind { b.error } else { 0.0 };
        let sides: &[f64] = if e > 0.0 { &[-e, e] } else { &[0.0] };
        for p in round.as_deref().unwrap_or(&b.solid).iter().flat_map(|t| [t.a, t.b, t.c]) {
            for &x in sides {
                for &y in sides {
                    block.extend(sides.iter().map(|&z| Point3::new(p.x + x, p.y + y, p.z + z)));
                }
            }
        }
    }
    let uncut = match blocks.iter().find(|b| !b.behind) {
        Some(b) => Some(b.solid.clone()).filter(|s| b.known && few(s)),
        None => exact.cloned(),
    };
    let stretch = crate::rest::pitch_stretch(world); // #9402
    let meets = |v| behind.shared(v) && uncut.as_ref().is_some_and(|f| super::rapid_stack::share_a_point(f, f, v, stretch));
    // It sweeps the program ahead only where a place needs that.
    let mut table = OnTheTable::of(world, op_name, setup);
    let apart = places.iter().filter(|(v, proof)| !(meets(*v) && table.holds(*v, *proof))).map(|(v, _)| *v).collect();
    Ok((block, apart))
}

/// The height of the highest of `points`, along the tool of the plane `frame`.
pub(super) fn top(points: &[Point3], frame: Option<&crate::cl::TiltedFrame>) -> f64 {
    points.iter().map(|&p| frame.map_or(p.z, |f| f.z_local(p))).fold(f64::NEG_INFINITY, f64::max)
}

/// The blocks that a start at their exact top is held for: `standing`, and those of `beside` that the setup does not show. On the level
/// of the setup's own stock the height is a choice of the user (#9330). Where the work turns, the level says nothing, so each block is
/// read.
pub(super) fn with_hidden(standing: &[Point3], beside: &[Point3], (beside_top, own_top): (f64, f64), turns: bool) -> Vec<Point3> {
    let hidden = turns || beside_top > own_top + crate::verify::POSTED_ROUNDING;
    standing.iter().chain(beside.iter().filter(|_| hidden)).copied().collect()
}

#[cfg(test)]
#[path = "blocks_beside_tests.rs"]
mod tests;
