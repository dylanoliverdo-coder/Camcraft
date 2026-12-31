//! #9809: a bar that Setup1 cut thin, and Setup2 with its own stock in the same hold, read by the two older readers of the copies: the program
//! ahead (#9212) and the rapids at a copy (#9319). Two parts of 40 mm can stand 45 apart, and two uncut bars of 60 mm cannot.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.
//!
//! Gate map (#9809): covers app::rest (one_part, on_the_table, copies, cut_reading), app::operation (rapid_copies, rapid_on_the_part).

use camcraft_app::commands::EditOperationParams;

use super::*;

#[path = "behind_at_a_copy_9809.rs"]
mod behind;
#[path = "one_block_or_two_9809.rs"]
mod one_or_two;
#[path = "stands_at_a_copy_9809.rs"]
mod stands;

/// The warnings of `op`, and what the post says of all files.
fn answer(d: &Doc, op: &str, what: &str) -> (Vec<Warning>, Result<(), String>) {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).map(|tp| tp.warnings.clone());
    // Windows permits no quotes in a file name.
    let what = what.replace('"', "");
    let out = std::env::temp_dir().join(format!("older-9809-{}-{what}.nc", std::process::id()));
    (tp.unwrap_or_default(), posting::post_mounts(&d.world, &out).map(|_| ()).map_err(|e| e.to_string()))
}

fn folder_of(d: &mut Doc, member: &str, count: u32, spacing: f64) {
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count, spacing };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
}

/// The hop of the first place goes along Y-45, at Z12 with its holder from Z24 on: through the middle of a second bar there. It is 5 mm
/// clear of the uncut first one.
fn low_hop(cut: Bar, kind: Option<&str>, from: StockSource) -> (Vec<Warning>, Result<(), String>) {
    answer(&low_hop_doc(cut, kind, from), "Drill1", &format!("hop-{cut:?}-{kind:?}-{from:?}"))
}

fn low_hop_doc(cut: Bar, kind: Option<&str>, from: StockSource) -> Doc {
    let mut d = bar_in_setup1(cut, kind);
    stock_from(&mut d, "Setup2", from);
    d.activate("Setup2");
    if from == StockSource::Own {
        d.declare(ROUND);
    }
    let _ = hop(&mut d, [(-61.0, -45.0), (61.0, -45.0)]);
    folder_of(&mut d, "Drill1", 2, 45.0);
    first_cuts(cut).iter().chain(&["Drill1"]).for_each(|op| d.generate(op));
    d
}

const BLOCK: StockShape = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };

/// A block of 100 x 40 x 30, or 20 wide after Setup1, and Setup2 with its stock `from` there. The model is 10 wide.
fn block(narrow: bool, from: StockSource) -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("the model"));
    let part = camcraft_app::geometry::cube(Point3::new(-50.0, -5.0, 0.0), Point3::new(50.0, 5.0, 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", part));
    if narrow {
        d.activate("Setup1");
        trims(&mut d, Cut::Narrow, "Mill");
    }
    stock_from(&mut d, "Setup2", from);
    d.activate("Setup2");
    if from == StockSource::Own {
        d.declare(BLOCK);
    }
    d
}

/// The cuts of Setup1 in [`block`].
fn trimmed_by(narrow: bool) -> &'static [&'static str] {
    if narrow { &["Trim", "Trim2"] } else { &[] }
}

/// "Drill1" with the first hole at `y`. It goes at rapid to Z12 and has its floor at Z8.
fn low_drill(d: &mut Doc, y: f64) {
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 8.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), drill(y, 12.0, 3.0)).expect("drill"));
}

/// The slot is at Y-12 and at Y-42, and the drill at Y-12, Y-27 and Y-42. Copy 2 of the drill is past the end of the uncut block, and in a
/// second one that is 20 wide.
fn beside_the_slots(narrow: bool, from: StockSource) -> Result<Vec<Warning>, String> {
    let mut d = block(narrow, from);
    let mut slot = slot_across(-12.0, 45.0);
    if let OpParams::Slot { bottom_z, .. } = &mut slot {
        *bottom_z = Height::fixed(10.0);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    folder_of(&mut d, "Slot", 2, 30.0);
    low_drill(&mut d, -12.0);
    folder_of(&mut d, "Drill1", 3, 15.0);
    trimmed_by(narrow).iter().chain(&["Slot"]).for_each(|op| d.generate(op));
    let made = GenerateOperation::new(&d.world, "Drill1").map_err(|e| e.to_string())?;
    d.history.execute(&d.world, made);
    let warnings = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path").warnings.clone();
    assert_eq!(posting::post_setup_unwritten(&d.world).is_err(), !warnings.is_empty(), "{warnings:?}");
    Ok(warnings)
}

/// The program ahead leaves the second block uncut under copy 2 of the drill. Beside an own stock Generate says so.
#[test]
fn a_copy_on_a_second_block_beside_the_slot_is_held_after_a_block_was_cut_narrow() {
    use StockSource::{FromPrevious, Own};
    for from in [Own, FromPrevious] {
        assert_eq!(beside_the_slots(false, from), Ok(vec![]), "{from:?}, not cut");
    }
    let why = beside_the_slots(true, Own).expect_err("own stock");
    assert!(why.contains("copy 2 of pattern folder 'Pattern2' is not cut as the first one") && why.contains("would cross uncut stock"), "{why}");
    assert_eq!(beside_the_slots(true, FromPrevious), Ok(vec![Warning::RapidInStock { at: 0 }, Warning::RapidInStock { at: 3 }]), "carried");
}

/// The two copies of the drill are 8 apart, so they are on the first part also when it is 20 wide. Copy 2 goes 1 mm past the slot at Y-27, where
/// only copy 2 of the other slot can show a block, 22 mm along Y-. It is ahead of the drill, or after it. Generate says so: it is
/// the answer of the program ahead, and not of the rapids.
#[test]
fn a_block_that_another_folder_shows_is_in_the_program_ahead_of_a_copy() {
    for other_first in [true, false] {
        for narrow in [false, true] {
            let mut d = block(narrow, StockSource::Own);
            let mut slot = slot_across(-16.0, 45.0);
            if let OpParams::Slot { bottom_z, .. } = &mut slot {
                *bottom_z = Height::fixed(10.0);
            }
            d.add("Slot", "Mill", SrcRef::Stock, slot);
            if other_first {
                d.add("Other", "Mill", SrcRef::Stock, slot_across(10.0, 45.0));
            }
            low_drill(&mut d, -16.0);
            if !other_first {
                d.add("Other", "Mill", SrcRef::Stock, slot_across(10.0, 45.0));
            }
            folder_of(&mut d, "Drill1", 2, 8.0);
            folder_of(&mut d, "Other", 2, 22.0);
            trimmed_by(narrow).iter().chain(&["Slot", "Other"]).for_each(|op| d.generate(op));
            let why = GenerateOperation::new(&d.world, "Drill1").map(|_| ()).map_err(|e| e.to_string());
            let what = format!("the other slot first: {other_first}, narrow: {narrow}: {why:?}");
            assert_eq!(why.is_err(), narrow, "{what}");
            assert!(why.err().is_none_or(|why| why.contains("is not cut as the first one")), "{what}");
        }
    }
}

/// The hop is in no folder and goes along Y-35. Only copy 2 of the slot, 30 mm along Y-, shows a block there: after Setup1 it stands from
/// Y-40 to Y-20. The uncut block ends at Y-20, 5 mm from the holder.
#[test]
fn a_hop_beside_a_block_of_another_folder_is_held_after_a_block_was_cut_narrow() {
    use StockSource::{FromPrevious, Own};
    for slot_first in [true, false] {
        for (from, narrow) in [(Own, false), (Own, true), (FromPrevious, false), (FromPrevious, true)] {
            let mut d = block(narrow, from);
            if slot_first {
                d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
            }
            let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
            if !slot_first {
                d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
            }
            folder_of(&mut d, "Slot", 2, 30.0);
            trimmed_by(narrow).iter().chain(&["Slot", "Drill1"]).for_each(|op| d.generate(op));
            let (warnings, posted) = answer(&d, "Drill1", &format!("other-{slot_first}-{from:?}-{narrow}"));
            let what = format!("the slot first: {slot_first}, {from:?}, narrow: {narrow}: {warnings:?}, {posted:?}");
            assert_eq!((!warnings.is_empty(), posted.is_err()), (narrow, narrow), "{what}");
            if narrow {
                assert!(d.fresh("Drill1"), "{what}");
                wider(&mut d, "Trim2");
                assert!(!d.fresh("Drill1"), "{what}: the block is wider now");
            }
        }
    }
}

/// The two cuts of Setup1 stop over the table. A bottom with the whole width is no second part 30 beside the first one, so the job posts, and
/// it stays up to date. With less than 0.1 mm of it nothing is proved.
#[test]
fn a_block_with_its_whole_bottom_is_one_block() {
    for (floor, one) in [(5.0, true), (0.11, true), (0.05, false)] {
        let mut d = block(true, StockSource::Own);
        for name in ["Trim", "Trim2"] {
            let w = &d.world;
            let mut params = model::operation_of(w, &model::find_by_name(w, name).expect("op")).expect("op").params;
            if let OpParams::Slot { bottom_z, .. } = &mut params {
                *bottom_z = Height::fixed(floor);
            }
            d.history.execute(w, EditOperationParams::new(w, name, params).expect("params"));
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
        folder_of(&mut d, "Slot", 2, 30.0);
        ["Trim", "Trim2", "Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        let (warnings, posted) = answer(&d, "Drill1", &format!("floor-{floor}"));
        assert_eq!((warnings.is_empty(), posted.is_ok()), (one, one), "{floor}: {warnings:?}, {posted:?}");
        wider(&mut d, "Trim2");
        assert_eq!(d.fresh("Drill1"), one, "{floor}: a cut over the bottom changes no verdict");
    }
}

/// The block has a T-slot in its top, and copy 2 of the other slot is 30 beside it: one block. In a carried stock these readings take no outer
/// bound of such a cut for a proof, so the job stays held as before #9809. Behind an own stock the whole bottom is the proof.
#[test]
fn an_undercut_in_a_carried_stock_is_no_proof_for_a_hop() {
    for from in [StockSource::FromPrevious, StockSource::Own] {
        let mut d = block(false, from);
        d.activate("Setup1");
        undercut(&mut d, 0.0, (30.0, 20.0), 14.0, 14.0);
        d.activate("Setup2");
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
        folder_of(&mut d, "Slot", 2, 30.0);
        ["Neck", "Under", "Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        let (warnings, posted) = answer(&d, "Drill1", &format!("undercut-{from:?}"));
        let held = from == StockSource::FromPrevious;
        assert_eq!((!warnings.is_empty(), posted.is_err()), (held, held), "{from:?}: {warnings:?}, {posted:?}");
    }
}

/// The slot `name` of Setup1 on the side of Y+ takes 3 mm less.
fn wider(d: &mut Doc, name: &str) {
    let w = &d.world;
    let e = model::find_by_name(w, name).expect("op");
    let mut params = model::operation_of(w, &e).expect("op").params;
    if let OpParams::Slot { width, .. } = &mut params {
        *width -= 3.0;
    }
    d.history.execute(w, EditOperationParams::new(w, name, params).expect("params"));
    d.generate(name);
}

/// The uncut shape of the own stock was the proof of one bar, and the program posted with its holder in the second one. A turned bar can stand
/// in a mill-turn only.
#[test]
fn a_hop_through_a_second_bar_is_held_after_a_bar_was_cut_thin() {
    use StockSource::{FromPrevious, Own};
    for (kind, from, cut, held) in [
        (None, Own, Bar::Milled, true),
        (Some("mill"), Own, Bar::Milled, true),
        (Some("mill"), Own, Bar::Whole, false),
        (Some("mill"), FromPrevious, Bar::Milled, true),
        (Some("mill"), FromPrevious, Bar::Whole, false),
        (Some("mill-turn"), Own, Bar::Milled, true),
        (Some("mill-turn"), Own, Bar::Turned, true),
        (Some("mill-turn"), Own, Bar::Whole, false),
    ] {
        let (warnings, posted) = low_hop(cut, kind, from);
        let what = format!("{kind:?}, {from:?}, {cut:?}: {posted:?}");
        // Beside an own stock the whole tool is read against the second bar, and with a carry the holder.
        let named = |w: &Warning| matches!(*w, Warning::ShankHit { at: 3, .. } | Warning::RapidInStock { at: 3 });
        assert_eq!(warnings.iter().filter(|w| named(w)).count(), usize::from(held), "{what}");
        assert_eq!(warnings.len(), usize::from(held), "{what}, {warnings:?}");
        assert_eq!(posted.is_err(), held, "{what}");
    }
}

/// The path of the hop in Setup2 was judged with what Setup1 left. So a wider or a thinner bar makes it out of date.
#[test]
fn a_cut_of_the_setup_before_is_in_the_stamp_of_the_hop() {
    let mut d = low_hop_doc(Bar::Milled, Some("mill"), StockSource::Own);
    assert!(d.fresh("Drill1"));
    wider(&mut d, "Flat2");
    assert!(!d.fresh("Drill1"), "the bar is wider now");
}

/// A tilted cut of Setup1 counts with the reach of its holder. The same path with a wider holder can take more of the part.
#[test]
fn the_holder_of_a_tilted_cut_of_the_setup_before_is_in_the_stamp_of_the_hop() {
    let mut d = block(true, StockSource::Own);
    d.activate("Setup1");
    tilted_disc(&mut d, 30.0);
    d.activate("Setup2");
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
    let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
    folder_of(&mut d, "Slot", 2, 30.0);
    ["Trim", "Trim2", "Disc", "Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
    assert!(d.fresh("Drill1"));
    let path = |d: &Doc| model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Disc").expect("op")).expect("path").path_sig();
    let before = path(&d);
    model::find_by_name(&d.world, "Short").expect("tool").entity_view(&d.world).get::<&mut ToolDef>(|t| t.tool.holder_d += 12.0);
    d.generate("Disc");
    assert_eq!(path(&d), before, "the same moves");
    assert!(!d.fresh("Drill1"), "a wider holder");
}

fn face_to(z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(55.0),
        cut_z: Height::fixed(z),
        top_z: None,
        stepdown: Some(4.0),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}
