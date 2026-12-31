//! The scoped salt of #9075: the rest grid of a setup that carries stock
//! from an earlier one reads a column the program cut through as air
//! (`Held::into_tops` gives the Carried arm `Body::display`, the judged
//! reading). A cache made before #9075 can hold the old false refusal - a
//! holder standing in the air of a turned-over opening judged as uncut
//! stock - so every operation whose reading this moves reads `Stale` once
//! and cannot post before regeneration. The reach is exactly that reading:
//! `display` differs from the raw tops only when the floor is judged, and
//! a floor is judged by a turning turn (`floor_judged || turn.flips()`,
//! carry.rs). So the salt reads the turns that the stock really takes, not
//! the turns between neighbour setups: the block of the setup - back to the
//! last new block, crossing the carries and the same-hold clips that hand
//! the block and its judged floor across - and salts when the composed turn
//! of any two setups of the block flips. The stock passes a setup that
//! states no stock of its own in one carry (`stock_sim_route::carries_past`,
//! #8770), so the flipping turn can stand between two setups that are no
//! neighbours; the rule can salt too much (a false Stale, one re-read),
//! never too little. A same-hold own-stock clip behind such a turn keeps the
//! judged floor and is salted; an unturned or Z-rotated carried setup, a
//! side-on carried setup (the re-read clears the judged floor, and a
//! side-on turn never flips), and a new block after a turn keep their stamps
//! on their own turns; a flipping pair that runs to them from an earlier
//! setup of their block salts them too (over-salt, the sanctioned direction).
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! `stamp_9351` pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry};

#[cfg(test)]
thread_local!(static BEFORE_9075: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn law_before_9075() -> bool {
    #[cfg(test)]
    let before = BEFORE_9075.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// Whether the stock of `setup` reads through a judged floor: the composed
/// turn of some two setups of its block flips - the turn that judges the
/// floor, so `Body::display` then differs from the raw tops (#9075's
/// reading). The block runs back to the last new block, crossing the
/// carries and the same-hold clips that hand the block across; the stock
/// passes a setup that states no stock of its own in one carry (#8770), so
/// the turns are read between any two setups of the block, not between two
/// neighbours. The rule can salt too much, never too little.
fn applies(world: &World, setup: Option<&str>) -> bool {
    let names = crate::setup::names(world);
    let Some(setup) = crate::setup::effective(world, setup) else { return false };
    // A setup that is not in the document (#8206 refuses it) is entered through nothing.
    let Some(at) = names.iter().position(|n| *n == setup) else { return false };
    // The block of the setup: back to the step after the last new block.
    let start = (0..at)
        .rev()
        .find(|&i| matches!(entry(world, Some(&names[i]), Some(&names[i + 1])), Ok(Entry::NewBlock)))
        .map_or(0, |i| i + 1);
    // The composed turn of any two setups of the block: a flipping lattice
    // turn judges the floor (`floor_judged || turn.flips()`, carry.rs).
    (start..=at).any(|i| {
        (i + 1..=at).any(|j| matches!(entry(world, Some(&names[i]), Some(&names[j])), Ok(Entry::Carry(CarryTurn::Lattice(t))) if t.flips()))
    })
}

/// Write the #9075 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if law_before_9075() {
        return;
    }
    if applies(world, setup) {
        h.write(b"turned-over-opening-reads-air-9075");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
    use crate::geometry::{cube, Point3};
    use crate::operation::{Height, OpParams, SrcRef, current_stamp};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;
    use crate::tools::catalog;

    fn at(x: f64, y: f64, z: f64) -> Location {
        Location { pos: Point3::new(x, y, z), ..Default::default() }
    }

    /// Setup1 with its own box stock, Setup2 carrying it aligned to `turn`,
    /// and a Face of Setup1's shape to digest for either setup.
    fn world_turned(turn: [f64; 3]) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s1"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        // The part is the block's own box, so a turn about its centre keeps
        // the block at Z 0 to 10.
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(10.0, -10.0, 0.0), Point3::new(70.0, 50.0, 10.0))));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", turn).expect("turn"));
        // No stock pick here: the turn already makes Setup2 read what Setup1
        // leaves behind - a setup whose hold differs from its predecessor's
        // carries implicitly - and an explicit pick of the source a setup
        // already uses is refused (#320 change law).
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("act2"));
        world
    }

    /// Setup1 with its own box stock, Setup2 side-on and empty (it states no
    /// stock of its own), and Setup3 carrying Setup1's stock at `turn`: the
    /// stock passes Setup2 in one carry (`stock_sim_route::carries_past`,
    /// #8770).
    fn world_side_on_empty(turn: [f64; 3]) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s1"));
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(10.0, -10.0, 0.0), Point3::new(70.0, 50.0, 10.0))));
        // Setup2 turns the part on its side and states no stock of its own.
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("side-on"));
        // Setup3 as created takes Setup2's stored alignment, then turns to a
        // hold that differs from its predecessor's: it carries implicitly.
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", turn).expect("turn"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("act3"));
        world
    }

    /// Setup2 carrying Setup1 without a turn: the floor stays unjudged.
    fn world() -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s1"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("act2"));
        world
    }

    fn face() -> OpParams {
        OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::fixed(35.0), cut_z: Height::fixed(9.0), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        }
    }

    fn now_and_before(world: &World, setup: Option<&str>) -> (u64, u64) {
        let read = || current_stamp(world, "EM-0400-2FL", &SrcRef::Stock, &face(), "Op1", setup).expect("digest").0;
        let now = read();
        BEFORE_9075.with(|c| c.set(true));
        let before = read();
        BEFORE_9075.with(|c| c.set(false));
        (now, before)
    }

    /// A setup entered through a flipping carry reads the turned-over
    /// opening as air now, so its operations read Stale once (#9075).
    #[test]
    fn the_9075_salt_moves_the_stamp_of_a_carried_setup_only() {
        let world = world_turned([180.0, 0.0, 0.0]);
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_ne!(now, before, "an operation of a setup entered through a turn reads Stale once");
        let (now, before) = now_and_before(&world, Some("Setup1"));
        assert_eq!(now, before, "an operation of the first setup keeps its stamp");
    }

    /// #8184170493: an operation with no turned stock keeps its stamp. An
    /// unturned or Z-rotated carry leaves the floor unjudged, so `display`
    /// returns the raw tops and nothing this fix moves changes for it.
    #[test]
    fn an_unturned_carried_setup_keeps_its_stamp() {
        let world = world();
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_eq!(now, before, "an unturned carried setup keeps its stamp");
        let world = world_turned([0.0, 0.0, 180.0]);
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_eq!(now, before, "a Z-rotated carried setup keeps its stamp");
    }

    /// The side-on re-read clears the judged floor (carry_side): the raw
    /// tops stand and the stamp does not move (#8187482273).
    #[test]
    fn a_side_on_carried_setup_keeps_its_stamp() {
        let world = world_turned([90.0, 0.0, 0.0]);
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_eq!(now, before, "a side-on carried setup keeps its stamp");
    }

    /// #3704: a same-hold own-stock setup is entered through an `Entry::Clip`
    /// - it carries no `FromPrevious` stock of its own, yet the clip hands
    ///   the judged floor across, so its reading changes and it reads Stale
    ///   once like any salted operation.
    #[test]
    fn a_same_hold_own_stock_setup_behind_a_turn_moves_the_stamp() {
        let world = world_turned([180.0, 0.0, 0.0]);
        let mut h = History::default();
        // Setup3 as created takes Setup2's stored alignment: it holds the
        // part the same way, so it is entered through a clip, and a setup
        // of the same hold reads Own stock implicitly - a pick of the
        // source it already uses, or a re-align to the hold it already
        // holds, would both be refused (#320).
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("act3"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s3"));
        let (now, before) = now_and_before(&world, Some("Setup3"));
        assert_ne!(now, before, "a clip behind a turn reads Stale once");
    }

    /// A new block hands nothing across: its own stock reads its own raw
    /// tops, judged or not, so the stamp stands (#8187482273).
    #[test]
    fn a_new_block_after_a_turn_keeps_its_stamp() {
        let world = world_turned([180.0, 0.0, 0.0]);
        let mut h = History::default();
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        // No datum setup: Setup3 as created holds the part as modelled - no
        // stored turn of its own - so it holds the part another way than
        // Setup2 (a new block), and an all-zero align would be refused
        // ("already holds the part that way").
        h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("own"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("act3"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s3"));
        let (now, before) = now_and_before(&world, Some("Setup3"));
        assert_eq!(now, before, "a new block after a turn keeps its stamp");
    }

    /// The composed turn across an empty side-on setup judges the floor: the
    /// setup behind it reads Stale once, and the side-on setup itself keeps
    /// its stamp (the re-read clears the judged floor, and a side-on turn
    /// never flips).
    #[test]
    fn an_empty_side_on_setup_does_not_hide_the_turn_across_it() {
        let world = world_side_on_empty([180.0, 0.0, 0.0]);
        let (now, before) = now_and_before(&world, Some("Setup3"));
        assert_ne!(now, before, "the composed turn of Setup1 and Setup3 judges the floor");
        let (now, before) = now_and_before(&world, Some("Setup2"));
        assert_eq!(now, before, "the side-on setup itself keeps its stamp");
    }

    /// A same-hold own-stock setup behind the empty side-on setup and the
    /// composed flip: the clip hands the judged floor across, so it reads
    /// Stale once too.
    #[test]
    fn an_empty_side_on_setup_does_not_hide_the_turn_from_a_clip_behind_it() {
        let world = world_side_on_empty([180.0, 0.0, 0.0]);
        let mut h = History::default();
        // Setup4 as created takes Setup3's stored alignment: it holds the
        // part the same way, so it is entered through a clip, and a setup of
        // the same hold reads Own stock implicitly.
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup3")).expect("Setup4"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup4")).expect("act4"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("s4"));
        let (now, before) = now_and_before(&world, Some("Setup4"));
        assert_ne!(now, before, "a clip behind the composed flip reads Stale once");
    }

    /// #8206 refuses a setup that is not in the document, so no stamp of it
    /// exists to keep; the salt reaches the refused name through nothing
    /// either: it writes no byte of its own for it.
    #[test]
    fn a_setup_outside_the_document_reads_no_salt() {
        let world = world_turned([180.0, 0.0, 0.0]);
        let mut salted = std::hash::DefaultHasher::new();
        write(&world, Some("Setup9"), &mut salted);
        let bare = std::hash::DefaultHasher::new();
        assert_eq!(salted.finish(), bare.finish(), "the salt writes nothing for a setup that is not in the document");
    }

    #[test]
    fn a_document_without_setups_keeps_its_stamps() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, at(40.0, 20.0, 0.0)).expect("stock"));
        let (now, before) = now_and_before(&world, None);
        assert_eq!(now, before, "the implicit-setup law: bit-for-bit the old stamp");
    }
}
