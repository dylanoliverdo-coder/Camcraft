//! The scoped salt of #9351: the laws read the stock that a tilted turn carries
//! between its columns too. A path made before can hold a first rapid or a
//! holder in that stock with a clean verdict, so it reads Stale once and cannot
//! post. Only an operation whose setup is entered through such a turn is
//! salted: back from its setup to the last new block. A quarter turn, a setup
//! with a new block and a program with one setup keep their stamps.
//!
//! The salt of #9670 has the same scope: that read now holds metal that is thinner than a
//! cell too, for example a post between four pockets. A path from before it can go
//! through such a post with a clean verdict.
//!
//! The salt of #9887, in the same scope: that read holds a skin at the side of the blank,
//! and a rib between two slots at each column, too.
//!
//! The salt of #10215, in the same scope: that skin and that rib are held too where their
//! two walls are not parallel.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9237
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry};

/// Whether the stock of `setup` came through a tilted turn.
fn applies(world: &World, setup: Option<&str>) -> bool {
    let names = crate::setup::names(world);
    let Some(setup) = crate::setup::effective(world, setup) else { return false };
    // A setup that is not in the document (#8206 refuses it) is entered through nothing.
    let Some(ahead) = names.iter().position(|n| *n == setup).and_then(|at| names.get(..=at)) else { return false };
    ahead
        .windows(2)
        .rev()
        .map(|w| entry(world, Some(&w[0]), Some(&w[1])))
        .take_while(|e| !matches!(e, Ok(Entry::NewBlock)))
        .any(|e| matches!(e, Ok(Entry::Carry(CarryTurn::Tilted(_)))))
}

/// Write the salts of #9351, #9670, #9887 and #10215 into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup) {
        h.write(b"tilted-carry-covering-read-9351");
        if !skip_thin_salt() {
            h.write(b"tilted-carry-thin-metal-9670");
        }
        if !skip_skin_salt() {
            h.write(b"tilted-carry-blank-skin-9887");
        }
        if !skip_slanted_salt() {
            h.write(b"tilted-carry-slanted-skin-10215");
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9351): digest as a document saved before the salt did.
    static SKIP_9351: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9670 alone.
    static SKIP_9670: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9887 alone.
    static SKIP_9887: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #10215 alone.
    static SKIP_10215: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_slanted_salt() -> bool {
    SKIP_10215.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_slanted_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_skin_salt() -> bool {
    SKIP_9887.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_skin_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_thin_salt() -> bool {
    SKIP_9670.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_thin_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9351.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, AlignPartToSetup, CreateSetup, History, SetSetupStockSource, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;

    const TOOL: &str = "EM-1000-4FL";

    /// Setup2 stands `deg` about X on Setup1 and takes `source`.
    fn two_setups(deg: f64, source: StockSource) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = crate::geometry::cube(crate::geometry::Point3::ZERO, crate::geometry::Point3::new(20.0, 20.0, 50.0));
        h.execute(&world, crate::commands::ImportModel::from_mesh("part", part));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 }, Location::default()).expect("stock"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [deg, 0.0, 0.0]).expect("turn"));
        if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
        }
        world
    }

    fn stale(deg: f64, source: StockSource, setup: &str) -> bool {
        let world = two_setups(deg, source);
        let digest = |before: bool| {
            SKIP_9351.set(before);
            let p = seed_params(OpType::Face.ordinal());
            let s = current_stamp(&world, TOOL, &SrcRef::Stock, &p, "F", Some(setup)).expect("digest").0;
            SKIP_9351.set(false);
            s
        };
        digest(true) != digest(false)
    }

    #[test]
    fn only_a_stock_through_a_tilted_turn_reads_stale_once() {
        assert!(stale(30.0, StockSource::FromPrevious, "Setup2"), "the stock is carried through 30 degrees");
        assert!(!stale(30.0, StockSource::FromPrevious, "Setup1"), "Setup1 stands before the turn");
        assert!(!stale(90.0, StockSource::FromPrevious, "Setup2"), "a quarter turn is read as before");
        assert!(!stale(30.0, StockSource::Own, "Setup2"), "a new block is carried through nothing");
    }

    /// The salt of #9670 alone: a path from before it is out of date, and it does not post
    /// until it is generated again.
    #[test]
    fn a_path_stored_before_the_thin_metal_repair_does_not_post() {
        stored_before(&SKIP_9670);
    }

    /// The salt of #9887 alone: the same.
    #[test]
    fn a_path_stored_before_the_blank_skin_repair_does_not_post() {
        stored_before(&SKIP_9887);
    }

    /// The salt of #10215 alone: the same.
    #[test]
    fn a_path_stored_before_the_slanted_skin_repair_does_not_post() {
        stored_before(&SKIP_10215);
    }

    fn stored_before(seam: &'static std::thread::LocalKey<std::cell::Cell<bool>>) {
        use crate::commands::{ActivateSetup, CreateOperation, GenerateOperation};
        use crate::operation::{Height, OpParams, OpStatus, status_of};
        let world = two_setups(30.0, StockSource::FromPrevious);
        let mut h = History::default();
        // About Z: the stock keeps its top.
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 30.0]).expect("turn"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        assert!(applies(&world, Some("Setup2")), "a tilted turn");
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { clearance_z, cut_z, top_z, .. } = &mut p else { panic!("a face") };
        (*clearance_z, *cut_z, *top_z) = (Height::fixed(75.0), Height::fixed(59.0), Some(Height::fixed(60.0)));
        h.execute(&world, CreateOperation::new(&world, "F", TOOL, SrcRef::Stock, p).expect("face"));
        let status = || status_of(&world, &crate::model::find_by_name(&world, "F").expect("op"));
        seam.set(true);
        h.execute(&world, GenerateOperation::new(&world, "F").expect("old path"));
        let (before, posts) = (status(), crate::posting::post_setup_unwritten(&world).err());
        seam.set(false);
        assert!(before == OpStatus::Ok && posts.is_none(), "the old path posted in the old version: {posts:?}");
        assert!(status() == OpStatus::Stale);
        let why = format!("{:?}", crate::posting::post_setup_unwritten(&world).expect_err("refused"));
        assert!(why.contains("regenerate before posting"), "{why}");
        h.execute(&world, GenerateOperation::new(&world, "F").expect("new path"));
        assert!(status() == OpStatus::Ok && crate::posting::post_setup_unwritten(&world).is_ok());
    }

    /// An opened project can name a setup that it does not hold (#8206).
    #[test]
    fn a_setup_that_is_not_in_the_document_is_no_panic() {
        assert!(!applies(&two_setups(30.0, StockSource::FromPrevious), Some("Gone")), "with other setups");
        let bare = crate::world::new_world();
        assert!(!applies(&bare, Some("Gone")), "with no setup at all");
    }
}
