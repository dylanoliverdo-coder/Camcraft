//! #9377: one plate stays one plate after a cut in an earlier setup, also where a later setup in the same hold declares its own stock. Its
//! copies ask for no clearance over a second one. Parts that can stand apart still count.
//! Provenance: our own synthetic fixtures, specced from the job of the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside, tilted_retract), app::rest (on_the_table, one_part, others).

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::operation::SlotUndercutOp;
use flecs_ecs::core::EntityViewGet;
use camcraft_app::setup_stock::{StockSource, effective};

use super::*;

#[path = "traverse_over_listed_9377.rs"]
mod listed;

/// `setup` takes the stock `from` there.
fn stock_from(d: &mut Doc, setup: &str, from: StockSource) {
    let w = &d.world;
    if effective(w, setup) != Some(from) {
        d.history.execute(w, SetSetupStockSource::new(w, setup, from).expect("stock"));
    }
}

/// A slot across the plate at `y`, 4 deep from Z30.
fn slot_across(y: f64, half: f64) -> OpParams {
    let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-half, y), Point2::new(half, y), 20.0);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(55.0), Height::fixed(30.0), Height::fixed(26.0));
    }
    slot
}

/// What Setup1 cuts in the plate.
#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    Nothing,
    Hole,
    /// A pocket in the front, with the tool along Y-: no column follows it.
    Tilted,
    /// A T-slot along X at Y200, 10 mm deep. What is over its head stands.
    Undercut,
    /// The same down to the table at Y280, with a wide holder: what it can reach is the whole end of the plate.
    End,
}

/// The pocket at `x` in the front of the plate, with the tool along Y-.
fn front_pocket(x: f64, clearance: f64) -> OpParams {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mut disc = disc_at(x, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
    if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
        // The front is at 300. A start under it needs a pocket that is deeper in the plate.
        let top = 300.0_f64.min(clearance - 30.0);
        (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(clearance), Some(Height::fixed(top + 5.0)));
        (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(top - 3.0));
    }
    disc
}

/// The slot for the neck, and the undercut in it.
fn undercut(d: &mut Doc, y: f64, (top, bottom): (f64, f64), wide: f64, holder: f64) {
    let mut neck = slot_across(y, 110.0);
    if let OpParams::Slot { width, top_z, bottom_z, .. } = &mut neck {
        (*width, *top_z, *bottom_z) = (wide - 4.0, Height::fixed(top), Height::fixed(bottom));
    }
    d.add("Neck", "Mill", SrcRef::Stock, neck);
    let w = &d.world;
    let cutter = camcraft_app::undercut::cutter(camcraft_app::tools::ToolKind::TSlot, 10.0, 6.0, 4.0, 40.0, 0.0);
    let cutter = Tool { holder_d: holder, holder_len: 40.0, ..cutter };
    d.history.execute(w, AddTool::new(w, "TS", cutter).expect("tool"));
    let under = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-100.0, y),
        b: Point2::new(100.0, y),
        bulge: 0.0,
        width: wide,
        run_in: 15.0,
        neck_slot: wide - 4.0,
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(50.0)),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepover: 2.0,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    });
    d.add("Under", "TS", SrcRef::Stock, under);
}

/// The job of the review: a plate of 200 x 600 x 30 with one cut of Setup1. Setup2 declares a stock of the same size in the same hold. It
/// has a slot with 5 copies along Y- and a disc in the front, with the tool along Y-. The five are `apart`.
fn plate(first: First, apart: f64, clearance: f64) -> Doc {
    row_on_plate(first, (5, apart), clearance)
}

/// [`plate`] with that count of copies.
fn row_on_plate(first: First, (count, apart): (u32, f64), clearance: f64) -> Doc {
    let size = StockShape::Box { dx: 200.0, dy: 600.0, dz: 30.0 };
    let mut d = Doc::carrying(None, size.clone(), Default::default());
    let w = &d.world;
    let machine = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tilthead.mch");
    d.history.execute(w, LoadMachine::from_file(w, std::path::Path::new(machine)).expect("machine"));
    d.activate("Setup1");
    if first == First::Tilted {
        d.add("Front", "Short", SrcRef::Stock, front_pocket(-60.0, 330.0));
    }
    // After the tilted tool too: the post of this machine makes no setup change directly after one.
    if matches!(first, First::Hole | First::Tilted) {
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Drill", catalog_tool("DR-0600")).expect("tool"));
        let mut params = drill(0.0, 32.0, 3.0);
        if let OpParams::Drill { top_z, holes, .. } = &mut params {
            *top_z = Height::fixed(30.0);
            holes.truncate(1);
            holes.iter_mut().for_each(|h| (h.xy, h.entry_z, h.floor_z) = (Point2::new(80.0, 200.0), 30.0, 20.0));
        }
        d.add("Hole", "Drill", SrcRef::Stock, params);
    }
    match first {
        First::Undercut => undercut(&mut d, 200.0, (30.0, 20.0), 14.0, 50.0),
        First::End => undercut(&mut d, 280.0, (30.0, 0.0), 14.0, 50.0),
        First::Nothing | First::Hole | First::Tilted => {}
    }
    stock_from(&mut d, "Setup2", StockSource::Own);
    d.activate("Setup2");
    d.declare(size);
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(280.0, 45.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count, spacing: apart };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    d.add("Disc", "Short", SrcRef::Stock, front_pocket(75.0, clearance));
    // The first cut is beside a block more than before.
    let cut: &[&str] = match first {
        First::Nothing => &[],
        First::Hole => &["Hole"],
        First::Tilted => &["Front", "Hole"],
        First::Undercut | First::End => &["Neck", "Under"],
    };
    cut.iter().chain(&["Slot", "Disc"]).for_each(|op| d.generate(op));
    d
}

/// The Z travel of the machine is 500, so a clearance over a plate at the last copy cannot be reached. At 151 apart that copy is past the
/// end of the plate: there is a second one, and the machine cannot do the job.
#[test]
fn a_hole_of_an_earlier_setup_makes_no_second_plate() {
    for first in [First::Nothing, First::Hole] {
        posts(&format!("{first:?}"), &plate(first, 130.0, 330.0), "Disc");
        held(&format!("two plates, {first:?}"), &plate(first, 151.0, 330.0), "Disc", 904.0);
    }
}

/// What the way up of the disc meets (#10026).
fn way_up(d: &Doc) -> Vec<camcraft_app::verify::InTheWay> {
    let disc = model::find_by_name(&d.world, "Disc").expect("op");
    let read = camcraft_app::operation::first_traverse_entity_warnings(&d.world, &disc);
    read.iter().filter_map(|w| if let Warning::TiltedRetract { what, .. } = w { Some(*what) } else { None }).collect()
}

/// #10026: after the disc Z goes home with the head at A90. The nose is then 67 to 177 mm in front of the plate, and nothing stands there.
/// With the last copy past the end of the plate a second plate stands there, and the nose goes through it.
#[test]
fn the_nose_goes_up_in_front_of_one_plate_and_through_a_second_one() {
    for first in [First::Nothing, First::Hole, First::Tilted, First::Undercut] {
        assert_eq!(way_up(&plate(first, 130.0, 330.0)), Vec::new(), "one plate, {first:?}");
        assert_eq!(way_up(&plate(first, 151.0, 330.0)), [camcraft_app::verify::InTheWay::Stock], "two plates, {first:?}");
    }
    // No proof of one plate is no credit. The first traverse holds the post for that copy, and this law adds nothing to its text. With one
    // copy more a second plate stands past it, and then this law speaks.
    let d = plate(First::End, 140.0, 330.0);
    assert_eq!(way_up(&d), Vec::new(), "a cut that cannot be followed");
    held("a cut that cannot be followed", &d, "Disc", 860.0);
    assert_eq!(way_up(&row_on_plate(First::End, (6, 140.0), 330.0)), [camcraft_app::verify::InTheWay::Stock], "a plate past it");
}

/// The columns follow neither a tilted tool nor the head of a T-slot cutter. Such a cut takes off the plate what it can reach, and no more.
#[test]
fn a_cut_that_no_column_follows_makes_no_second_plate() {
    for first in [First::Tilted, First::Undercut] {
        posts(&format!("{first:?}"), &plate(first, 130.0, 330.0), "Disc");
        held(&format!("two plates, {first:?}"), &plate(first, 151.0, 330.0), "Disc", 904.0);
    }
}

/// The last copy is 560 away, and what such a cut leaves of the plate does not go that far. So nothing proves one part. The refusal names the cut and a way out, and no height that the
/// machine cannot reach.
#[test]
fn the_refusal_names_the_cut_that_cannot_be_followed() {
    let d = plate(First::End, 140.0, 330.0);
    held("the end", &d, "Disc", 860.0);
    let why = verdict(&d, "Disc").1.expect_err("held");
    assert!(why.contains("the cut of 'Under' in an earlier setup cannot be followed") && why.contains("no pattern folder (now in one: 'Slot')"), "{why}");
    assert!(!why.contains("raise the clearance height"), "{why}");
    // Without that cut the plate goes there.
    posts("the whole plate", &plate(First::Hole, 140.0, 330.0), "Disc");
    // A second plate beside this one, 100 further along the tool: lower than the place with no proof, and over the start.
    let mut beside = plate(First::End, 140.0, 330.0);
    beside.activate("Setup2");
    beside.add("Side", "Mill", SrcRef::Stock, slot_across(280.0, 45.0));
    let w = &beside.world;
    let kind = PatternKind::Linear { dir: [3.0, -1.0, 0.0], count: 2, spacing: 100.0 * 10.0_f64.sqrt() };
    beside.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Side".to_owned()]).expect("folder"));
    ["Neck", "Under", "Slot", "Disc", "Side"].into_iter().for_each(|op| beside.generate(op));
    // Where that cut is not the only cause, the usual text.
    for (what, d) in [
        ("a second plate", plate(First::Undercut, 151.0, 330.0)),
        ("a second plate past the one with no proof", row_on_plate(First::End, (6, 140.0), 330.0)),
        ("a lower second plate beside", beside),
        ("a start under the first plate too", plate(First::End, 140.0, 290.0)),
    ] {
        let why = verdict(&d, "Disc").1.expect_err(what);
        assert!(why.contains("raise the clearance height") && !why.contains("cannot be followed"), "{what}: {why}");
    }
}

/// A torch cuts under its tip too, and the simulation leaves its cut out. So after one nothing proves one part. The tool of the hole gets
/// that kind here, because no torch runs on this machine: the live read of the disc must see it.
#[test]
fn a_cut_that_the_simulation_leaves_out_is_no_proof() {
    let d = plate(First::Hole, 130.0, 330.0);
    assert_eq!(live(&d, "Disc"), None, "a drill");
    let drill = model::find_by_name(&d.world, "Drill").expect("tool");
    drill.entity_view(&d.world).get::<&mut camcraft_app::schema::ToolDef>(|t| t.tool.kind = camcraft_app::tools::ToolKind::Torch);
    assert_eq!(live(&d, "Disc").map(f64::round), Some(820.0), "a torch");
}

/// What Setup1 cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    /// 15 mm off the side at Y-.
    OneSide,
    /// 10 mm off each side, so 20 mm are left.
    Narrow,
}

/// The block is 100 x 40 x 30, and the slot of the last setup has a copy 20.001 beside it. The part of 30 mm goes over the two places. Two
/// parts of 20 mm can stand there.
#[test]
fn a_part_that_was_cut_is_one_part_where_it_reaches_the_copy() {
    use StockSource::{FromPrevious, Own};
    let second = Some(40.001);
    for (cut, two, three, turned, want) in [
        (Cut::OneSide, Own, Own, false, None),
        (Cut::Narrow, Own, Own, false, second),
        (Cut::OneSide, Own, FromPrevious, false, None),
        (Cut::Narrow, Own, FromPrevious, false, second),
        (Cut::OneSide, FromPrevious, Own, false, None),
        (Cut::Narrow, FromPrevious, Own, false, second),
        // Setup2 is turned over, and Setup3 is back in the first hold with its own stock. That is a new block, and it is uncut.
        (Cut::Narrow, Own, Own, true, None),
        (Cut::Narrow, FromPrevious, Own, true, None),
    ] {
        let what = format!("{cut:?}, Setup2 {two:?}, Setup3 {three:?}, turned {turned}");
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        trims(&mut d, cut, "Mill");
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        if turned {
            for (setup, turn) in [("Setup2", 180.0), ("Setup3", 0.0)] {
                if let Ok(command) = AlignPartToSetup::angles(w, setup, [turn, 0.0, 0.0]) {
                    d.history.execute(w, command);
                }
            }
        }
        for (setup, from) in [("Setup2", two), ("Setup3", three)] {
            stock_from(&mut d, setup, from);
            if from == Own {
                d.activate(setup);
                d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
            }
        }
        assert_eq!(disc_in_setup3(&mut d), (want, want), "{what}");
    }
}

/// The active setup cuts the block of 100 x 40 with `tool`.
fn trims(d: &mut Doc, cut: Cut, tool: &str) {
    for (name, y) in [("Trim", -17.5), ("Trim2", 17.5)].into_iter().take(if cut == Cut::Narrow { 2 } else { 1 }) {
        let mut slot = slot_across(y, 60.0);
        if let OpParams::Slot { width, bottom_z, .. } = &mut slot {
            (*width, *bottom_z) = (15.0, Height::fixed(0.0));
        }
        d.add(name, tool, SrcRef::Stock, slot);
    }
}

/// The slot `name` in the active setup, with a copy 20.001 beside it.
fn two_slots(d: &mut Doc, name: &str) {
    d.add(name, "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 20.001 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[name.to_owned()]).expect("folder"));
    d.generate(name);
}

/// The top that the disc in Setup3 is held for, by Generate and by the live read, with [`two_slots`] ahead of it there.
fn disc_in_setup3(d: &mut Doc) -> (Option<f64>, Option<f64>) {
    d.activate("Setup3");
    two_slots(d, "Slot");
    tilted_disc(d, 30.0);
    let read = |z: Option<f64>| z.map(|z| (z * 1e3).round() / 1e3);
    (read(verdict(d, "Disc").0), read(live(d, "Disc")))
}

/// On the machine with the tilting head: the disc in Setup3 is held under a second block, also by the post.
fn held_in_setup3(what: &str, mut d: Doc, ahead: &[&str]) {
    let w = &d.world;
    let machine = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tilthead.mch");
    d.history.execute(w, LoadMachine::from_file(w, std::path::Path::new(machine)).expect("machine"));
    disc_in_setup3(&mut d);
    // The slot of Setup3 can show a new block to each cut ahead of it.
    ahead.iter().chain(&["Slot", "Disc"]).for_each(|op| d.generate(op));
    held(what, &d, "Disc", 40.001);
    assert_eq!(live(&d, "Disc").map(|z| (z * 1e3).round() / 1e3), Some(40.001), "{what}: the live read");
}

fn with_setup3() -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    d
}

/// Two setups have a slot at the two places. In the first one the block is 40 wide there, so its places are on one block. Then it is cut to
/// 20, and two of those can stand at the places of the second one. A proof of one of the two is no proof of the other.
#[test]
fn a_place_that_two_setups_show_needs_the_proof_of_each() {
    // With an own stock of Setup2, a cut of Setup1 is behind it. Without, Setup2 can turn the part over, and Setup3 turns it back.
    for (own, first_on, over) in [(false, false, false), (false, true, false), (false, true, true), (true, false, false), (true, true, false)] {
        let mut d = with_setup3();
        d.activate("Setup1");
        if own {
            d.add("First", "Mill", SrcRef::Stock, slot_across(0.0, 10.0));
            stock_from(&mut d, "Setup2", StockSource::Own);
            d.activate("Setup2");
            d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        } else {
            stock_from(&mut d, "Setup2", StockSource::FromPrevious);
        }
        two_slots(&mut d, "Before");
        if !first_on {
            switch_of(&mut d, "Before", 2, false);
            d.generate("Before");
        }
        trims(&mut d, Cut::Narrow, "Mill");
        if over {
            let w = &d.world;
            d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [180.0, 0.0, 0.0]).expect("turn"));
            if let Ok(back) = AlignPartToSetup::angles(w, "Setup3", [0.0; 3]) {
                d.history.execute(w, back);
            }
        }
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        let ahead = if own { &["First", "Before", "Trim", "Trim2"][..] } else { &["Before", "Trim", "Trim2"] };
        let what = format!("Setup2 has its own stock: {own}, the first slot has copy 2: {first_on}, turned over between: {over}");
        held_in_setup3(&what, d, ahead);
    }
}

/// Setup1 has no operation, so the program does not start on its block: the first one is that of Setup2. The way back ends there.
#[test]
fn the_block_of_an_empty_first_setup_proves_nothing() {
    for (empty, cut, second) in [(200.0, Cut::Narrow, true), (19.0, Cut::OneSide, false)] {
        let mut d = with_setup3();
        d.activate("Setup1");
        d.declare(StockShape::Box { dx: 100.0, dy: empty, dz: 30.0 });
        for setup in ["Setup2", "Setup3"] {
            stock_from(&mut d, setup, StockSource::Own);
            d.activate(setup);
            d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        }
        d.activate("Setup2");
        trims(&mut d, cut, "Mill");
        let what = format!("the empty setup has a block {empty} wide");
        if second {
            held_in_setup3(&what, d, &["Trim", "Trim2"]);
        } else {
            // The cut of one side goes into the model, so nothing posts here.
            assert_eq!(disc_in_setup3(&mut d), (None, None), "{what}");
        }
    }
}

/// Setup1 cuts one side, Setup2 has the slot and its own stock in the same hold, and Setup3 is turned a quarter about X. The copies of the
/// slot are above each other along its tool. Copy 2 is on the plate, and copy 3 is past its end.
#[test]
fn the_copies_on_one_plate_are_no_second_one_in_a_turned_setup() {
    for (copy_3, hit) in [(false, false), (true, true)] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        let mut slot = slot_across(-17.5, 60.0);
        if let OpParams::Slot { width, .. } = &mut slot {
            *width = 15.0;
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
        stock_from(&mut d, "Setup2", StockSource::Own);
        d.activate("Setup2");
        d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
        if !copy_3 {
            switch_of(&mut d, "Slot", 3, false);
        }
        d.generate("Slot");
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        let (mut d, top) = drilled_in(d, "Setup3", -90.0, 10.0, false);
        // The block of copy 3 is new to the first cut.
        ["Trim", "Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        if hit {
            held("copy 3", &d, "Drill1", top + 40.002);
        } else {
            posts("copy 2", &d, "Drill1");
        }
    }
}
