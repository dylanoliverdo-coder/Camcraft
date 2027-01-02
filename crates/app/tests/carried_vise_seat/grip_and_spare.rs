//! #9489 with #9536: a small grip and a spare pair of parallels in one vise. The pair with
//! no stock over its bars gives no height, and the small grip is a warning only. Neither
//! takes the word of the other away, and two small contacts make no silence.
//! Provenance: our own fixtures; the numbers are our own.

use super::super::own_model::in_two_pieces;
use super::super::own_moved::{moved, put as put_own};
use super::super::own_stock::{Job, VISE, hold, holds, own};
use super::*;

/// A pair of 60 mm with its bars 20 mm apart, `height` tall.
fn short_pair(height: f64) -> Accessory {
    Accessory::Parallels { height, thickness: 3.175, length: 60.0, spacing: 20.0 }
}

/// The words of all findings, each of them a warning on the vise.
fn warnings(world: &World) -> Vec<String> {
    let all = seat_check::findings(world);
    assert!(all.iter().all(|f| f.fixture == VISE && f.level == Level::Unchecked), "{all:?}");
    all.into_iter().map(|f| f.what).collect()
}

/// The block with its last 0.5 mm in the jaws: it stands from X 62, on the floor of the
/// vise or on a low pair (`bars`).
fn at_its_end(bars: bool) -> Job {
    let mut j = own(false);
    hold(&mut j, bars);
    moved(&mut j, 94.0, 0.0, 0.0);
    j
}

#[test]
fn a_higher_spare_pair_takes_no_word_from_a_small_grip() {
    // The seat is right, so nothing holds the post: the word on the small grip must be there.
    for bars in [false, true] {
        let mut j = at_its_end(bars);
        let before = warnings(&j.0);
        assert!(before.len() == 1 && before[0].contains("only 0.500 mm"), "{bars}: {before:?}");
        let floor = pose(&j.0, VISE).z;
        put_own(&mut j, &short_pair(35.0), at(0.0, 0.0, floor));
        assert_eq!(warnings(&j.0), before, "{bars}");
    }
}

#[test]
fn a_pair_with_a_small_rest_is_not_spare_beside_a_small_grip() {
    // The pair reaches 0.5 mm under the stock: it carries, so its height holds the post.
    let mut j = at_its_end(false);
    put_own(&mut j, &short_pair(10.0), at(32.5, 0.0, 0.0));
    let held = holds(&j.0);
    assert!(held.iter().any(|w| w.contains(VISE) && w.contains("10.000 mm under the top of the parallels")), "{held:?}");
}

#[test]
fn a_spare_pair_off_its_floor_is_held_beside_a_small_grip() {
    let mut j = at_its_end(false);
    put_own(&mut j, &short_pair(35.0), at(0.0, 0.0, 1.0));
    let held = holds(&j.0);
    assert!(held.len() == 1 && held[0].contains(VISE) && held[0].contains("1.000 mm off its floor"), "{held:?}");
}

#[test]
fn a_spare_pair_and_a_small_grip_hide_no_gap_that_is_only_known_to_a_cell() {
    // A model stock in two pieces, read to one grid cell, 0.5 mm over the floor and 0.8 mm in
    // the jaws. The pair is clear of it by more than a cell: the gap is over the floor.
    let mut j = in_two_pieces();
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    let x = 300.0 + 0.5 * p.jaw_width - 0.8;
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(x, 26.86, -0.5))).expect("vise"));
    let before = warnings(&j.0);
    put_own(&mut j, &short_pair(35.0), at(x, 0.0, -0.5));
    let said = warnings(&j.0);
    assert!(said.iter().any(|w| w.contains("Measured: ") && w.contains("0.500 mm over its floor")), "{said:?}");
    assert!(said.iter().any(|w| w.contains("only 0.800 mm")), "{said:?}");
    assert_eq!(said, before);
}
