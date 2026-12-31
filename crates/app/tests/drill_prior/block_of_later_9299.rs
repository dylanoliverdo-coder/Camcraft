//! #9299: a block that only a later pattern folder shows. It stands from the start of the program, but it was read as air: a drill
//! before that folder went at rapid into it, and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use camcraft_app::commands::{EditOperationParams, EditPatternFolder, PatternEdit};

use super::*;

/// The job of the issue: the drill first, then the slot. The holes are at Y-32, and at Y-52 at copy 2. Copy 3 of the slot stands on a
/// block from Y-60 to Y-20, and nothing is cut when the drill runs.
fn past(setup: &'static str, slot: &'static [u32], drill: &'static [u32]) -> Between {
    Between { y: 0.0, beside: -32.0, apart: 20.001, later: true, ..Between::on(setup, slot, drill) }
}

/// The same with the drill in no folder, and its holes at `y`.
fn alone(setup: &'static str, slot: &'static [u32], y: f64) -> Between {
    Between { beside: y, alone: true, ..past(setup, slot, &[]) }
}

/// A Face over the first block, then the drill inside of the edge, then the slot.
fn inside(setup: &'static str, slot: &'static [u32]) -> Between {
    Between { faced: true, later: true, ..Between::on(setup, slot, &[1, 2]) }
}

fn is_hit(d: &Doc) -> bool {
    let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    path.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. }))
}

#[test]
fn a_hop_into_a_block_that_only_a_later_folder_shows_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("copies 1 and 2", past(setup, &[1, 3], &[1, 2])),
            ("only copy 1", past(setup, &[1, 3], &[1])),
            ("only copy 2", past(setup, &[1, 3], &[2])),
            ("in no folder", alone(setup, &[1, 3], -32.0)),
            ("in no folder, and copy 1 of the slot is off", alone(setup, &[3], -52.0)),
            // With the slot ahead this hop is in its cut, and posts. A later cut is not there yet.
            ("in the slot of copy 3", alone(setup, &[1, 3], -40.002)),
        ] {
            let (d, posted) = job.run();
            let why = posted.expect_err(what);
            assert!(why.contains("shank/holder") && why.contains("uncut stock") || why.contains("travels through stock"), "{setup}, {what}: {why}");
            // The drill was generated before the slot had a path, and that verdict stands.
            assert!(d.fresh("Drill1") && is_hit(&d), "{setup}, {what}");
        }
    }
}

/// Copy 2 of the drill is on the two blocks. The Face cut the first one only.
#[test]
fn a_copy_inside_the_edge_reads_the_block_of_a_later_folder() {
    for setup in ["Setup1", "Setup2"] {
        let why = inside(setup, &[1, 3]).run().1.expect_err(setup);
        assert!(why.contains("copy 2 of pattern folder") && why.contains("below the stock top Z 30.000"), "{setup}: {why}");
    }
}

#[test]
fn a_later_folder_on_the_first_block_changes_no_verdict() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("the same copies", past(setup, &[1, 2], &[1, 2])),
            ("only copy 1", past(setup, &[1], &[1, 2])),
            ("in no folder", alone(setup, &[1, 2], -32.0)),
        ] {
            let (d, posted) = job.run();
            posted.unwrap_or_else(|e| panic!("{setup}, {what}: {e}"));
            assert!(d.fresh("Drill1"), "{setup}, {what}");
        }
    }
}

/// An operation or a folder that is not in the program shows no block.
#[test]
fn a_later_slot_that_is_suppressed_shows_no_block() {
    for whole_folder in [false, true] {
        let mut d = past("Setup1", &[1, 3], &[1, 2]).run().0;
        assert!(is_hit(&d));
        let w = &d.world;
        if whole_folder {
            let key = folder_of_member(w, "Slot").expect("a folder").0;
            let edit = PatternEdit { suppressed: Some(true), ..Default::default() };
            d.history.execute(w, EditPatternFolder::new(w, &key, &edit).expect("suppress"));
        } else {
            d.history.execute(w, EditOperationParams::with_suppressed(w, "Slot", true).expect("suppress"));
        }
        assert!(!d.fresh("Drill1"), "a block less");
        d.generate("Drill1");
        assert!(!is_hit(&d), "whole folder: {whole_folder}");
        if whole_folder {
            d.generate("Slot");
        }
        posting::post_setup_unwritten(&d.world).unwrap_or_else(|e| panic!("whole folder: {whole_folder}: {e:?}"));
    }
}

/// The drill of the last job has a Face ahead, and a holder no wider than the drill.
#[test]
fn a_later_copy_that_is_switched_on_makes_the_drill_stale() {
    let faced = Between { y: 0.0, beside: 0.0, holder: 6.0, ..inside("Setup1", &[1]) };
    let faced = Between { drill: &[1], ..faced };
    for (what, job) in [("past the edge", past("Setup1", &[1, 2], &[1, 2])), ("in no folder", alone("Setup1", &[1, 2], -32.0)), ("behind a Face", faced)] {
        let (mut d, posted) = job.run();
        posted.unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(d.fresh("Drill1"), "{what}");
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{what}: a block more stands there");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{what}: the old path is held");
        switch_of(&mut d, "Slot", 3, false);
        assert!(d.fresh("Drill1"), "{what}: the block is gone again");
    }
}

/// The digest of the stock that the copies read has the block too, not only the stamp of the rapids.
#[test]
fn the_digest_of_the_program_ahead_has_the_block_of_a_later_copy() {
    let mut d = inside("Setup1", &[1]).run().0;
    let digest = |d: &Doc| camcraft_app::rest::prior_digest(&d.world, "Drill1", Some("Setup1")).expect("a Face is ahead");
    let before = digest(&d);
    switch_of(&mut d, "Slot", 2, true);
    assert_eq!(digest(&d), before, "copy 2 is on the first block");
    switch_of(&mut d, "Slot", 3, true);
    assert_ne!(digest(&d), before, "copy 3 has a block of its own");
}

/// A later folder on the plate of the operations ahead shows no block more, so it makes none of them out of date.
#[test]
fn a_later_folder_on_the_plate_leaves_the_program_ahead_fresh() {
    let mut d = Between { faced: true, ..Between::on("Setup1", &[1, 2], &[1, 2]) }.run().0;
    assert!(d.fresh("Face") && d.fresh("Slot") && d.fresh("Drill1"));
    switch_of(&mut d, "Drill1", 3, true);
    assert!(!d.fresh("Face") && !d.fresh("Slot"), "copy 3 of the drill has a block of its own");
}

/// A later folder with 1,600 copies, each one on the first block. It is more than the places that are read one by one. In Setup2 the
/// stock is a carried one that no operation cut, and the reader has the proof from its uncut shape. After a cut in Setup1 it does not
/// ask for the proof of so many places, and the hop is held (a limit in the decision file).
#[test]
fn many_later_copies_on_the_first_block_refuse_no_drill() {
    for setup in ["Setup1", "Setup2"] {
        let mut d = alone(setup, &[1], -32.0).run().0;
        assert!(!is_hit(&d));
        let mut small = super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, .. } = &mut small {
            (*a, *b) = (Point2::new(-45.0, 0.0), Point2::new(-20.0, 0.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Small", "Mill", SrcRef::Stock, small).expect("slot"));
        assert!(d.fresh("Drill1"), "an operation in no folder shows no place more");
        let many = |spacing2| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 40, spacing1: 1.0, dir2: [0.0, 1.0, 0.0], count2: 40, spacing2 };
        d.history.execute(w, CreatePatternFolder::new(w, &many(0.4), Default::default(), &["Small".to_owned()]).expect("folder"));
        d.generate("Drill1");
        assert!(d.fresh("Drill1") && !is_hit(&d), "each copy is on the first block");
        // The control: with 1,560 blocks of their own that is too much to read, and the hop is held.
        let w = &d.world;
        let key = folder_of_member(w, "Small").expect("a folder").0;
        d.history.execute(w, EditPatternFolder::new(w, &key, &PatternEdit { kind: Some(many(50.0)), ..Default::default() }).expect("spacing"));
        d.generate("Drill1");
        assert!(is_hit(&d), "too many blocks");
    }
}
