//! The words of the hold on steel in a soft jaw (#10142), and its way out. The jobs that post
//! are in the suite `block_in_an_empty_vise`.
//! Provenance: our own fixtures.

use super::*;
use crate::accessory::jaw::JawSpec;
use crate::commands::{AccessoryPlacement, History, InsertAccessory};
use crate::geometry::quat_from_axis_angle;
use crate::seat_check::OFF_THE_STOCK;
use crate::world::new_world;

/// Two soft jaws with their faces at Y22 and Y-22, and `piece` with its frame at `pos`.
fn between(piece: &Accessory, (x, y, z): (f64, f64, f64)) -> World {
    let (world, mut h) = (new_world(), History::default());
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
    for (what, pos, deg) in [(&jaw, (0.0, 22.0, 0.0), 0.0), (&jaw, (0.0, -22.0, 0.0), 180.0_f64), (piece, (x, y, z), 0.0)] {
        let at = Location { pos: Point3::new(pos.0, pos.1, pos.2), rot: quat_from_axis_angle(2, deg.to_radians()) };
        let cmd = InsertAccessory::new(&world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        h.execute(&world, cmd);
    }
    world
}

fn asked(world: &World, mut out: Vec<Finding>) -> Vec<Finding> {
    judge(world, &mut out);
    out
}

/// The words for a piece in one jaw, and for one that is wider than the opening. The distance
/// takes it out of the two: a move out of the one jaw alone goes into the other.
#[test]
fn the_hold_names_the_piece_the_jaws_and_the_way_out() {
    let block = |width: f64| Accessory::Block { length: 40.0, width, height: 12.0 };
    let pair = Accessory::Parallels { height: 12.0, thickness: 6.0, length: 40.0, spacing: 52.0 };
    for (piece, y, words) in [
        (
            block(20.0),
            23.0,
            "it stands 11.000 mm in the soft jaw 'Soft jaw'. On the machine it cannot stand there: move it clear of the steel (the shortest way is 11.000 mm)",
        ),
        // Over the top of the jaws.
        (block(50.0), 0.0, "it stands 20.000 mm in the soft jaws 'Soft jaw' and 'Soft jaw (2)'."),
        // After 16 the one bar is out, and the jaw stands in the room between the two.
        (pair, 0.0, "they stand 16.000 mm in the soft jaws 'Soft jaw' and 'Soft jaw (2)'. On the machine they cannot stand there: move them clear"),
    ] {
        let found = asked(&between(&piece, (0.0, y, 0.0)), Vec::new());
        assert!(found.len() == 1 && found[0].what.starts_with(words), "{words}: {found:?}");
        assert!(found[0].level == Level::Hold && found[0].kind == "fixture_in_a_jaw" && !found[0].seats(), "{found:?}");
        assert!(!found[0].fixture.starts_with("Soft jaw"), "the hold is on the piece: {found:?}");
    }
    // The block that is wider than the opening, over the top of the jaws by that distance.
    assert!(asked(&between(&block(50.0), (0.0, 0.0, 20.0)), Vec::new()).is_empty());
    assert_eq!(asked(&between(&block(50.0), (0.0, 0.0, 19.9)), Vec::new()).len(), 1);
}

/// A setup that another rule holds gets no more words. A note, or a hold in another setup, does
/// not hide the piece.
#[test]
fn a_setup_that_is_held_already_keeps_its_words() {
    let world = between(&Accessory::Block { length: 40.0, width: 20.0, height: 12.0 }, (0.0, 23.0, 0.0));
    let said = |setup: &str, level: Level| vec![finding("Vise", setup, "", level, OFF_THE_STOCK, "a fault".into())];
    assert_eq!(asked(&world, said("", Level::Hold)), said("", Level::Hold));
    for other in [said("", Level::Note), said("", Level::Unchecked), said("Setup2", Level::Hold)] {
        let all = asked(&world, other.clone());
        assert!(all.len() == 2 && all[0] == other[0] && all[1].kind == "fixture_in_a_jaw", "{all:?}");
    }
}
