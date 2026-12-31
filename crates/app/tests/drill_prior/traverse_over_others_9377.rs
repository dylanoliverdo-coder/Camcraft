//! #9377: the first traverse over a block that only another pattern folder shows. That rapid comes from an unknown X/Y at the clearance
//! height. A block that stands higher along the tool than the first one was not read, and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside, first_traverse_live, first_traverse_member, generate, job, stamp_9001),
//! app::rest (others, behind_clip), app::posting (the gate).
//! Lane shape: a row that posts the drill of Setup2 takes 10 to 25 s in a debug build, so the controls are not all read in a folder too.

use camcraft_app::commands::{DeleteEntity, ImportModel, LoadMachine, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Mesh};
use camcraft_app::schema::Location;

use super::super::super::super::super::common::rotary_bar;
use super::*;

#[path = "traverse_over_later_setup_9377.rs"]
mod traverse_over_later_setup;
#[path = "traverse_over_standing_9377.rs"]
mod traverse_over_standing;
#[path = "traverse_over_cut_9377.rs"]
mod traverse_over_cut;
#[path = "traverse_over_one_plate_9377.rs"]
mod one_plate;
#[path = "traverse_over_limits_9377.rs"]
mod traverse_over_limits;

/// The top that the first traverse of `op` is held for, and what the post says.
fn verdict(d: &Doc, op: &str) -> (Option<f64>, Result<(), String>) {
    let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).expect("path");
    let low = path.warnings.iter().find_map(|w| match *w {
        Warning::FirstTraverseLow { top_mm, .. } => Some(top_mm),
        _ => None,
    });
    (low, posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// The highest top that the live read of the path of `op` names: on a head that tilts, the first block can hold it too (#9727).
fn live(d: &Doc, op: &str) -> Option<f64> {
    let entity = model::find_by_name(&d.world, op).expect("op");
    camcraft_app::operation::first_traverse_entity_warnings(&d.world, &entity).iter().filter_map(|w| match *w {
        Warning::FirstTraverseLow { top_mm, .. } => Some(top_mm),
        _ => None,
    }).reduce(f64::max)
}

/// `op` is held, for a block with its top at `top`, by Generate and by the post.
fn held(what: &str, d: &Doc, op: &str, top: f64) {
    let (low, posted) = verdict(d, op);
    let read = low.unwrap_or_else(|| panic!("{what}: no finding; the post says {posted:?}"));
    assert!((read - top).abs() < 1e-3, "{what}: the top is read at {read}, not at {top}");
    let why = posted.expect_err(what);
    assert!(why.contains("under the stock top"), "{what}: {why}");
}

fn posts(what: &str, d: &Doc, op: &str) {
    let (low, posted) = verdict(d, op);
    assert_eq!(low, None, "{what}");
    posted.unwrap_or_else(|e| panic!("{what}: {e}"));
}

/// A copy of the slot goes on or off, and the slot is generated again.
fn slot_copy(d: &mut Doc, copy: u32, on: bool) {
    switch_of(d, "Slot", copy, on);
    d.generate("Slot");
}

/// [`slot_row`] has the copies 2 and 3 off.
fn row_with(copy_3: bool) -> Doc {
    let mut d = slot_row();
    if copy_3 {
        slot_copy(&mut d, 3, true);
    }
    d
}

/// The slot is in no folder yet: `kind` puts it in one.
fn slot_on(mut d: Doc, kind: &PatternKind) -> Doc {
    d.activate("Setup1");
    let mut slot = super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-45.0, 0.0), Point2::new(45.0, 0.0), 20.0);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    d
}

/// "Drill1" in Setup2, which is turned about X. Its holes are at X70 and X85, past the end of the blocks at X50: its own path is clear of
/// each of them. The clearance is `over` the top of the first block. The top is the second value.
fn drilled(d: Doc, turn: f64, over: f64, in_folder: bool) -> (Doc, f64) {
    drilled_in(d, "Setup2", turn, over, in_folder)
}

/// [`drilled`] in `setup`.
fn drilled_in(mut d: Doc, setup: &str, turn: f64, over: f64, in_folder: bool) -> (Doc, f64) {
    d.activate(setup);
    let w = &d.world;
    if turn != 0.0 {
        d.history.execute(w, AlignPartToSetup::angles(w, setup, [turn, 0.0, 0.0]).expect("turn"));
    }
    let first = camcraft_app::setup_stock::effective_stock_aabb(w, Some(setup)).expect("the block");
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let top = first.max.z;
    let mut params = drill(0.5 * (first.min.y + first.max.y), top + over.min(5.0), 3.0);
    if let OpParams::Drill { clearance_z, top_z, holes, .. } = &mut params {
        (*clearance_z, *top_z) = (Height::fixed(top + over), Height::fixed(top));
        for (hole, x) in holes.iter_mut().zip([70.0, 85.0]) {
            (hole.xy.x, hole.entry_z, hole.floor_z) = (x, top, top - 2.0);
        }
    }
    d.add("Drill1", "Drill", SrcRef::Stock, params);
    if in_folder {
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 40.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
        d.generate("Drill1");
    }
    (d, top)
}

/// The job of the issue: the block of copy 3 of the slot stands 40.002 mm higher.
fn job(copy_3: bool, turn: f64, over: f64, in_folder: bool) -> (Doc, f64) {
    drilled(row_with(copy_3), turn, over, in_folder)
}

#[test]
fn a_clearance_under_a_block_that_only_another_folder_shows_is_held() {
    for in_folder in [false, true] {
        let (d, top) = job(true, -90.0, 10.0, in_folder);
        held(&format!("in a folder: {in_folder}"), &d, "Drill1", top + 40.002);
    }
}

#[test]
fn a_clearance_over_each_block_posts() {
    for (what, copy_3, turn, over, in_folder) in [
        ("no second block", false, -90.0, 10.0, false),
        ("over the two blocks", true, -90.0, 60.0, false),
        ("over the two blocks, in a folder", true, -90.0, 60.0, true),
        ("the second block is lower", true, 90.0, 10.0, false),
        // The exact top of a carried stock is held with one block too (#9330).
        ("two blocks on one level, and the clearance just over their top", true, 0.0, 0.01, false),
        ("just over the second block", true, -90.0, 40.012, false),
    ] {
        posts(what, &job(copy_3, turn, over, in_folder).0, "Drill1");
    }
}

/// The posted number is rounded, so a start at the exact top of the second block can go under it (#9272).
#[test]
fn a_clearance_on_the_top_of_a_block_that_only_another_folder_shows_is_held() {
    let (d, top) = job(true, -90.0, 40.002, false);
    let read = live(&d, "Drill1").expect("a finding");
    assert!((read - top - 40.002).abs() < 1e-3, "{read}");
    let why = verdict(&d, "Drill1").1.expect_err("on the top");
    assert!(why.contains("on the stock top"), "{why}");
}

/// Three slots in one plate. Their places are 20 and 40 mm higher along the tool, and no block stands there.
#[test]
fn the_copies_on_one_plate_ask_for_no_higher_clearance() {
    let plate = || Doc::carrying(None, StockShape::Box { dx: 100.0, dy: 100.0, dz: 30.0 }, Location::default());
    for in_folder in [false, true] {
        let row = |spacing| slot_on(plate(), &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing });
        posts("one plate", &drilled(row(20.0), -90.0, 10.0, in_folder).0, "Drill1");
        if !in_folder {
            // The control: copy 3 is past the end of the plate.
            let (d, top) = drilled(row(50.001), -90.0, 10.0, in_folder);
            held("two plates", &d, "Drill1", top + 100.002);
        }
    }
}

/// #9402: the pitch is half the width of the block (40 mm) in inches, rounded. Copy 3 has a block of its own. The second pitch is short by
/// more than the rounding: one plate.
#[test]
fn a_rounded_pitch_of_another_folder_is_a_higher_block() {
    for (inches, two) in [(0.787, true), (0.7865, false)] {
        let mut d = slot_on(Doc::new(30.0, None), &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: inches * 25.4 });
        slot_copy(&mut d, 2, false);
        let (d, top) = drilled(d, -90.0, 10.0, false);
        if two {
            held("two blocks", &d, "Drill1", top + 2.0 * inches * 25.4);
        } else {
            posts("one plate", &d, "Drill1");
        }
    }
}

/// The path is made with copy 3 off. The post reads the blocks again, with no new Generate.
#[test]
fn a_copy_that_is_switched_on_later_holds_the_old_path() {
    for in_folder in [false, true] {
        let (mut d, _) = job(false, -90.0, 10.0, in_folder);
        posts("no second block", &d, "Drill1");
        slot_copy(&mut d, 3, true);
        assert!(d.fresh("Slot") && !d.fresh("Drill1"), "in a folder: {in_folder}");
        let why = verdict(&d, "Drill1").1.expect_err("a post with the old path");
        assert!(why.contains("Drill1"), "in a folder: {in_folder}: {why}");
    }
}

/// A disc past the end of the blocks, with the tool along Y-. The first block has its top at 20 there.
fn tilted_disc(d: &mut Doc, clearance: f64) {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mut disc = disc_at(75.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
    if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
        (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(clearance), Some(Height::fixed(25.0)));
        (*top_z, *bottom_z) = (Height::fixed(24.0), Height::fixed(21.0));
    }
    d.add("Disc", "Short", SrcRef::Stock, disc);
}

#[test]
fn a_tilted_tool_under_a_block_that_only_another_folder_shows_is_held() {
    for (what, copy_3, clearance) in [("one block", false, 30.0), ("the second block", true, 30.0), ("over the two", true, 80.0)] {
        let mut d = row_with(copy_3);
        tilted_disc(&mut d, clearance);
        if copy_3 && clearance < 60.0 {
            held(what, &d, "Disc", 60.002);
        } else {
            // The usual machine has no axis that tilts, so no tilted path posts there.
            assert_eq!(verdict(&d, "Disc").0, None, "{what}");
        }
    }
}

/// The disc is first and the slot is behind it (#9299). The block of copy 3 stands from the start of the program.
#[test]
fn a_block_that_only_a_later_folder_shows_is_read_too() {
    for clearance in [30.0, 80.0] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        tilted_disc(&mut d, clearance);
        let mut d = slot_on(d, &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 });
        slot_copy(&mut d, 2, false);
        slot_copy(&mut d, 3, false);
        d.generate("Disc");
        assert_eq!(verdict(&d, "Disc").0, None, "one block, clearance {clearance}");
        slot_copy(&mut d, 3, true);
        assert!(!d.fresh("Disc"), "a block more");
        let high = (clearance < 60.0).then_some(60.002);
        // The panel and the post read the old path again.
        assert_eq!(live(&d, "Disc").map(|z| (z * 1e3).round() / 1e3), high, "clearance {clearance}");
        d.generate("Disc");
        if let Some(top) = high {
            held("the later block", &d, "Disc", top);
        } else {
            assert_eq!(verdict(&d, "Disc").0, None, "over the two");
        }
    }
}

/// The slot is in Setup2, and its copy 2 is 30 mm higher along the tool of the disc. The block is 40 wide, so two uncut blocks would meet.
/// With the trim of Setup1 a part is 25 wide, and a second one can stand there: its front is at 50 along the tool.
/// The slot is ahead of the disc, or behind it.
#[test]
fn a_copy_of_a_later_setup_is_on_one_plate_only_while_the_part_is_wide_enough() {
    for (trim, behind) in [(false, false), (true, false), (true, true)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
        let narrow = camcraft_app::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 5.0, 6.0));
        d.history.execute(w, ImportModel::from_mesh("part", narrow));
        d.activate("Setup1");
        let mut slot = super::super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            let y = if trim { 12.5 } else { 40.0 };
            (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, y), Point2::new(60.0, y), 15.0, Height::fixed(0.0));
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
        d.activate("Setup2");
        if behind {
            tilted_disc(&mut d, 30.0);
        }
        let mut slot = super::super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, .. } = &mut slot {
            (*a, *b, *width) = (Point2::new(-45.0, -8.0), Point2::new(45.0, -8.0), 15.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 30.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
        d.generate("Slot");
        if behind {
            d.generate("Disc");
        } else {
            tilted_disc(&mut d, 30.0);
        }
        let (low, posted) = verdict(&d, "Disc");
        if trim {
            let top = low.unwrap_or_else(|| panic!("behind: {behind}: no finding; the post says {posted:?}"));
            assert!((top - 50.0).abs() < 1e-3, "behind: {behind}: {top}");
            assert!(posted.is_err());
        } else {
            assert_eq!(low, None, "one plate");
        }
    }
}

/// A mill with a table that tilts about X and a head that tilts about Y.
const TILTING_TABLE: &str = r#"{
  "general": { "model": "TEST 9377", "vendor": "Camcraft", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "crl", "name": "X", "type": "linear", "travel": { "min": -400.0, "max": 400.0 }, "parts": [
        { "id": "sld", "name": "Y", "type": "linear", "travel": { "min": -400.0, "max": 400.0 } } ] },
      { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -400.0, "max": 400.0 }, "safe_retract": 0.0, "parts": [
        { "id": "rb", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": -120.0, "max": 120.0 }, "parts": [
          { "id": "hed", "name": "head", "type": "head", "spindle": { "min_speed": 50.0, "max_speed": 15000.0 } } ] } ] },
      { "id": "ra", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -120.0, "max": 120.0 } } ] } ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 }, "A": { "coordinate": 3 }, "B": { "coordinate": 4 } } } },
  "tooling": { "number_of_tools": 24 }
}"#;

/// The copies go along Y+: along the tool of the disc they are lower than the first block. The table can stand at each angle, and there
/// the far edge of copy 3 comes up to the length of (60.002, 30).
#[test]
fn a_tilting_table_reads_the_block_of_another_folder_too() {
    for (copy_3, clearance) in [(false, 45.0), (true, 45.0), (true, 80.0)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        let machine = camcraft_app::machine::parse_mch(TILTING_TABLE).expect("machine");
        d.history.execute(w, LoadMachine::new(w, "test-9377.mch".into(), Some(machine)).expect("machine"));
        d.activate("Setup1");
        let w = &d.world;
        d.history.execute(w, SetWcsOrigin::new(w, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54 on the line"));
        let mut d = slot_on(d, &PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 3, spacing: 20.001 });
        slot_copy(&mut d, 2, false);
        if !copy_3 {
            slot_copy(&mut d, 3, false);
        }
        tilted_disc(&mut d, clearance);
        let (low, posted) = verdict(&d, "Disc");
        if copy_3 && clearance < 67.0 {
            let top = low.expect("a finding");
            assert!((top - 60.002_f64.hypot(30.0)).abs() < 1e-3, "{top}");
            assert!(posted.is_err());
        } else {
            assert_eq!(low, None, "{copy_3}, clearance {clearance}");
        }
    }
}

/// A square bar that a rotary kind turns about X, and a slot ahead with a copy at Y20. The first bar comes up to 9.9, the second one to
/// the length of (27, 7).
#[test]
fn a_rotary_kind_reads_the_block_of_another_folder_too() {
    for (on, clearance) in [(false, 12.0), (true, 12.0), (true, 30.0)] {
        let at = Location { pos: Point3::new(0.0, 0.0, -7.0), rot: IDENTITY_Q };
        let mut d = Doc::carrying(None, StockShape::Box { dx: 32.0, dy: 14.0, dz: 14.0 }, at);
        d.activate("Setup1");
        let mut slot = super::super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, top_z, bottom_z, .. } = &mut slot {
            (*a, *b, *width) = (Point2::new(-10.0, 0.0), Point2::new(10.0, 0.0), 8.0);
            (*top_z, *bottom_z) = (Height::fixed(7.0), Height::fixed(6.5));
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 20.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
        if !on {
            switch_of(&mut d, "Slot", 2, false);
        }
        d.generate("Slot");
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Ball", catalog_tool("BN-0600")).expect("tool"));
        d.history.execute(w, ImportModel::from_mesh("bar", Mesh::from_facets(rotary_bar::laid())));
        let turned = OpParams::RotaryParallel {
            pass_lead: Default::default(),
            tolerance: 0.1,
            chord_tolerance: None,
            stepover: Some(2.0),
            clearance_z: Height::fixed(clearance),
            retract_z: None,
            top_z: Height::fixed(6.0),
            bottom_z: Height::fixed(1.0),
            clearance_r: None,
            retract_r: None,
            top_r: None,
            bottom_r: None,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            lead_deg: 0.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            stated_axis: None,
            picks: Default::default(),
            stock_to_leave: 0.0,
            stepdown: None,
            max_passes: None,
        };
        d.add("Turned", "Ball", SrcRef::Entity("bar".into()), turned);
        let (low, posted) = verdict(&d, "Turned");
        if on && clearance < 27.0 {
            let top = low.expect("a finding");
            assert!((top - 27.0_f64.hypot(7.0)).abs() < 1e-3, "{top}");
            assert!(posted.is_err());
            // The old path, made with no second bar, is stale too.
            slot_copy(&mut d, 2, false);
            d.generate("Turned");
            assert!(d.fresh("Turned"));
            slot_copy(&mut d, 2, true);
            assert!(!d.fresh("Turned"), "a bar more");
            // The panel reads the old path again, with the second bar.
            let read = live(&d, "Turned").expect("a finding on the old path");
            assert!((read - top).abs() < 1e-3, "{read}");
        } else {
            assert_eq!(low, None, "{on}, clearance {clearance}");
        }
    }
}
