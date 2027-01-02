//! #8587: a grip that is still in the stock but very small gives a warning that
//! names the length. A bar that stands 0.5 mm into the jaws of a chuck, a block
//! that stands 0.05 mm between the jaws of a vise, and a block under the stock
//! with 0.8 mm of overlap each say their length. A warning does not hold the post.
//! Provenance: our own fixtures; the numbers are those of the issue.

use super::super::own_moved::moved;
use super::super::own_stock::{VISE, hold, own, stock};
use super::*;

#[test]
fn a_bar_that_stands_a_film_into_the_jaws_of_a_chuck_warns() {
    // The probe of the issue: a 20 mm bar, 79.5 mm down the bore of the chuck,
    // so 0.5 mm of it is still in the jaws.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, 0.0);
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_stock_that_moved_a_film_into_the_jaws_of_a_vise_warns() {
    // The probe of the issue: the 64 mm block moved 94.45 mm in X, so a 0.05 mm
    // sliver of it stands between the jaws of the 125 mm vise. The stock is not
    // cut, so the sliver is exact, and the vise judge is quiet today.
    let mut j = own(false);
    hold(&mut j, false);
    moved(&mut j, 94.45, 0.0, 0.0);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.050 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_block_under_the_stock_with_a_small_overlap_warns() {
    // The probe of the issue: a block under the stock with 0.8 mm of overlap.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &block(20.0), at(41.2, 0.0, -20.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.800 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&world));
    assert!(of(&world, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&world));
}

#[test]
fn a_bar_that_stands_barely_into_the_jaws_warns_or_is_refused() {
    // #9489 review, Class A and B: the jaws at 79.5 mm and a bar that stands
    // 0.010, 0.021 or 0.030 mm into them. The 0.010 mm bar is below the film
    // of the section at the jaws, so the document refuses it by name; the two
    // above the film each say their length.
    for (height, words) in [(79.510, ""), (79.521, "0.021"), (79.530, "0.030")] {
        let mut j = own(false);
        stock(&mut j, StockShape::Cylinder { diameter: 20.0, height }, 0.0);
        let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
        let a = Accessory::ThreeJawChuck(c.gripping(20.0));
        let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
        let name = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        if words.is_empty() {
            let held = of(&j.0, Level::Hold);
            assert!(held.len() == 1 && held[0].fixture == name && held[0].what.contains("in its jaws"), "{height}: {:?}", seat_check::findings(&j.0));
            assert!(of(&j.0, Level::Unchecked).is_empty(), "{height}: {:?}", seat_check::findings(&j.0));
        } else {
            let said = of(&j.0, Level::Unchecked);
            assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains(&format!("only {words} mm")) && said[0].what.contains("in its jaws"), "{height}: {:?}", seat_check::findings(&j.0));
            assert!(of(&j.0, Level::Hold).is_empty(), "{height}: {:?}", seat_check::findings(&j.0));
        }
    }
}

#[test]
fn a_film_of_overlap_under_a_block_is_not_silent() {
    // #9489 review, Class B at a carrier: a block whose top overlaps the stock
    // by 0.03 mm, one film above the touch law of the footprints
    // (`held_stock::overlap` takes one TOL or less of overlap as a touch, not
    // a support). Every overlap that stands as a support says its length; the
    // touch law itself is the older one and this change does not move it.
    let mut j = own(false);
    // The world of `own(false)` declares no setup: the block goes in with no
    // setup name, as the chucks above do (who_carries::put names "Setup2").
    let cmd = InsertAccessory::new(&j.0, &block(20.0), None, AccessoryPlacement::At(at(0.0, 36.83, -20.0))).expect("block");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.030 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_chuck_that_holds_the_part_hushes_a_small_overlap_under_it() {
    // #9489 review, SHOULD-FIX 2: a chuck holds the part, and a block under
    // the stock with a film of overlap says nothing: the overlap carries the
    // piece only where no holder holds it. The chuck reads 30 mm in its jaws,
    // far above the small limit.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, 0.0);
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 50.0))).expect("chuck");
    j.1.execute(&j.0, cmd);
    // No setup in the world of `own(false)`: the block goes in without a name.
    let cmd = InsertAccessory::new(&j.0, &block(20.0), None, AccessoryPlacement::At(at(0.0, 19.5, -20.0))).expect("block");
    j.1.execute(&j.0, cmd);
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_bar_in_a_four_jaw_chuck_or_a_collet_warns_the_same() {
    // #9489 review, Class A at every chuck: four jaws and a collet read the
    // same 0.5 mm film of stock as the three-jaw probe above. The collet
    // closes all round, on a jaw band one millimetre wide.
    for (kind, z) in [("four_jaw_chuck", 79.5), ("collet_chuck", 109.5)] {
        let mut j = own(false);
        stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, 0.0);
        let a = match Accessory::default_of(kind) {
            Some(Accessory::FourJawChuck(mut c)) => {
                // The default 20 mm jaw is exactly the width where four jaws
                // closed on a 20 mm grip meet each other (the jaws' law); a
                // narrower jaw closes on the same grip and reads it the same.
                c.jaw_width = 10.0;
                Accessory::FourJawChuck(c.gripping(20.0))
            }
            Some(Accessory::ColletChuck(c)) => Accessory::ColletChuck(c.gripping(20.0)),
            _ => panic!("chuck"),
        };
        let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, z))).expect("chuck");
        let name = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{kind}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{kind}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_small_grip_is_said_even_when_the_word_holds_the_post_back() {
    // #9489 review, SHOULD-FIX 3: a disc that stands over the seat hangs in
    // the jaws, and the user's word confirms the hang: the post stays held,
    // but the jaws still touch the stock, so the small grip still says its
    // length.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 0.5 }, 29.5);
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 0.0))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let held = of(&j.0, Level::Hold);
    assert!(held.len() == 1 && held[0].fixture == name && held[0].hang.is_some(), "{:?}", seat_check::findings(&j.0));
    let word = camcraft_app::commands::ConfirmHang::new(&j.0, &name).expect("the jaws hold it");
    j.1.execute(&j.0, word);
    assert!(of(&j.0, Level::Hold).is_empty(), "the word holds the post: {:?}", seat_check::findings(&j.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
}
