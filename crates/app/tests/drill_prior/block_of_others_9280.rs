//! #9280: a hop past the edge of the first block, into a block that only a copy of another folder ahead shows. The holder law knew the
//! blocks of the own copies only, so the drill went at rapid into it and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

#[path = "traverse_over_others_9377.rs"]
mod traverse_over_others;

/// The holes are at Y-32, 9 mm clear of the first block, and at Y-52 at copy 2. Copy 3 of the slot stands on a block that reaches from
/// Y-60 to Y-20 and is cut from Y-50 to Y-30 only. The holder is 14 mm wide: it meets that block at each of the two places.
fn past(setup: &'static str, slot: &'static [u32], drill: &'static [u32]) -> Between {
    Between { y: 0.0, beside: -32.0, apart: 20.001, ..Between::on(setup, slot, drill) }
}

/// The same with the drill in no folder, and its holes at `y`.
fn alone(setup: &'static str, slot: &'static [u32], y: f64) -> Between {
    Between { beside: y, alone: true, ..past(setup, slot, &[]) }
}

/// The hop, or the rapid down to it: the holder is in the block on the two of them.
fn names_a_hit(why: &str) -> bool {
    why.contains("shank/holder") && why.contains("uncut stock") || why.contains("travels through stock")
}

#[test]
fn a_hop_into_a_block_that_only_another_folder_shows_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("copies 1 and 2", past(setup, &[1, 3], &[1, 2])),
            ("only copy 2", past(setup, &[1, 3], &[2])),
            ("all copies", past(setup, &[1, 3], &[1, 2, 3])),
            ("only copy 1", past(setup, &[1, 3], &[1])),
            ("in no folder", alone(setup, &[1, 3], -32.0)),
            ("in no folder, at the place of copy 2", alone(setup, &[1, 3], -52.0)),
            ("in no folder, and copy 1 of the slot is off", alone(setup, &[3], -52.0)),
            ("in no folder, the cutter alone", Between { holder: 6.0, ..alone(setup, &[1, 3], -25.0) }),
        ] {
            let why = job.run().1.expect_err(what);
            assert!(names_a_hit(&why), "{setup}, {what}: {why}");
        }
    }
}

#[test]
fn a_hop_that_is_clear_of_the_block_of_another_folder_posts() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("no copy shows a second block", past(setup, &[1], &[1, 2])),
            ("the holder hops over the block", Between { hop: 31.0, ..past(setup, &[1, 3], &[1, 2]) }),
            ("copy 2 hops in the 20 mm of air between the blocks", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[1, 2]) }),
            ("only copy 2, in the same air", Between { y: 0.0, apart: 30.0, ..Between::on(setup, &[1, 3], &[2]) }),
            ("in no folder, in the same air", Between { apart: 30.0, ..alone(setup, &[1, 3], -30.0) }),
            ("in no folder, and each copy is on the first block", alone(setup, &[1, 2], -32.0)),
            ("in no folder, in the slot of copy 3", alone(setup, &[1, 3], -40.002)),
        ] {
            job.run().1.unwrap_or_else(|e| panic!("{setup}, {what}: {e}"));
        }
    }
}

/// Four copies of the slot, and holes at Y-31. The block of copy 3 stands there from Y-30 to Y-20. A block of copy 4 would overlap it,
/// so only one of the two is there, and nothing says which one. A place further away must not hide the nearer one.
#[test]
fn a_place_further_away_does_not_hide_a_block() {
    for (setup, dir) in [("Setup1", -1.0), ("Setup1", 1.0), ("Setup2", -1.0), ("Setup2", 1.0)] {
        let four = |slot: &'static [u32], drill: &'static [u32], beside: f64| {
            let alone = drill.is_empty();
            Between { count: 4, dir, beside: beside * -dir, alone, ..past(setup, slot, drill) }
        };
        for (what, job) in [
            ("copies 1, 3 and 4 of the slot", four(&[1, 3, 4], &[], -31.0)),
            ("all copies of the slot", four(&[1, 2, 3, 4], &[], -31.0)),
            ("copies 1, 3 and 4 of the slot, the drill in a folder", four(&[1, 3, 4], &[1], -31.0)),
            ("the own copy 4 is the one further away", four(&[1, 3], &[1, 4], -31.0)),
        ] {
            let why = job.run().1.expect_err(what);
            assert!(names_a_hit(&why), "{setup}, {dir}, {what}: {why}");
        }
        for (what, job) in [
            ("in the slot of copy 3", four(&[1, 2, 3, 4], &[], -40.002)),
            ("each copy in its own slot", four(&[1, 2, 3, 4], &[1, 2, 3, 4], 0.0)),
        ] {
            job.run().1.unwrap_or_else(|e| panic!("{setup}, {dir}, {what}: {e}"));
        }
    }
}

/// Copies 1 and 3 of the drill hop 13 mm past the edge of the first block and at Y-47. There the block under copy 2 of the slot
/// stands, and the slot is beside the hole. The two own places are in air.
#[test]
fn a_copy_that_hops_in_the_block_under_a_copy_of_the_slot_is_held() {
    let job = |setup, slot| Between { y: 10.0, beside: 23.0, apart: 40.0, ..Between::on(setup, slot, &[1, 3]) };
    for setup in ["Setup1", "Setup2"] {
        for holder in [6.0, 14.0] {
            for slot in [&[1, 2, 3][..], &[1, 2]] {
                let why = Between { holder, ..job(setup, slot) }.run().1.expect_err("18 mm under the top");
                assert!(names_a_hit(&why), "{setup}, {holder}, {slot:?}: {why}");
            }
        }
    }
}

/// Three jobs of the random search of #9281, with their own numbers. In each one a copy of the drill goes down at rapid beside what the
/// slot cuts, in a block that only a copy of the slot shows: the cutter 18 mm deep in "r330", the holder 6 mm in the two others.
/// With copy 1 of the slot alone that block is not there, and the job posts.
#[test]
fn the_three_jobs_of_the_search_are_held() {
    for setup in ["Setup1", "Setup2"] {
        let on = |slot, drill| Between::on(setup, slot, drill);
        for (what, job) in [
            ("r330", Between { y: 0.0, wide: 16.0, beside: 33.0, apart: 40.0, ..on(&[1, 2, 3], &[1, 3]) }),
            ("r377", Between { wide: 12.0, beside: 43.0, apart: 45.0, r: Some(12.0), hop: 19.0, ..on(&[2, 3], &[1, 3]) }),
            ("r390", Between { beside: -4.0, apart: 26.0, holder: 20.0, ..on(&[1, 2, 3], &[1, 2]) }),
        ] {
            let why = job.run().1.expect_err(what);
            assert!(names_a_hit(&why), "{setup}, {what}: {why}");
            Between { slot: &[1], ..job }.run().1.unwrap_or_else(|e| panic!("{setup}, {what}, only copy 1 of the slot: {e}"));
        }
    }
}

/// "Slot" in Setup1 with 3 copies along Y-, and only copy 1 on.
fn slot_row() -> Doc {
    let mut d = slot_in(&PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 });
    [2, 3].into_iter().for_each(|n| switch_of(&mut d, "Slot", n, false));
    d.generate("Slot");
    d
}

/// "Slot" in Setup1, in a folder of the kind.
pub(super) fn slot_in(kind: &PatternKind) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    let mut slot = super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-45.0, 0.0), Point2::new(45.0, 0.0), 20.0);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
    d
}

pub(super) fn is_hit(d: &Doc, op: &str) -> bool {
    let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).expect("path");
    path.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. }))
}

/// Seen along the tool, copy 3 of the slot is 40 mm over the first block with one turn, and under it with the other one. The hop is
/// clear over the first block. The stamp read the top of that one only, so the path stayed fresh and posted.
#[test]
fn a_block_that_stands_higher_along_the_tool_makes_the_path_stale() {
    for (turn, over) in [(-90.0, true), (90.0, false)] {
        let mut d = slot_row();
        d.activate("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [turn, 0.0, 0.0]).expect("turn"));
        let block = camcraft_app::setup_stock::effective_stock_aabb(w, Some("Setup2")).expect("the block");
        let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
        let (top, y) = (block.max.z, 0.5 * (block.min.y + block.max.y));
        let mut params = drill(y, top + 5.0, 3.0);
        if let OpParams::Drill { clearance_z, top_z, holes, .. } = &mut params {
            (*clearance_z, *top_z) = (Height::fixed(top + 60.0), Height::fixed(top));
            holes.iter_mut().for_each(|h| (h.entry_z, h.floor_z) = (top, top - 2.0));
        }
        d.add("Drill1", "Drill", SrcRef::Stock, params);
        assert!(d.fresh("Drill1") && !is_hit(&d, "Drill1"), "{turn}: clear over the first block");
        posting::post_setup_unwritten(&d.world).unwrap_or_else(|e| panic!("{turn}: {e:?}"));
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{turn}: a block more");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{turn}: the old path");
        d.generate("Drill1");
        assert_eq!(is_hit(&d, "Drill1"), over, "{turn}: the new path");
    }
}

/// #9814: the same for the feeds of a Trace of the outline of the stock. Its flutes reach the top of its own block, and the neck over them
/// meets the block that stands higher along the tool.
#[test]
fn a_block_that_stands_higher_along_the_tool_holds_a_trace_of_the_stock() {
    for (turn, over) in [(-90.0, true), (90.0, false)] {
        let mut d = slot_row();
        d.activate("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [turn, 0.0, 0.0]).expect("turn"));
        let top = camcraft_app::setup_stock::effective_stock_aabb(w, Some("Setup2")).expect("the block").max.z;
        let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 4.0, shank_len: 100.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("EM-0600-4FL") };
        d.history.execute(w, AddTool::new(w, "Necked", tool).expect("tool"));
        let mut params = camcraft_app::operation::seed_params(OpType::Trace.ordinal());
        if let OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut params {
            (*clearance_z, *retract_z) = (Height::fixed(top + 60.0), Some(Height::fixed(top + 60.0)));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(top), Height::fixed(top - 2.0), 2.0);
        }
        d.add("Trace1", "Necked", SrcRef::Stock, params);
        assert!(!is_hit(&d, "Trace1"), "{turn}: clear in its own block");
        posting::post_setup_unwritten(&d.world).unwrap_or_else(|e| panic!("{turn}: {e:?}"));
        switch_of(&mut d, "Slot", 3, true);
        d.generate("Slot");
        d.generate("Trace1");
        assert_eq!(is_hit(&d, "Trace1"), over, "{turn}: the new path");
        let posted = posting::post_setup_unwritten(&d.world).map(|_| ());
        assert_eq!(posted.is_err(), over, "{turn}: the post: {posted:?}");
    }
}

/// More copies of the slot than the law reads one by one. They stand higher along the tilted tool than the first block, so its rapids
/// are clear over that one only. What is not read is held, and does not count as air.
#[test]
fn too_many_blocks_that_stand_higher_along_the_tool_are_held() {
    for (count1, held) in [(1, false), (600, true)] {
        let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
        let kind = PatternKind::Grid { dir1: [0.0, -1.0, 0.0], count1, spacing1: 20.001, dir2: [1.0, 0.0, 0.0], count2: 2, spacing2: 200.0 };
        let mut d = slot_in(&kind);
        d.generate("Slot");
        let mut disc = disc_at(0.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(80.0), Some(Height::fixed(25.0)));
            (*top_z, *bottom_z) = (Height::fixed(24.0), Height::fixed(21.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, disc);
        assert_eq!(is_hit(&d, "Disc"), held, "{count1} rows");
    }
}

/// The same for a tilted tool in the setup of the slot.
#[test]
fn a_block_that_stands_higher_along_a_tilted_tool_makes_the_path_stale() {
    for (a_deg, over) in [(90.0, true), (-90.0, false)] {
        let lean = Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] };
        let mut d = slot_row();
        let mut disc = disc_at(0.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(80.0), Some(Height::fixed(25.0)));
            (*top_z, *bottom_z) = (Height::fixed(24.0), Height::fixed(21.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, disc);
        assert!(d.fresh("Disc") && !is_hit(&d, "Disc"), "{a_deg}: clear over the first block");
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Disc"), "{a_deg}: a block more");
        d.generate("Disc");
        assert_eq!(is_hit(&d, "Disc"), over, "{a_deg}: the new path");
    }
}

/// One block, with copies 1 and 2 of the slot on it. An operation in no folder gets no credit for the cut of copy 2, so its holder is
/// held there. The place of copy 2 must not end that. The holes are past the two ends of the block.
#[test]
fn a_hop_in_the_slot_of_copy_2_on_one_block_stays_held() {
    for setup in ["Setup1", "Setup2"] {
        let at = |slot: &'static [u32], y: f64| Between { ends: Some(61.0), apart: 20.0, ..alone(setup, slot, y) }.run().1;
        let ons: [&'static [u32]; 2] = [&[1, 2], &[1]];
        for slot in ons {
            let why = at(slot, -24.0).expect_err("the holder is 3 mm over the edge");
            assert!(why.contains("shank/holder") && why.contains("uncut stock"), "{setup}, {slot:?}: {why}");
        }
        at(&[1, 2], 0.0).unwrap_or_else(|e| panic!("{setup}, in the slot of copy 1: {e}"));
        at(&[1, 2], -28.0).unwrap_or_else(|e| panic!("{setup}, clear of the block: {e}"));
    }
}

/// What Generate finds for "Drill1" itself: a refusal, or the tool in the stock.
fn drill_is_held(job: Between) -> (Doc, bool) {
    let (d, posted) = job.run();
    let refused = posted.is_err_and(|why| why.contains("would cross uncut stock"));
    let e = model::find_by_name(&d.world, "Drill1").expect("op");
    let struck = model::toolpath_of(&d.world, &e).is_some_and(|t| t.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. })));
    (d, refused || struck)
}

/// A T-slot cutter gets no credit for what it cut. Its copy 3 shows the second block all the same, to the two laws: past the edge of
/// the first block, and inside of it.
#[test]
fn a_tool_that_gets_no_credit_shows_its_block_too() {
    for setup in ["Setup1", "Setup2"] {
        for (what, job) in [
            ("copies 1 and 2", past(setup, &[1], &[1, 2])),
            ("in no folder", alone(setup, &[1], -52.0)),
            ("a copy on the two blocks", Between::on(setup, &[1], &[1, 2])),
        ] {
            assert!(!drill_is_held(job).1, "{setup}, {what}: one block, clear");
            assert!(drill_is_held(Between { undercut: true, ..job }).1, "{setup}, {what}");
        }
    }
    // The last one has no holder that the holder law reads, so the law of #9270 has it alone.
    let on = Between::on("Setup1", &[1], &[1, 2]);
    for job in [past("Setup1", &[1], &[1, 2]), on, Between { holder: 6.0, ..on }] {
        let mut d = Between { undercut: true, ..job }.run().0;
        switch_of(&mut d, "Under", 3, false);
        d.generate("Drill1");
        assert!(d.fresh("Drill1"));
        switch_of(&mut d, "Under", 3, true);
        assert!(!d.fresh("Drill1"), "a block more stands there");
    }
}

/// The Face alone clears the first block. Copy 1 of the slot is off, so its path gets no credit, and its copy 3 shows the second block
/// all the same: copy 2 of the drill is 18 mm under its top.
#[test]
fn an_operation_whose_copy_1_is_off_shows_its_block_too() {
    for setup in ["Setup1", "Setup2"] {
        for holder in [6.0, 14.0] {
            let job = |slot| Between { faced: true, holder, ..Between::on(setup, slot, &[1, 2]) };
            assert!(!drill_is_held(job(&[1])).1, "{setup}, {holder}: one block, clear");
            assert!(drill_is_held(job(&[3])).1, "{setup}, {holder}");
        }
    }
}

/// With copies 1 and 2 the slot cuts each copy of the drill in the same way, and with copy 1 alone it does not.
#[test]
fn a_copy_of_another_folder_that_is_switched_on_makes_the_drill_stale() {
    for (what, job) in [
        ("the same copies", past("Setup1", &[1, 2], &[1, 2])),
        ("copy 1", past("Setup1", &[1], &[1, 2])),
        ("in no folder", alone("Setup1", &[1, 2], -32.0)),
    ] {
        let (mut d, posted) = job.run();
        posted.unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(d.fresh("Drill1"), "{what}");
        switch_of(&mut d, "Slot", 3, true);
        assert!(!d.fresh("Drill1"), "{what}: a block more stands there");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{what}: the old path is held");
    }
}
