//! #9489 pre-read of comment 8269104278: a small grip takes no other word away, no part
//! of a contact counts twice, and no range of a jaw stops the program.
//! Provenance: our own fixtures; the numbers of the two ribs are the pre-read's.

use super::super::own_model::in_two_pieces;
use super::super::own_stock::{VISE, hold, own};
use super::super::own_moved::moved;
use super::*;

/// The words on `fixture`, each of them a warning.
fn words(world: &World, fixture: &str) -> Vec<String> {
    let all = seat_check::findings(world);
    assert!(all.iter().all(|f| f.fixture == fixture && f.level == Level::Unchecked), "{all:?}");
    all.into_iter().map(|f| f.what).collect()
}

#[test]
fn a_small_grip_does_not_hide_a_gap_that_is_only_known_to_a_cell() {
    // A model stock in two pieces is read to one grid cell. The fixture stands 0.5 mm
    // under it and has only the last 0.8 mm of it. `main` says the gap, and the small grip
    // is one more word.
    let mut j = in_two_pieces();
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    let to = at(300.0 + 0.5 * p.jaw_width - 0.8, 26.86, -0.5);
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(to)).expect("vise"));
    let said = words(&j.0, VISE);
    assert!(said.iter().any(|w| w.contains("Measured: ") && w.contains("0.500 mm over its floor")), "{said:?}");
    assert!(said.iter().any(|w| w.contains("only 0.800 mm")), "{said:?}");
}

#[test]
fn a_vise_with_a_small_grip_at_the_right_height_is_seated_already() {
    let mut j = own(false);
    hold(&mut j, false);
    moved(&mut j, 94.0, 0.0, 0.0);
    assert!(words(&j.0, VISE)[0].contains("only 0.500 mm"));
    let why = SeatFixture::new(&j.0, VISE).err().expect("nothing to seat").to_string();
    assert!(why.contains("stands at its stock already"), "{why}");
}

/// A block that stands on `ribs` (ranges in X) when it is turned over, faced in Setup1.
fn on_ribs(ribs: &[(f64, f64)]) -> (World, History) {
    let p = Point3::new;
    let mut boxes = vec![(p(-32.0, -26.86, 0.0), p(32.0, 26.86, 7.0))];
    boxes.extend(ribs.iter().map(|&(lo, hi)| (p(lo, -26.86, 6.0), p(hi, 26.86, 29.0))));
    let tris: Vec<Triangle> = boxes.iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect();
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    h.execute(&world, ImportModel::from_mesh("billet", Mesh::from_facets(tris)));
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"));
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    activate(&world, &mut h, "Setup2");
    (world, h)
}

#[test]
fn two_ribs_with_a_hair_between_them_count_one_time_each() {
    // 0.459 and 0.400 mm with 0.004 mm of air: 0.859 mm. The way back from the second
    // rib stepped over the air and counted the first rib again, so there was no word at
    // x 0.0 and 0.5. A step over the air can add the air itself: 0.863 mm.
    for x in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5] {
        let ribs = [(x, x + 0.459), (x + 0.463, x + 0.863)];
        let (world, mut h) = on_ribs(&ribs);
        let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some("Setup2"), VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        let said = words(&world, &name);
        assert!(said.len() == 1 && (said[0].contains("only 0.859 mm") || said[0].contains("only 0.863 mm")), "{x}: {said:?}");
    }
}

#[test]
fn a_nest_at_the_rim_of_its_jaw_gives_a_word_and_no_panic() {
    // A nest that misses its jaw has an empty floor, and no command lets it in. One that
    // reaches the jaw by a hair is read on a cut stock.
    let mut taken = 0;
    for deep in [-0.5, -1e-6, 1e-9, 1e-7, 6e-7, 1e-5, 1e-3, 0.05] {
        for clearance in [0.0, 1e-3, 0.3] {
            for x in [false, true] {
                let (a, b) = if x { ([50.0 - deep + clearance, -40.0], [90.0, 40.0]) } else { ([-32.0, 25.0 - deep + clearance], [32.0, 60.0]) };
                let shape = NestShape::Outline { loops: vec![vec![a, [b[0], a[1]], b, [a[0], b[1]]]] };
                let jaw = soft(20.0, Some(Nest { shape, depth: 10.0, clearance }));
                let (world, mut h) = job(false, Some(AlignPreset::FlipX));
                let to = if x { at(-50.0, -10.0, -10.0) } else { at(0.0, -25.0, -10.0) };
                let Ok(cmd) = InsertAccessory::new(&world, &jaw, Some("Setup2"), AccessoryPlacement::At(to)) else { continue };
                assert!(deep > 0.0, "a nest beside its jaw is refused: {deep}");
                let name = cmd.name().to_owned();
                h.execute(&world, cmd);
                taken += 1;
                let said = words(&world, &name);
                assert!(said.len() == 1 && said[0].contains(&format!("only {deep:.3} mm")), "{deep} {clearance} {x}: {said:?}");
            }
        }
    }
    assert!(taken >= 18, "{taken}");
}
