//! The blocks that really stand where a later setup in the same hold declares a stock of another size (#9445).
//!
//! The part does not move there, so the block that the program started on still stands past the own stock of the setup. Two blocks
//! beside each other are one block apart: that is true for the block that stands, and not for a stock that is only declared larger.
//! And a second block has the size of the one that stands, not the one of a stock that is declared narrower or lower.
//!
//! - The proof "one block" must hold for each block on the way back to the start. A smaller one can only show more blocks.
//! - The block at another place is the one where the stock starts, uncut: the cuts of the setups before the clip are not read.
//! - A block counts where the program ahead runs in its setup or in one before it, as for the first traverse (#9164).
//! - A model inside the block is another block too: the clip leaves the model at the first place, and nothing clips the second one.
//! - A block of the same size is not in the list. So no other project gets another verdict or another stamp.
//!
//! Provenance: our own document model of the pattern folders (#3012) and of the setups (#320).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::copies::{V, near};
use crate::geometry::{Triangle, transform_point};
use crate::schema::Location;
use crate::setup_stock::{self, StockSource};

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// The own block of a setup before a clip.
struct Block {
    setup: String,
    /// From its setup into the one that is asked for; none where that cannot be read.
    turn: Option<Location>,
    /// Its size along X, Y and Z there; none for a block that is no upright box.
    size: Option<V>,
}

/// The blocks behind the clips on the way back from a setup, the nearest one first.
pub(crate) struct BehindClip {
    blocks: Vec<Block>,
    /// The last one is where the stock starts. Else the stock starts on a block of the size that the setup reads.
    starts_there: bool,
    /// How much longer each shift can be meant than it is (#9402).
    stretch: f64,
}

/// The solid of a block and the setup whose stock it is; no solid where it cannot be read.
pub(crate) type BlockSolid = (String, Option<Vec<Triangle>>);

impl BehindClip {
    /// For the operation `name` in `setup`.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let mut out = Self { blocks: Vec::new(), starts_there: false, stretch: super::pitch_stretch(world) };
        let Some(into) = crate::setup::effective(world, setup) else { return out };
        let read = setup_stock::effective_stock_setup(world, Some(&into)).unwrap_or_else(|| into.clone());
        let order = crate::setup::names(world);
        let rank = |s: &str| crate::setup::rank(&order, Some(s));
        let entered = crate::operation::first_entered(world, name);
        let (mut clipped, mut at) = (false, into.clone());
        while let Some(before) = setup_stock::previous(world, &at) {
            if setup_stock::between(world, &before, &at) == StockSource::Own {
                let stands = setup_stock::same_hold(world, &before, &at) && crate::stock_sim::carry::one_machine(world, &before, &at).is_ok();
                if !stands || entered.is_none_or(|first| first > rank(&before)) {
                    break;
                }
                clipped = true;
            }
            // A setup that takes what the one before it leaves has no block of its own.
            if clipped && setup_stock::effective(world, &before) != Some(StockSource::FromPrevious) {
                out.starts_there = crate::stock_sim::route::is_another_block(world, &before, &read);
                if out.starts_there {
                    out.blocks.push(Block::of(world, before.clone(), &into));
                }
            }
            at = before;
        }
        out
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// How much longer each shift can be meant than it is (#9402).
    pub(crate) fn stretch(&self) -> f64 {
        self.stretch
    }

    /// The shift `v` is shorter than each of the blocks, also when each pitch in it was rounded down (#9402). So a copy there surely
    /// stands on the first one.
    pub(crate) fn one_block(&self, v: V) -> bool {
        self.shorter(v, self.stretch)
    }

    /// The same for the shift as it is. It says "yes" more often: for a reader that holds more with a "yes".
    pub(crate) fn one_block_as_it_is(&self, v: V) -> bool {
        self.shorter(v, 1.0)
    }

    fn shorter(&self, v: V, stretch: f64) -> bool {
        near(v, [0.0; 3]) || self.blocks.iter().all(|b| b.size.is_some_and(|size| within(v, size, stretch)))
    }

    /// For a stamp: does the factor change what a reader says of `v` for one of the blocks? For a block that is no upright box there is no
    /// proof, and it can.
    pub(crate) fn a_step_short(&self, v: V) -> bool {
        /// The readers can differ by the noise of a sum.
        const NOISE: f64 = 1e-9;
        let short = |size: V| within(v, size, 1.0 - NOISE) && !within(v, size, self.stretch + NOISE);
        !near(v, [0.0; 3]) && self.blocks.iter().any(|b| b.size.is_none_or(short))
    }

    /// The solid of each block, and the place in that list of the one where the stock starts.
    pub(crate) fn solids(&self, world: &World) -> (Vec<BlockSolid>, Option<usize>) {
        let solids: Vec<BlockSolid> = self.blocks.iter().map(|b| (b.setup.clone(), b.solid(world))).collect();
        let start = solids.len().checked_sub(1).filter(|_| self.starts_there);
        (solids, start)
    }

    /// The blocks go into the stamp `h` where one of `places` can have a block of its own by them. So copies that are all on the
    /// first block make no operation out of date. Where an earlier setup `cut` the part, its uncut shape does not say so (#9809).
    pub(crate) fn write(&self, world: &World, places: impl IntoIterator<Item = V>, cut: bool, h: &mut std::hash::DefaultHasher) {
        if self.is_empty() || places.into_iter().all(|v| if cut { near(v, [0.0; 3]) } else { self.one_block(v) }) {
            return;
        }
        h.write(b"blocks-behind-a-clip-9445");
        h.write_u8(u8::from(self.starts_there));
        for b in &self.blocks {
            h.write(b.setup.as_bytes());
            h.write(format!("{:?}", b.turn).as_bytes());
            if crate::operation::write_setup_stock(world, Some(&b.setup), h).is_none() {
                h.write_u8(0xfe);
            }
        }
    }
}

/// `v` is shorter than `size` along each axis, also when it is `stretch` times as long.
fn within(v: V, size: V, stretch: f64) -> bool {
    v.iter().zip(size).all(|(v, size)| v.abs() * stretch < size - SAME)
}

impl Block {
    fn of(world: &World, setup: String, into: &str) -> Self {
        let turn = crate::setup_relative::transform_between(world, &setup, into).ok();
        let size = turn.and_then(|t| turned_size(world, &setup, t));
        Self { setup, turn, size }
    }

    fn solid(&self, world: &World) -> Option<Vec<Triangle>> {
        let t = self.turn?;
        let to = |p| transform_point(p, t.pos, t.rot);
        let stock = crate::setup::stock_entity(world, Some(&self.setup))?;
        let facets = crate::model::world_facets(world, &stock)?;
        (!facets.is_empty()).then(|| facets.iter().map(|f| Triangle::new(to(f.a), to(f.b), to(f.c))).collect())
    }
}

/// The size of the box of `setup` after `turn`; none where it is no upright box there.
fn turned_size(world: &World, setup: &str, turn: Location) -> Option<V> {
    let b = crate::operation::upright_box(world, setup)?;
    let corners = crate::operation::corners_of(&b).map(|p| transform_point(p, turn.pos, turn.rot));
    let round = crate::setup_align::bounds(corners.into_iter())?;
    let size = |b: &crate::geometry::Aabb| [b.max.x - b.min.x, b.max.y - b.min.y, b.max.z - b.min.z];
    let (own, there) = (size(&b), size(&round));
    // A tilted box has a larger box round it.
    (there.iter().product::<f64>() <= own.iter().product::<f64>() * (1.0 + 1e-6)).then_some(there)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9402: the factor of a pitch in inches with four places. Only the step under the width changes a verdict, and only that asks for the word.
    #[test]
    fn a_shift_a_rounding_step_under_a_block_that_stands_is_another_block() {
        let of = |size| BehindClip { blocks: vec![Block { setup: "Setup1".into(), turn: None, size }], starts_there: true, stretch: 1.0 + 1e-4 };
        let clip = of(Some([100.0, 40.0, 30.0]));
        for (y, one, as_it_is) in [(0.0, true, true), (39.9, true, true), (1.5748 * 25.4, false, true), (40.0, false, false)] {
            for v in [[0.0, y, 0.0], [0.0, -y, 0.0]] {
                assert_eq!((clip.one_block(v), clip.one_block_as_it_is(v)), (one, as_it_is), "{v:?}");
                assert_eq!(clip.a_step_short(v), as_it_is && !one, "{v:?}");
            }
        }
        // No upright box: no proof but for the first place itself.
        let bar = of(None);
        assert!(bar.one_block([0.0; 3]) && !bar.a_step_short([0.0; 3]));
        assert!(!bar.one_block([0.0, 1.0, 0.0]) && bar.a_step_short([0.0, 1.0, 0.0]));
    }
}
