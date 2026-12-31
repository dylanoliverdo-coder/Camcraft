//! #9377 with #9356: the first traverse over a block that only a pattern folder of a later setup shows.
//! Provenance: our own synthetic fixtures, specced from the jobs of the two issues.
//!
//! Gate map (#9377): covers app::operation (blocks_beside), app::rest (others).

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::setup_stock::{StockSource, effective, effective_stock_aabb};

use super::*;

/// "Later" in the setup `last`: a slot along X of 20 mm, 4 deep, in a folder of its own with 3 copies. The copies 2 and 3 are off.
fn slot_later(d: &mut Doc, last: &str, from: StockSource, turn: f64, dir: [f64; 3]) {
    let w = &d.world;
    if last == "Setup3" {
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    }
    match AlignPartToSetup::angles(w, last, [turn, 0.0, 0.0]) {
        Ok(command) => {
            d.history.execute(w, command);
        }
        // The setup holds the part that way from the start.
        Err(e) => assert_eq!(turn, 0.0, "{e:?}"),
    }
    // The first setup always has its own stock, and no command sets it.
    if last != "Setup1" && effective(w, last) != Some(from) {
        d.history.execute(w, SetSetupStockSource::new(w, last, from).expect("stock"));
    }
    d.activate(last);
    let b = effective_stock_aabb(&d.world, Some(last)).expect("the block");
    let (y, top) = (0.5 * (b.min.y + b.max.y), b.max.z);
    let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-45.0, y), Point2::new(45.0, y), 20.0);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - 4.0));
    }
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, "Later", "Mill", SrcRef::Stock, slot).expect("slot"));
    let kind = PatternKind::Linear { dir, count: 3, spacing: 20.001 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Later".to_owned()]).expect("folder"));
    [2, 3].into_iter().for_each(|n| switch_of(d, "Later", n, false));
}

/// The disc is in Setup1, with the tool along Y-. The later setup is as the first one, or turned over about X.
#[test]
fn a_block_of_a_later_setup_that_carries_the_stock_on_is_read() {
    for (last, turn, dir) in [("Setup2", 0.0, -1.0), ("Setup2", 180.0, 1.0), ("Setup3", 0.0, -1.0)] {
        let what = format!("{last}, turned {turn}");
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        tilted_disc(&mut d, 30.0);
        slot_later(&mut d, last, StockSource::FromPrevious, turn, [0.0, dir, 0.0]);
        d.generate("Disc");
        assert_eq!(verdict(&d, "Disc").0, None, "{what}: one block");
        switch_of(&mut d, "Later", 3, true);
        assert!(!d.fresh("Disc"), "{what}: a block more");
        assert_eq!(live(&d, "Disc").map(|z| (z * 1e3).round() / 1e3), Some(60.002), "{what}: the old path");
        ["Disc", "Later"].into_iter().for_each(|op| d.generate(op));
        held(&what, &d, "Disc", 60.002);
    }
}

/// #9431: a setup with its own stock in the same hold moves nothing. Its folder shows a block to the setup before it, and a folder of
/// the setup before shows one to it.
#[test]
fn a_block_of_a_setup_with_its_own_stock_in_the_same_hold_is_read() {
    for (reader, folder) in [("Setup1", "Setup2"), ("Setup2", "Setup1")] {
        let what = format!("read in {reader}, shown in {folder}");
        let mut d = Doc::new(30.0, None);
        if effective(&d.world, "Setup2") != Some(StockSource::Own) {
            let w = &d.world;
            d.history.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::Own).expect("own stock"));
        }
        d.activate(reader);
        tilted_disc(&mut d, 30.0);
        slot_later(&mut d, folder, StockSource::Own, 0.0, [0.0, -1.0, 0.0]);
        d.generate("Disc");
        assert_eq!(verdict(&d, "Disc").0, None, "{what}: one block");
        switch_of(&mut d, "Later", 3, true);
        assert!(!d.fresh("Disc"), "{what}: a block more");
        ["Disc", "Later"].into_iter().for_each(|op| d.generate(op));
        held(&what, &d, "Disc", 60.002);
    }
}

/// The setup is turned over onto a block of its own, so its copies show nothing of the stock of Setup1.
#[test]
fn a_new_block_of_a_later_setup_in_a_different_hold_is_not_read() {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    tilted_disc(&mut d, 30.0);
    slot_later(&mut d, "Setup2", StockSource::Own, 180.0, [0.0, 1.0, 0.0]);
    switch_of(&mut d, "Later", 3, true);
    d.generate("Disc");
    assert_eq!(verdict(&d, "Disc").0, None);
}

/// The reader is in Setup2, which is turned a quarter about X. The copies of Setup3 go along Y- of Setup1: that is up in Setup2.
#[test]
fn an_operation_of_the_second_setup_reads_the_block_of_the_third() {
    let (mut d, top) = job(false, -90.0, 10.0, false);
    slot_later(&mut d, "Setup3", StockSource::FromPrevious, 0.0, [0.0, -1.0, 0.0]);
    d.generate("Drill1");
    assert_eq!(verdict(&d, "Drill1").0, None, "one block");
    switch_of(&mut d, "Later", 3, true);
    // The block is new to the slot of Setup1 too.
    ["Slot", "Drill1", "Later"].into_iter().for_each(|op| d.generate(op));
    held("the block of Setup3", &d, "Drill1", top + 40.002);
}

/// Setup1 cuts the part, and Setup2 has its own stock in the same hold. The cut goes down to Z10 only, so the part that
/// is left goes over copy 2, which shows no second one. It does where Setup2 declares a stock that does not reach it.
#[test]
fn a_cut_before_an_own_stock_in_the_same_hold_leaves_one_plate() {
    for (cut, wide, want) in [(false, 40.0, None), (true, 40.0, None), (true, 19.0, Some(40.001))] {
        let what = format!("a cut in Setup1: {cut}, own stock {wide} wide");
        let mut d = Doc::new(30.0, None);
        if cut {
            d.activate("Setup1");
            d.add("Trim", "Mill", SrcRef::Stock, super::super::super::super::super::super::declared_over_9073::channel());
        }
        if effective(&d.world, "Setup2") != Some(StockSource::Own) {
            let w = &d.world;
            d.history.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::Own).expect("own stock"));
        }
        d.activate("Setup2");
        d.declare(StockShape::Box { dx: 100.0, dy: wide, dz: 30.0 });
        tilted_disc(&mut d, 30.0);
        slot_later(&mut d, "Setup2", StockSource::Own, 0.0, [0.0, -1.0, 0.0]);
        d.generate("Disc");
        assert_eq!(verdict(&d, "Disc").0, None, "{what}: one copy");
        switch_of(&mut d, "Later", 2, true);
        let read = |z: Option<f64>| z.map(|z| (z * 1e3).round() / 1e3);
        assert_eq!(read(live(&d, "Disc")), want, "{what}: the old path");
        ["Disc", "Later"].into_iter().for_each(|op| d.generate(op));
        match want {
            Some(top) => held(&what, &d, "Disc", top),
            None => assert_eq!(verdict(&d, "Disc").0, None, "{what}"),
        }
    }
}
