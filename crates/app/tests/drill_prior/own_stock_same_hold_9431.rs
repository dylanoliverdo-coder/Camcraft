//! #9431: a setup in the same hold has a stock of its own by default. The part does not move there, so a block that its pattern folder
//! shows is on the table all the time. It was read as air by the other setups, and a drill went at rapid into it.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

#[path = "own_size_same_hold_9445.rs"]
mod own_size_same_hold;

/// How Setup3 gets its stock. Its hold is the one of Setup1.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    /// Nothing is picked, as in a new setup: it is its own stock.
    NotPicked,
    /// The user picked its own stock.
    Own,
    FromPrevious,
}

const EACH: [Source; 3] = [Source::NotPicked, Source::Own, Source::FromPrevious];

/// Setup3 after Setup2, with no operation.
fn with_setup3(source: Source) -> Doc {
    let mut d = Doc::new(30.0, None);
    drill_tool(&mut d);
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    assert_eq!((stored(w, "Setup3"), effective(w, "Setup3")), (None, Some(StockSource::Own)), "the default in the same hold");
    let picks: &[StockSource] = match source {
        Source::NotPicked => &[],
        // A source that is in use cannot be picked again.
        Source::Own => &[StockSource::FromPrevious, StockSource::Own],
        Source::FromPrevious => &[StockSource::FromPrevious],
    };
    for pick in picks {
        d.history.execute(w, SetSetupStockSource::new(w, "Setup3", *pick).expect("stock"));
    }
    assert_eq!(stored(w, "Setup3").is_some(), source != Source::NotPicked);
    d
}

/// "Drill1" in the setup `drill`, and "Slot2" with its folder in the setup `slot`.
fn job(source: Source, drill: &str, slot: &str, on: &'static [u32]) -> Doc {
    let mut d = with_setup3(source);
    let hole = |d: &mut Doc| {
        d.activate(drill);
        drill_at(d, JOB.y);
    };
    let folder = |d: &mut Doc| Later { on, ..JOB }.slot_in(d, slot);
    if drill < slot {
        hole(&mut d);
        folder(&mut d);
    } else {
        folder(&mut d);
        hole(&mut d);
    }
    // In the order of the program.
    let ops = if drill < slot { ["Drill1", "Slot2"] } else { ["Slot2", "Drill1"] };
    ops.into_iter().for_each(|name| d.generate(name));
    d
}

/// For each way to get the stock: is the hop a hit, and what does the post say?
fn read(drill: &str, slot: &str) -> Vec<(Source, bool, &'static str)> {
    let row = |source| {
        let d = job(source, drill, slot, &[1, 3]);
        assert!(d.fresh("Drill1") && d.fresh("Slot2"), "{source:?}");
        let said = match post(&d) {
            Ok(()) => "posts",
            Err(why) if why.contains("Drill1") && (why.contains("shank/holder") || why.contains("travels through stock")) => "held",
            Err(_) => "refused for another reason",
        };
        (source, is_hit(&d), said)
    };
    EACH.into_iter().map(row).collect()
}

/// The job of the issue.
#[test]
fn a_block_that_a_later_setup_in_the_same_hold_shows_is_held() {
    assert_eq!(read("Setup1", "Setup3"), EACH.map(|source| (source, true, "held")));
}

/// The other way round: the folder is in Setup1, and the drill comes in Setup3.
#[test]
fn a_block_that_an_earlier_setup_in_the_same_hold_shows_is_held() {
    assert_eq!(read("Setup3", "Setup1"), EACH.map(|source| (source, true, "held")));
}

/// Copies 1 and 2 are on the first block: no verdict, and no operation is out of date.
#[test]
fn copies_on_the_first_block_change_no_verdict_in_the_same_hold() {
    for source in [Source::NotPicked, Source::Own] {
        for (drill, slot) in [("Setup1", "Setup3"), ("Setup3", "Setup1")] {
            let mut d = job(source, drill, slot, &[1]);
            assert!(!is_hit(&d), "{source:?}, {drill}: only copy 1");
            post(&d).unwrap_or_else(|e| panic!("{source:?}, {drill}: {e}"));
            switch_of(&mut d, "Slot2", 2, true);
            assert!(d.fresh("Drill1"), "{source:?}, {drill}: copy 2 is on the first block");
            switch_of(&mut d, "Slot2", 3, true);
            assert!(!d.fresh("Drill1"), "{source:?}, {drill}: copy 3 has a block of its own");
            assert!(post(&d).is_err(), "{source:?}, {drill}: the old path is held");
        }
    }
}

/// Setup2 is turned over onto a new block. The stock of Setup1 is gone there, so no block is shown through it.
#[test]
fn a_new_block_on_the_way_ends_the_stock() {
    for (drill, slot) in [("Setup1", "Setup3"), ("Setup3", "Setup1")] {
        let mut d = Doc::new(30.0, None);
        drill_tool(&mut d);
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [180.0, 0.0, 0.0]).expect("over"));
        if effective(w, "Setup2") != Some(StockSource::Own) {
            d.history.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::Own).expect("own stock"));
        }
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [0.0; 3]).expect("back"));
        if effective(w, "Setup3") != Some(StockSource::Own) {
            d.history.execute(w, SetSetupStockSource::new(w, "Setup3", StockSource::Own).expect("own stock"));
        }
        JOB.slot_in(&mut d, slot);
        d.activate(drill);
        drill_at(&mut d, JOB.y);
        d.generate("Drill1");
        assert!(!is_hit(&d), "{drill}");
    }
}

/// Setup2 is a quarter turn about Z and takes the stock of Setup1. Setup3 is in the hold of Setup2 with its own stock. The folder of
/// Setup1 goes along Y-, which is X+ in Setup3, and the drill hops along Y beside the block at X32 there. With an operation in Setup2
/// the stock of the drill starts at the clip, and the folder is before it. With none the sim goes from Setup1 to Setup3 in one turn.
#[test]
fn a_block_of_an_earlier_setup_is_read_through_the_turn() {
    let sides = [([0.0, -1.0, 0.0], true), ([0.0, 1.0, 0.0], false)];
    for ((dir, hit), between) in sides.into_iter().flat_map(|side| [(side, true), (side, false)]) {
        let mut d = Doc::new(30.0, None);
        drill_tool(&mut d);
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        assert_eq!((effective(w, "Setup2"), effective(w, "Setup3")), (Some(StockSource::FromPrevious), Some(StockSource::Own)));
        Later { dir, ..JOB }.slot_in(&mut d, "Setup1");
        d.generate("Slot2");
        if between {
            d.activate("Setup2");
            let w = &d.world;
            let hole = CreateOperation::new(w, "Drill2", "Drill", SrcRef::Entity("part".into()), drill(0.0, 30.0, 3.0));
            d.history.execute(w, hole.expect("drill"));
            d.generate("Drill2");
        }
        d.activate("Setup3");
        let mut holes = drill(0.0, 12.0, 3.0);
        if let OpParams::Drill { top_z, holes, .. } = &mut holes {
            *top_z = Height::fixed(12.0);
            holes.iter_mut().zip([-30.0, 30.0]).for_each(|(hole, y)| hole.xy = Point2::new(-JOB.y, y));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), holes).expect("drill"));
        d.generate("Drill1");
        assert_eq!(is_hit(&d), hit, "{dir:?}, an operation in Setup2: {between}");
    }
}

/// A different machine has a table of its own, so nothing of the other setup stands on it.
#[test]
fn a_setup_on_a_different_machine_shows_no_block() {
    for (drill, slot) in [("Setup1", "Setup3"), ("Setup3", "Setup1")] {
        let mut d = with_setup3(Source::NotPicked);
        let w = &d.world;
        let other = camcraft_app::machine::Machine { model: "Other".into(), kind: Some("mill".into()), ..Default::default() };
        let mount = camcraft_app::commands::SetSetupMachine::new(w, "Setup3", Some(("other.mch".into(), Some(other))));
        d.history.execute(w, mount.expect("machine"));
        JOB.slot_in(&mut d, slot);
        d.activate(drill);
        drill_at(&mut d, JOB.y);
        d.generate("Drill1");
        assert!(!is_hit(&d), "{drill}");
    }
}
