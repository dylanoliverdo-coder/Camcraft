//! #9871: a pitch typed in inches is a rounding step under the width of the part. The two finished parts counted as one plate, so the
//! part at copy 2 was not read, and a slot that runs into it posted.
//! Provenance: our own synthetic jobs, from the table of the issue.

use camcraft_app::commands::{EditPatternFolder, PatternEdit};
use camcraft_app::project;

use super::*;

#[path = "rounded_grid_9871.rs"]
mod rounded_grid;

/// 1.5748 in for a part of 40 mm.
const INCHES: f64 = 1.5748 * 25.4;
/// Two parts: the width, more than it, and less than it by no more than the rounding of a pitch (#9402).
const TWO_PARTS: [f64; 7] = [44.0, 40.001, 40.0, 40.0 - 1e-7, 1.574_803 * 25.4, INCHES, 40.0 - 0.0127];
/// One plate, as before.
const ONE_PLATE: [f64; 3] = [40.0 - 0.0128, 39.98, 39.9];
const LONG: Block = Block { long: 140.0, at: 42.0, top: TOP };

/// A part of 40 x 40 with a room that is open on its right side, or on its left one, and a slot that runs 4 mm out of it there.
fn slot(right: bool) -> (Mesh, Op) {
    let room = usize::from(right);
    let part = height_field(&[-20.0, 0.0, 20.0], &[-20.0, -6.0, 6.0, 20.0], |i, j| if (i, j) == (room, 1) { 16.0 } else { TOP });
    let mut o = mill(OpType::Slot, TOP, 16.0, false);
    if let OpParams::Slot { a, b, .. } = &mut o.p {
        let way = if right { 1.0 } else { -1.0 };
        (*a, *b) = (Point2::new(8.0 * way, 0.0), Point2::new(24.0 * way, 0.0));
    }
    (part, o)
}

fn job(right: bool, kind: &PatternKind) -> (World, History) {
    let (part, o) = slot(right);
    in_folder(LONG, part, &o, kind, PatternOrder::ByTool)
}

fn off(w: &World, h: &mut History, copy: u32) {
    h.execute(w, SetPatternInstanceEnabled::new(w, "Pattern1", copy, false).expect("a copy off"));
    generate(w, h, OP).expect("again");
}

/// The table of the issue.
#[test]
fn a_slot_into_the_next_part_is_held_at_a_rounded_pitch() {
    let at_40 = post(&job(true, &row(2, 40.0)).0).expect_err("held at 40 mm");
    for pitch in TWO_PARTS {
        let (w, _) = job(true, &row(2, pitch));
        held(&w, 1, 2, 2.0);
        if pitch <= 40.0 {
            assert_eq!(post(&w).expect_err("held"), at_40, "{pitch}: the words of 40 mm");
        }
    }
    for pitch in ONE_PLATE {
        post(&job(true, &row(2, pitch)).0).unwrap_or_else(|e| panic!("{pitch}, one plate: {e}"));
    }
}

/// The slot ends before the next part: nothing is refused at a pitch of two parts, and the path is the one of the job in no folder.
#[test]
fn parts_well_apart_post_the_path_of_the_first_place() {
    for pitch in [50.0, 60.0] {
        let (part, o) = slot(true);
        let (w, mut h) = world(LONG, part);
        let alone = add(&w, &mut h, OP, &o).expect("the path");
        let (w, _) = job(true, &row(2, pitch));
        assert_eq!(path_of(&w, OP).moves, alone.moves, "{pitch}");
        post(&w).unwrap_or_else(|e| panic!("{pitch}: {e}"));
    }
}

/// Copy 2 cuts into the part where it is drawn. With copy 1 off that part is not made, and the drawn plate is read as before: a longer
/// shift would hold less there.
#[test]
fn a_slot_into_the_drawn_part_is_held_at_a_rounded_pitch() {
    let at_40 = post(&job(false, &row(2, 40.0)).0).expect_err("held at 40 mm");
    for pitch in [INCHES, 40.0 - 0.0127] {
        let (w, mut h) = job(false, &row(2, pitch));
        held(&w, 2, 1, 2.0);
        assert_eq!(post(&w).expect_err("held"), at_40, "{pitch}: the words of 40 mm");
        off(&w, &mut h, 1);
        held_in_plate(&w, "copy 1 off");
    }
    held_in_plate(&job(false, &row(2, 39.9)).0, "39.9, one plate");
}

/// Two pitches of 0.787 in are 40 mm, less the rounding of each.
#[test]
fn the_rounding_of_each_pitch_counts() {
    for (pitch, two) in [(20.0, true), (0.787 * 25.4, true), (19.98, false)] {
        let (w, mut h) = job(true, &row(3, pitch));
        off(&w, &mut h, 2);
        if two {
            held(&w, 1, 3, 2.0);
        } else {
            post(&w).unwrap_or_else(|e| panic!("{pitch}, one plate: {e}"));
        }
    }
}

/// A folder of a different operation with a short pitch has nothing to do with the distance of these two parts.
#[test]
fn the_short_pitch_of_a_different_folder_decides_nothing_here() {
    let (w, mut h) = job(true, &row(2, 39.9));
    let mut far = mill(OpType::Slot, TOP, 16.0, false);
    if let OpParams::Slot { a, b, .. } = &mut far.p {
        (*a, *b) = (Point2::new(90.0, -5.0), Point2::new(100.0, -5.0));
    }
    far.src = SrcRef::Stock;
    add(&w, &mut h, "Far", &far).expect("a slot in the stock past the parts");
    folder(&w, &mut h, &PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 5.0 }, &["Far"]);
    for name in [OP, "Far"] {
        generate(&w, &mut h, name).expect("again");
    }
    post(&w).expect("39.9 mm is one plate");
}

/// The pitch goes from 60 mm to 1.5748 in by the command of the panel. Undo, redo and a file do not get round the hold.
#[test]
fn undo_and_a_loaded_file_do_not_get_round_the_hold() {
    let (w, mut h) = job(true, &row(2, 60.0));
    let good = post(&w).expect("60 mm");
    let edit = PatternEdit { kind: Some(row(2, INCHES)), ..Default::default() };
    h.execute(&w, EditPatternFolder::new(&w, "Pattern1", &edit).expect("the pitch"));
    post(&w).expect_err("the pitch is edited");
    generate(&w, &mut h, OP).expect("again");
    held(&w, 1, 2, 2.0);
    let why = post(&w).expect_err("held");

    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("job.camproj");
    project::save(&w, &file).expect("saved");
    let loaded = new_world();
    project::load(&loaded, &file).expect("loaded");
    assert_eq!(status(&loaded, OP), OpStatus::Ok);
    assert_eq!(post(&loaded).expect_err("held after a load"), why);

    assert!(h.undo(&w) && h.undo(&w), "the path and the pitch");
    assert_eq!(post(&w).expect("60 mm again"), good);
    assert!(h.redo(&w), "the pitch");
    post(&w).expect_err("the pitch of 1.5748 in");
    assert!(h.redo(&w), "the path");
    assert_eq!(post(&w).expect_err("held after redo"), why);
}
