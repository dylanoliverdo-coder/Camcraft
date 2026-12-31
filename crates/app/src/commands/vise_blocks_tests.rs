//! Blocks of the user in a vise, or in its steel (#9669): what is said of the hold, and what
//! a step does. The stock is 100 x 60 x 30 at Z 0, the jaws are 40 high and run along X.
//! Provenance: our own tests.

use super::*;
use crate::commands::{ConfirmHang, TagFixture};
use crate::seat_check::Level;

/// A block 10 long and 10 high.
fn block(j: &mut Job, width: f64, to: Location) -> String {
    let cmd = InsertAccessory::new(&j.w, &Accessory::Block { length: 10.0, width, height: 10.0 }, j.setup, AccessoryPlacement::At(to)).expect("a block");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    name
}

/// The steps that would take the block along, or bring a second thing in, stop at it.
fn stops(j: &Job, v: &str, name: &str, words: &str) {
    let was = j.file();
    for why in [RaiseInVise::new(&j.w, j.setup, v, 5.0).err().map(|e| e.to_string()), j.turn([0.0, 0.0, 180.0]).err()] {
        let why = why.expect("refused");
        assert!(why.contains(&format!("'{name}' {words}")), "{why}");
    }
    assert!(StockInVise::new(&j.w, j.setup, j.block(100.0, 70.0)).moved().is_empty());
    assert_eq!(j.file(), was);
}

/// A stop on the vise floor beside the stock, upright or tilted, and clear of the jaws: it
/// carries nothing, and the stock lies on the vise floor as before.
#[test]
fn a_stop_beside_the_stock_carries_nothing() {
    for tilt in [0.0, 0.2] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let stop = block(&mut j, 10.0, Location { rot: quat_from_axis_angle(0, tilt), ..at(65.0, 0.0, 5.0 * tilt) });
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        let f = j.fact(&v);
        assert!(f.steel == [stop.clone()] && f.sunk.is_empty(), "{tilt}: {f:?}");
        assert_eq!(f.sound().map(|s| s.on.clone()), Some(On::Floor), "{tilt}: {f:?}");
        stops(&j, &v, &stop, "stands in");
    }
}

/// The part hangs in the jaws 10 mm over the vise floor by the word of the user, and a stop
/// 10 mm high stands beside it: the part does not lie on that stop.
#[test]
fn a_part_that_hangs_does_not_lie_on_the_stop_beside_it() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -10.0));
    block(&mut j, 10.0, at(65.0, 0.0, -10.0));
    j.h.execute(&j.w, ConfirmHang::new(&j.w, &v).expect("the word"));
    let f = j.fact(&v);
    assert!(f.found.is_empty() && f.seat.as_ref().map(|s| &s.on) == Some(&On::Hangs), "{f:?}");
}

/// A block beside the stock that reaches into the fixed jaw, or into the bed: no block can
/// stand there. Each is held by its words, the dead seat offers no step, and no line says that
/// the hold is right (#9674, #9721).
#[test]
fn no_good_word_with_a_block_in_the_steel_of_the_vise() {
    for (what, width, to, words, advice) in [
        ("a jaw", 40.0, at(65.0, 45.0, 0.0), "stands 35.000 mm in a jaw", "stand the block between the jaws"),
        ("the bed", 10.0, at(65.0, 0.0, -5.0), "stands 5.000 mm in the bed of the vise", "lift the block out of the bed of the vise"),
    ] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let name = block(&mut j, width, to);
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        let f = j.fact(&v);
        assert!(f.placed && f.seat.is_some(), "{what}: the input state: {f:?}");
        assert!(f.sunk == [name.clone()] && f.sound().is_none(), "{what}: {f:?}");
        // The vise, the block and the depth; first the block, then the height.
        let hold = f.found.iter().find(|s| s.fixture == v).expect("the hold on the vise");
        assert!(hold.level == Level::Hold && hold.what.contains(&format!("the block '{name}' {words}")), "{what}: {hold:?}");
        assert_eq!(hold.refusal.as_deref(), Some(advice), "{what}: {hold:?}");
        assert!(hold.steps.is_empty(), "{what}: the dead seat offers a step: {hold:?}");
        stops(&j, &v, &name, "stands in");
    }
}

/// A block that the user had put into the side of the stock, and a vise that is then placed
/// round it. The check has its word on the block, and holds the vise by its words too
/// (#9674, #9721): the stock stands low beside the block, and the block stands in a jaw. The
/// dead seat offers no step that moves the vise and the block down.
#[test]
fn no_good_word_beside_a_block_in_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let side = block(&mut j, 40.0, at(0.0, 45.0, 0.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let f = j.fact(&v);
    assert!(f.placed && f.seat.is_some() && f.steel == [side.clone()], "the input state: {f:?}");
    // The block's own finding stays (#9669).
    assert!(f.found.iter().any(|s| s.fixture == side), "{f:?}");
    // #9674, #9721: the hold on the vise, by its text: the block stands 35.000 mm in a jaw.
    // The dead seat offers no step that moves the vise and the block to the floor height,
    // because the jaws can not close after it either. First the block, then the height.
    let hold = f.found.iter().find(|s| s.fixture == v).expect("the hold on the vise");
    assert!(
        hold.what.contains(&side) && hold.what.contains("35.000 mm") && hold.what.contains("in a jaw"),
        "{hold:?}"
    );
    assert_eq!(hold.refusal.as_deref(), Some("stand the block between the jaws"), "{hold:?}");
    assert!(hold.steps.is_empty(), "the dead seat offers a step: {hold:?}");
    assert!(f.sound().is_none(), "{f:?}");
}

/// "Put the part in the vise" lifts a vise that is 4 mm too low. A stop that stands where the
/// floor goes stays there; one that stood on the low floor would stand in the bed then.
#[test]
fn a_seat_does_not_go_up_into_a_stop() {
    for (z, goes) in [(0.0, true), (-4.0, false)] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        j.place(&v, at(0.0, 30.0, -4.0));
        let stop = block(&mut j, 10.0, at(65.0, 0.0, z));
        let was = j.file();
        match SeatFixture::new(&j.w, &v) {
            Ok(seat) => {
                assert!(goes && seat.moved() == [v.clone()], "{z}: {:?}", seat.moved());
                j.h.execute(&j.w, seat);
                assert_eq!(j.fact(&v).sound().map(|s| s.on.clone()), Some(On::Floor), "{:?}", j.fact(&v));
            }
            Err(why) => {
                assert!(!goes && why.to_string().contains(&format!("in the space of '{stop}'")), "{z}: {why}");
                assert_eq!(j.file(), was);
            }
        }
    }
}

/// A stop is let into the bed of the vise, a block or steel of a file: it is not between the
/// jaws. A raise would take the vise down until it stands between them.
#[test]
fn a_raise_does_not_come_down_over_a_stop_in_the_bed() {
    for of_a_file in [false, true] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        let stop = if of_a_file {
            j.h.execute(&j.w, ImportModel::from_mesh("Stop", cube(Point3::new(60.0, -5.0, -14.0), Point3::new(70.0, 5.0, -4.0))));
            j.h.execute(&j.w, TagFixture::new(&j.w, "Stop", j.setup).expect("a fixture"));
            "Stop".to_owned()
        } else {
            block(&mut j, 10.0, at(65.0, 0.0, -14.0))
        };
        assert!(j.fact(&v).steel.is_empty() && Fit::stands(&j.w, &v), "the input state: {:?}", j.fact(&v));
        let was = j.file();
        let why = RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("over the stop").to_string();
        assert!(why.contains(&format!("'{stop}' would then stand between the jaws of '{v}'")), "{why}");
        assert_eq!(j.file(), was);
    }
}
