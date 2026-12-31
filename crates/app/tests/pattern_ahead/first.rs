//! A refusal of an operation in no folder stands when it is in a folder (#9212), whatever the copies have. Each row was let through by a
//! reading of the copies alone.
//! Provenance: our own tests, from the rows of a reading of this change.

use super::*;
use camcraft_app::operation::Tilt;

fn row(count: u32, spacing: f64) -> PatternKind {
    PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing }
}

/// The refusal in no folder, and the one in a folder with a second copy: the same words.
fn refused_in_both(w: &World, h: &mut History, put: impl Fn(&World, &mut History)) {
    let alone = generate(w, h, OP).expect_err("in no folder");
    put(w, h);
    let inside = generate(w, h, OP).expect_err("in a folder");
    assert_eq!(inside, alone);
}

/// The pilot at the first place is too narrow for the tap. The one at copy 2 is wider and less deep, so no hole is the same at each copy,
/// and the grid of 1 mm does not see 0.3 mm of wall.
#[test]
fn a_pilot_that_is_too_narrow_stays_refused() {
    let (w, mut h) = world(Block { long: 1023.0, at: 0.0, top: TOP }, part());
    for (name, d, x, tip) in [("A0", 4.4, 0.0, 4.0), (AHEAD, 5.0, APART, 5.0)] {
        let mut o = drill(d, &[x], (TOP, TOP, tip));
        o.tool.tip_angle = 180.0;
        add(&w, &mut h, name, &o).expect("a pilot");
    }
    let _ = add(&w, &mut h, OP, &tap());
    refused_in_both(&w, &mut h, |w, h| folder(w, h, &ROW, &[OP]));
}

/// The mill posts in the room of the first place, and copy 2 has no room. So the path is planned over the uncut stock: another path, that
/// posts too and is the one that the mill has with no room at all.
#[test]
fn a_path_that_posts_in_no_folder_is_planned_over_the_stock_of_the_copies() {
    let (what, top, ahead, o) = rows().into_iter().find(|r| r.0 == "Circular in a room").expect("the row");
    let b = Block { top, ..BLOCK };
    let (w, mut h, _, alone) = job(b, what, &ahead, &o);
    folder(&w, &mut h, &ROW, &[OP]);
    let path = generate(&w, &mut h, OP).expect("over the uncut stock");
    post(&w).expect("it posts");
    assert_ne!(path.moves, alone.moves);
    let (bare, mut h) = world(b, part());
    assert_eq!(path.moves, add(&bare, &mut h, OP, &o).expect("no room ahead").moves);
}

/// The drill has copy 1 off. Its other copies make the two holes of the tap. #9101 does not count them in no folder.
#[test]
fn a_hole_of_a_folder_with_copy_1_off_stays_refused() {
    let (w, mut h) = world(Block { long: 160.0, at: 0.0, top: TOP }, part());
    add(&w, &mut h, AHEAD, &drill(5.0, &[-APART], (TOP, TOP, 4.0))).expect("the drill");
    folder(&w, &mut h, &row(3, APART), &[AHEAD]);
    change(&w, AHEAD, |d| d.disabled_instances = vec![1]);
    generate(&w, &mut h, AHEAD).expect("copies 2 and 3");
    let _ = add(&w, &mut h, OP, &tap());
    refused_in_both(&w, &mut h, |w, h| folder(w, h, &ROW, &[OP]));
}

/// The R plane is under the top of the block at the first place, which is off. Copy 2 is beside the block.
#[test]
fn a_copy_beside_the_block_does_not_end_the_refusal_of_the_first_place() {
    let (w, mut h) = world(BLOCK, part());
    let _ = add(&w, &mut h, OP, &drill(5.0, &[0.0], (TOP - 4.0, TOP - 5.0, 5.0)));
    refused_in_both(&w, &mut h, |w, h| {
        folder(w, h, &ROW, &[OP]);
        change(w, OP, |d| d.disabled_instances = vec![1]);
    });
}

/// The two halves of Generate, which a caller can use without the command, give the same refusal.
#[test]
fn a_job_that_is_collected_and_run_by_hand_is_refused_too() {
    let (w, mut h) = world(Block { long: 160.0, at: 0.0, top: TOP }, part());
    add(&w, &mut h, AHEAD, &drill(5.0, &[-APART], (TOP, TOP, 4.0))).expect("the drill");
    folder(&w, &mut h, &row(3, APART), &[AHEAD]);
    change(&w, AHEAD, |d| d.disabled_instances = vec![1]);
    generate(&w, &mut h, AHEAD).expect("copies 2 and 3");
    let _ = add(&w, &mut h, OP, &tap());
    folder(&w, &mut h, &ROW, &[OP]);
    let op = model::operation_of(&w, &model::find_by_name(&w, OP).expect("op")).expect("operation");
    let by_hand = operation::collect_job(&w, &op, OP).and_then(operation::run_job).map(|_| ()).expect_err("no hole that counts");
    assert!(by_hand.to_string().contains("not drilled yet"), "{by_hand}");
}

/// The first hole of the tap is from a drill in no folder, and the one of its copy 2 is from copy 3 of a drill that also has copies at the
/// two places of the tap: when that copy goes off, the tap has no hole there and is out of date.
#[test]
fn a_copy_ahead_that_makes_a_hole_and_goes_off_makes_the_path_stale() {
    let (w, mut h) = world(Block { long: 160.0, at: 0.0, top: TOP }, part());
    add(&w, &mut h, "A0", &drill(5.0, &[0.0], (TOP, TOP, 4.0))).expect("the first place");
    add(&w, &mut h, AHEAD, &drill(5.0, &[-APART], (TOP, TOP, 4.0))).expect("the drill");
    folder(&w, &mut h, &row(3, APART), &[AHEAD]);
    generate(&w, &mut h, AHEAD).expect("three copies");
    add(&w, &mut h, OP, &tap()).expect("in no folder");
    folder(&w, &mut h, &ROW, &[OP]);
    generate(&w, &mut h, OP).expect("a hole at each copy");
    ["A0", AHEAD].iter().for_each(|n| drop(generate(&w, &mut h, n).expect("a drill reads the tap after it")));
    post(&w).expect("it posts");
    change(&w, AHEAD, |d| d.disabled_instances = vec![3]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    post(&w).expect_err("the old path is held");
    generate(&w, &mut h, OP).expect_err("copy 2 has no hole");
}

/// A tilted operation ahead: the stock cannot be read. That holds with more copies than are read one by one too.
#[test]
fn stock_that_cannot_be_read_stays_refused_with_many_copies() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let (w, mut h) = world(Block { long: 100.0, at: 0.0, top: 30.0 }, part());
    let mut side = mill(OpType::Circular, 11.0, 8.0, false);
    let y = lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y;
    if let OpParams::Circular { center, radius, clearance_z, retract_z, tilt, .. } = &mut side.p {
        (*center, *radius, *clearance_z, *retract_z, *tilt) = (Point2::new(80.0, y), 6.0, Height::fixed(55.0), Some(Height::fixed(16.0)), Some(lean));
    }
    side.src = SrcRef::Stock;
    add(&w, &mut h, "Side", &side).expect("the tilted operation");
    add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (30.0, 30.0, 6.0))).expect("the drill");
    let mut o = tap();
    if let OpParams::Drill { top_z, holes, .. } = &mut o.p {
        *top_z = Height::fixed(30.0);
        holes[0].entry_z = 30.0;
    }
    let _ = add(&w, &mut h, OP, &o);
    refused_in_both(&w, &mut h, |w, h| {
        folder(w, h, &row(257, 120.0), &[AHEAD, OP]);
        generate(w, h, AHEAD).expect("the drill");
    });
}
