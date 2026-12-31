//! #10010: an imported strap in the stock that Setup3 takes over, behind an own stock in the same hold. It is tagged
//! before the first cut, as a user sets up the vise and its clamps.
//! Provenance: our own fixtures.

use super::steel::strap;
use super::*;

/// A strap in the metal is held. One in the air that the cut of Setup1 left is held too, as before: the check reads
/// the uncut block of Setup2 for steel that no fit seats.
#[test]
fn a_strap_in_the_block_of_the_setup_between_is_held_as_before() {
    for mid in EACH.into_iter().filter(|m| *m != Mid::Probe) {
        for (bottom, metal) in [(-2.8, false), (1.0, true)] {
            // Under the part: Setup1 took 2 mm off there.
            let (world, mut h) = job_after(mid, |j| strap(j, "Setup3", [30.5, -5.0, bottom], [60.0, 5.0, bottom + 1.0]));
            outline(&world, &mut h, 12.5);
            let posted = posting::post_setup_unwritten(&world).err().map(|e| e.to_string());
            // With no block of its own in the air there, the cut is what stands.
            let air = matches!(mid, Mid::None | Mid::Faced | Mid::Cuts);
            assert_eq!(posted.is_some(), metal || !air, "{mid:?}, strap at Z {bottom}: {posted:?}");
            assert!(posted.is_none_or(|why| why.contains("strap") && why.contains("inside")), "{mid:?}");
        }
    }
}

/// The block of Setup2 is narrower than the part that Setup1 leaves: the clip takes nothing off beside it. The gate
/// read the narrow block only, and a strap in the metal beside it posted.
#[test]
fn a_strap_in_the_metal_beside_a_narrow_block_is_held() {
    let (world, mut h) = job_after(Mid::Copy, |j| strap(j, "Setup3", [30.5, -5.0, 5.0], [60.0, 5.0, 6.0]));
    activate(&world, &mut h, "Setup2");
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("a block"));
    activate(&world, &mut h, "Setup3");
    let body = setup_stock::incoming(&world, "Setup3").expect("a body");
    assert!(near(body.max[0], 32.0), "the metal is there: {body:?}");
    outline(&world, &mut h, 12.5);
    let why = posting::post_setup_unwritten(&world).expect_err("held").to_string();
    assert!(why.contains("fixture 'strap' stands inside the stock carried from setup 'Setup2'"), "{why}");
}

/// Only a probe is before the setup: the block is whole, and a strap in it is held.
#[test]
fn a_probe_makes_no_room_for_a_strap() {
    let (world, mut h) = job_after(Mid::Probe, |j| strap(j, "Setup3", [30.5, -5.0, 5.0], [60.0, 5.0, 6.0]));
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Top", true).expect("off"));
    assert!(holds(&world).iter().any(|f| f.fixture == "strap"), "{:?}", seat_check::findings(&world));
}

/// The part is turned over in Setup2 and back again in Setup3: that is the hold where it was cut. The gate read
/// no stock there, and a strap in the metal posted.
#[test]
fn a_strap_in_the_metal_is_held_where_the_part_comes_back_into_its_first_hold() {
    for (bottom, metal) in [(1.0, true), (27.2, false)] {
        let (world, mut h) = bare(None, None, RAW);
        h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("turn"));
        let mut j = (world, h);
        strap(&mut j, "Setup3", [30.5, -5.0, bottom], [60.0, 5.0, bottom + 1.0]);
        let (world, mut h) = j;
        activate(&world, &mut h, "Setup1");
        op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
        activate(&world, &mut h, "Setup3");
        assert!(near(low(&world), 0.0));
        op(&world, &mut h, "Second", SrcRef::Stock, face(27.0));
        let why = posting::post_setup_unwritten(&world).err().map(|e| e.to_string());
        if metal {
            assert!(why.as_ref().is_some_and(|w| w.contains("fixture 'strap' stands inside the stock carried from setup 'Setup2'")), "{why:?}");
        } else {
            assert!(why.is_none_or(|w| !w.contains("stands inside")), "a strap over the part");
        }
    }
}
