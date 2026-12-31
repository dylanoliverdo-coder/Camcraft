//! #9377: an operation in no folder cuts the first block only, in an earlier setup. The block that another folder shows still stands uncut,
//! so the first traverse goes over its whole height.
//! Provenance: our own synthetic fixtures, specced from the table in the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside), app::rest (declared_past).

use super::*;

/// "Trim" in Setup1, in no folder: it takes the first block down to `bottom`, over its whole length, `width` wide with the middle at `y`.
fn trim(d: &mut Doc, y: f64, width: f64, bottom: f64) {
    d.activate("Setup1");
    let mut slot = super::super::super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, bottom_z, .. } = &mut slot {
        (*a, *b, *w) = (Point2::new(-60.0, y), Point2::new(60.0, y), width);
        *bottom_z = Height::fixed(bottom);
    }
    d.add("Trim", "Mill", SrcRef::Stock, slot);
}

/// The model "part" is narrower, so the cut of [`turned`] leaves it whole.
fn narrow_part(d: &mut Doc) {
    d.activate("Setup2");
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("the part"));
    let part = camcraft_app::geometry::cube(Point3::new(-50.0, -9.0, 0.0), Point3::new(50.0, 20.0, 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", part));
}

/// The live read and Generate give the same top for `op`, to 0.001 mm.
fn both_read(what: &str, d: &Doc, op: &str, top: Option<f64>) {
    let round = |z: Option<f64>| z.map(|z| (z * 1e3).round() / 1e3);
    assert_eq!(round(live(d, op)), round(top), "{what}: the live read");
    assert_eq!(round(verdict(d, op).0), round(top), "{what}: Generate");
}

/// The job of the issue. With `cut`, the side at Y- is taken off the first block.
fn turned(cut: bool, copy_3: bool, over: f64, in_folder: bool) -> (Doc, f64) {
    let mut d = row_with(copy_3);
    if cut {
        narrow_part(&mut d);
        trim(&mut d, -17.5, 15.0, 0.0);
    }
    drilled(d, -90.0, over, in_folder)
}

/// The top of the first block is the one before the cut, in each row.
#[test]
fn a_cut_of_the_first_block_makes_the_second_one_no_lower() {
    for (cut, over, in_folder) in [(false, 35.0, false), (true, 35.0, false), (true, 10.0, false), (true, 35.0, true)] {
        let what = format!("a cut: {cut}, the clearance {over} over the top, in a folder: {in_folder}");
        let (d, top) = turned(cut, true, over, in_folder);
        both_read(&what, &d, "Drill1", Some(top + 40.002));
        held(&what, &d, "Drill1", top + 40.002);
    }
}

#[test]
fn a_clearance_over_the_uncut_second_block_posts_after_a_cut_of_the_first() {
    for (copy_3, over) in [(true, 45.0), (false, 35.0)] {
        posts(&format!("copy 3: {copy_3}, {over} over the top"), &turned(true, copy_3, over, false).0, "Drill1");
    }
}

/// Setup2 is as Setup1. The cut takes 10 mm off the top of the first block, and the second one, 60 mm along Y-, stands at 30.
/// The drill reads the model: on the Stock its own material is the uncut stock, so each case would be read at 30.
#[test]
fn a_cut_from_above_makes_the_second_block_no_lower() {
    for (copy_2, clearance, want) in [(true, 25.0, Some(30.0)), (true, 35.0, None), (false, 25.0, None)] {
        let mut d = slot_on(Doc::new(30.0, None), &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 60.0 });
        if !copy_2 {
            slot_copy(&mut d, 2, false);
        }
        trim(&mut d, 0.0, 50.0, 20.0);
        d.activate("Setup2");
        let w = &d.world;
        let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
        let mut params = drill(0.0, 23.0, 3.0);
        if let OpParams::Drill { clearance_z, top_z, holes, .. } = &mut params {
            (*clearance_z, *top_z) = (Height::fixed(clearance), Height::fixed(20.0));
            for (hole, x) in holes.iter_mut().zip([70.0, 85.0]) {
                (hole.xy.x, hole.entry_z, hole.floor_z) = (x, 20.0, 18.0);
            }
        }
        d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
        both_read(&format!("copy 2: {copy_2}, clearance {clearance}"), &d, "Drill1", want);
    }
}

/// The tool of the disc leans by 45 degrees to Y-, and the cut takes 10 mm off the top of the first block. The second one was read as that
/// low, so its far edge was at 56.570 and not at 63.641.
#[test]
fn a_cut_makes_the_second_block_no_lower_along_a_tilted_tool() {
    for (clearance, want) in [(60.0, Some((60.002 + 30.0) * std::f64::consts::FRAC_1_SQRT_2)), (70.0, None)] {
        let mut d = row_with(true);
        trim(&mut d, 0.0, 50.0, 20.0);
        d.activate("Setup2");
        let mut disc = disc_at(75.0, 0.0);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*tilt, *clearance_z) = (Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3] }), Height::fixed(clearance));
            (*retract_z, *top_z, *bottom_z) = (Some(Height::fixed(45.0)), Height::fixed(44.0), Height::fixed(41.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, disc);
        both_read(&format!("clearance {clearance}"), &d, "Disc", want);
    }
}

/// The table can stand at each angle. The far edge of copy 3 comes up to the length of (60.002, 30), and the cut takes 10 mm off the
/// top of the first block: the second one was read up to the length of (60.002, 20).
#[test]
fn a_cut_makes_the_second_block_no_smaller_on_a_tilting_table() {
    for (clearance, want) in [(65.0, Some(60.002_f64.hypot(30.0))), (80.0, None)] {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        let machine = camcraft_app::machine::parse_mch(TILTING_TABLE).expect("machine");
        d.history.execute(w, LoadMachine::new(w, "test-9377.mch".into(), Some(machine)).expect("machine"));
        for setup in ["Setup2", "Setup1"] {
            d.activate(setup);
            let w = &d.world;
            d.history.execute(w, SetWcsOrigin::new(w, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54 on the line"));
        }
        let mut d = slot_on(d, &PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 3, spacing: 20.001 });
        slot_copy(&mut d, 2, false);
        trim(&mut d, 0.0, 50.0, 20.0);
        d.activate("Setup2");
        tilted_disc(&mut d, clearance);
        both_read(&format!("clearance {clearance}"), &d, "Disc", want);
    }
}
