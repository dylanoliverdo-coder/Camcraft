//! #9212: the low hop of #9001 in a pattern folder. The path is judged one time and posted at each enabled copy, so a hop through
//! the empty corner of the box is clear only when it clears the true stock at each of them.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;

use super::*;

#[path = "two_blocks_9270.rs"]
mod two_blocks;

/// The hop of `d` at `holes` in a folder with a second copy at `by`, and the copy `off`.
pub(super) fn folder(d: Doc, holes: [Hole; 2], by: Hole, off: Option<u32>) -> Doc {
    let kind = PatternKind::Linear { dir: [by.0, by.1, 0.0], count: 2, spacing: by.0.hypot(by.1) };
    pattern(d, holes, &kind, off.as_slice())
}

fn pattern(mut d: Doc, holes: [Hole; 2], kind: &PatternKind, off: &[u32]) -> Doc {
    let _ = hop(&mut d, holes);
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    for n in off {
        switch(&mut d, *n, false);
    }
    d.generate("Drill1");
    d
}

fn switch(d: &mut Doc, copy: u32, on: bool) {
    let w = &d.world;
    let key = folder_of_member(w, "Drill1").expect("a folder").0;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, copy, on).expect("copy"));
}

pub(super) fn held(d: &Doc) -> bool {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let named = tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. }));
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    assert_eq!(named, posted.is_err(), "{:?} {posted:?}", tp.warnings);
    named
}

/// Copy 1 has its holder 15 mm clear of the round, in the empty corner of its box. At X-12 Y-12 from there the holder is 2 mm in
/// the round, and at X-5 Y-5 it is 8 mm clear.
#[test]
fn a_hop_is_clear_only_when_each_copy_clears_the_round() {
    // With the narrower block the setup is judged with the box round the two, and without it with the round itself.
    for what in ["the round", "a declared block"] {
        let doc = || if what == "the round" { round() } else { declaring(round(), full(100.0, 60.0, 30.0)) };
        assert!(held(&folder(doc(), corner(1.0), (-12.0, -12.0), None)), "{what}: copy 2 goes through the round");
        assert!(!held(&folder(doc(), corner(1.0), (-5.0, -5.0), None)), "{what}: the two are clear");
        assert!(!held(&folder(doc(), corner(1.0), (-12.0, -12.0), Some(2))), "{what}: copy 2 is off");
        assert!(held(&folder(doc(), corner(1.0), (-12.0, -12.0), Some(1))), "{what}: copy 1 is off, and copy 2 goes through the round");
        // The first place is read as for a hop in no folder, whatever its copy: a folder only adds a refusal.
        assert!(held(&folder(doc(), front(0.5), (0.0, 10.0), Some(1))), "{what}: the first place is in the round, and copy 1 is off");
        // As far away as the stock is wide: copy 2 has a round of its own, and the first one still stands.
        assert!(held(&folder(doc(), front(0.5), (0.0, 100.0), Some(1))), "{what}: copy 2 goes through its own round");
        assert!(held(&folder(doc(), corner(1.0), (-100.0, 0.0), None)), "{what}: copy 2 goes 3.2 mm into the first round");
        assert!(!held(&folder(doc(), corner(1.0), (120.0, 120.0), None)), "{what}: the two are clear of the two rounds");
        // The boxes round two such rounds overlap, but the rounds do not: copy 2 can have one of its own.
        assert!(held(&folder(round(), front(0.5), (80.0, 80.0), Some(1))), "{what}: copy 2 goes through its own round");
        for by in [-99.9, -100.0] {
            assert!(held(&folder(doc(), front(-2.0), (0.0, by), None)), "{what}: copy 2 at {by} goes through the middle of the first round");
        }
        assert!(held(&folder(doc(), front(-2.0), (0.0, 110.0), None)), "{what}: copy 1 goes through the round of copy 2");
        assert!(!held(&folder(doc(), front(-2.0), (0.0, 200.0), None)), "{what}: two rounds far from each other");
        assert!(!held(&folder(doc(), front(-2.0), (0.0, -100.0), Some(2))), "{what}: copy 2 is off");
    }
}

/// The verdict reads the copies, so a copy that is switched on makes the path Stale.
#[test]
fn a_copy_that_is_switched_on_is_judged() {
    let mut d = folder(round(), corner(1.0), (-12.0, -12.0), Some(2));
    assert!(d.fresh("Drill1"));
    switch(&mut d, 2, true);
    assert!(!d.fresh("Drill1"), "copy 2 is not judged yet");
    assert!(posting::post_setup_unwritten(&d.world).is_err(), "the old path is held");
    d.generate("Drill1");
    assert!(d.fresh("Drill1") && held(&d), "copy 2 goes through the round");
}

/// A block of 100 x 40 x 30. "Slot" goes along the edge at Y20, `width` wide about `y`, and "Drill1" hops there at Y24 with its
/// holder from Y14 to Y34 and from Z24 up. The two are in one folder, with copy 2 at Y-30.
fn along_the_edge((y, width): (f64, f64), hop_z: f64, off: Option<u32>) -> bool {
    let mut d = Doc::new(30.0, None);
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut slot {
        (*a, *b, *w) = (Point2::new(-45.0, y), Point2::new(45.0, y), width);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(24.0, hop_z, 3.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 30.0 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned(), "Drill1".to_owned()]).expect("folder"));
    if let Some(n) = off {
        switch(&mut d, n, false);
    }
    d.generate("Slot");
    d.generate("Drill1");
    held(&d)
}

/// The hop is over the edge of the block at copy 1. At copy 2 the whole holder is over the block: what the first block does not
/// have is read there too, less the slot of that copy.
#[test]
fn a_hop_over_the_edge_at_the_first_place_is_read_whole_at_the_next_one() {
    assert!(along_the_edge((20.5, 15.0), 12.0, None), "6 mm stand from Y-2 to Y4, under the holder of copy 2");
    assert!(!along_the_edge((20.5, 15.0), 12.0, Some(2)), "copy 2 is off");
    assert!(along_the_edge((20.5, 15.0), 31.0, None), "it hops over the block, and goes straight down into the 6 mm (#9281)");
    assert!(!along_the_edge((24.0, 26.0), 31.0, None), "it hops over the block, and down into a wider slot");
    assert!(!along_the_edge((24.0, 26.0), 12.0, None), "the slot is wider than the holder at each copy");
}

/// The holder of a tilted path can be lower at a copy. The post writes no such path at a copy, so the job is held.
#[test]
fn a_tilted_path_in_a_folder_is_held() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mut d = Doc::new(30.0, None);
    let mut params = disc_at(80.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
    if let OpParams::Circular { tilt, retract_z, .. } = &mut params {
        (*tilt, *retract_z) = (Some(lean), Some(Height::fixed(16.0)));
    }
    d.add("Disc", "Short", SrcRef::Stock, params);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 10.0 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Disc".to_owned()]).expect("folder"));
    d.generate("Disc");
    let why = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err("in a folder");
    assert!(why.contains("a tilted (A/B) move"), "{why}");
}

/// Two plates of 100 x 40 x 30, at Y0 and at Y200, and two copies on each. Copy 4 can stand on the plate of copy 3, or on one that is
/// 50 mm further: the program does not know it, and a copy more must not clear a job (#9281). So a plate counts at each of the two.
#[test]
fn a_copy_far_from_the_first_block_has_a_block_of_its_own() {
    let grid = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: 50.0, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: 200.0 };
    let at = |holes: [Hole; 2], off: &[u32]| held(&pattern(Doc::new(30.0, None), holes, &grid, off));
    let beside = |x: f64, off: &[u32]| at([(x, -12.0), (x, 12.0)], off);
    assert!(beside(62.0, &[]), "beside the plate of copy 3, and in one that begins at copy 4");
    assert!(!beside(62.0, &[4]) && !beside(62.0, &[3, 4]), "2 mm clear without copy 4");
    assert!(!beside(112.0, &[]), "beside each plate that can stand there");
    let over_the_side = [(-61.0, 28.0), (61.0, 28.0)];
    assert!(at(over_the_side, &[]), "2 mm over the side of the plate");
    assert!(at(over_the_side, &[1, 2, 4]), "only the copy at X0 Y200 is on, over the side of its own plate");
    assert!(!at([(-61.0, 31.0), (61.0, 31.0)], &[1, 2, 4]), "the same, 1 mm clear");
}

/// Setup2 has an unedited copy of the block of 100 x 40, and takes the one of Setup1, which is `dx` x `dy` at X `at` now.
fn with_an_old_copy((dx, dy): (f64, f64), at: f64) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    d.declare_at(full(dx, dy, 30.0), Point3::new(at, 0.0, 0.0));
    d.activate("Setup2");
    d
}

/// The hop goes along the front of the block, past its two ends, with its holder 2 mm over the front side or 5 mm in front of it. A
/// copy that is further away than the block is now has a block of its own, whatever the old one was.
#[test]
fn an_old_copy_of_the_stock_does_not_hide_the_block_of_a_copy() {
    let row = |dir: [f64; 3], count: u32, spacing: f64| PatternKind::Linear { dir, count, spacing };
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let at = |size: (f64, f64), mid: f64, gap: f64, kind: PatternKind, off: &[u32]| {
        let (end, front) = (0.5 * size.0 + 11.0, 0.5 * size.1 + 10.0 + gap);
        held(&pattern(with_an_old_copy(size, mid), [(mid - end, front), (mid + end, front)], &kind, off))
    };
    let (small, wide, flat) = ((60.0, 40.0), (140.0, 40.0), (100.0, 20.0));
    for (what, size, mid, kind, off) in [
        ("2 copies, only copy 2", small, 0.0, row(x, 2, 99.0), &[1][..]),
        ("3 copies, only copy 3", small, 0.0, row(x, 3, 49.5), &[1, 2]),
        ("narrower along Y, only copy 2", flat, 0.0, row(y, 2, 39.0), &[1]),
        ("3 copies, copies 2 and 3", small, 0.0, row(x, 3, 49.5), &[1]),
        ("3 copies, all on", small, 0.0, row(x, 3, 49.5), &[]),
        ("2 copies, all on", small, 0.0, row(x, 2, 99.0), &[]),
        ("copy 2 just past the block", small, 0.0, row(x, 2, 61.0), &[1]),
        ("a wider block", wide, 0.0, row(x, 2, 145.0), &[1]),
        ("the block was moved", (100.0, 40.0), 40.0, row(x, 2, 110.0), &[1]),
        ("not changed", (100.0, 40.0), 0.0, row(x, 2, 100.0), &[1]),
    ] {
        assert!(at(size, mid, -2.0, kind, off), "{what}: a holder goes through a block");
    }
    for (count, spacing, off) in [(2, 99.0, &[1][..]), (2, 99.0, &[]), (3, 49.5, &[1])] {
        assert!(!at(small, 0.0, 5.0, row(x, count, spacing), off), "{count} copies, off {off:?}: clear of each block");
    }
}

/// The source of the stock is gone, so its mesh proves nothing: at a copy the box round it stands, as at the first place. Copy 2
/// at X-20 is over the low half of the step. No shape proves that a copy stands on the first block, so at X20 it can have one of its
/// own, and copy 1 goes through that.
#[test]
fn a_stock_of_unknown_shape_is_read_as_its_box_at_a_copy() {
    for (gone, by, holds) in [(false, -20.0, false), (false, 20.0, false), (true, -20.0, true), (true, 20.0, true), (true, 150.0, false)] {
        let mut d = from_step();
        d.activate("Setup1");
        // The model is the raw stock: as a finished part it would hold each copy that drills into it (#9434).
        let w = &d.world;
        d.history.execute(w, camcraft_app::commands::SetStockSourceOnly::new(w, true).expect("raw stock"));
        let low = camcraft_app::geometry::cube(Point3::new(-10.0, -5.0, 0.0), Point3::new(10.0, 5.0, 5.0));
        d.history.execute(w, camcraft_app::commands::ImportModel::from_mesh("finished", low));
        if gone {
            d.history.execute(w, DeleteEntity::new(w, "blank").expect("delete"));
        }
        assert_eq!(held(&folder(d, [(65.0, -12.0), (65.0, 12.0)], (by, 0.0), None)), holds, "gone {gone}, copy 2 at X{by}");
    }
}
