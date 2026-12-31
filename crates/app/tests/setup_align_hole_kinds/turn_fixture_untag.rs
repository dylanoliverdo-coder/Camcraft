//! #8877: an untag turns the body in a setup that holds the part turned. An
//! operation on the block can have been made for it, so the untag and a paste
//! after it ask. Provenance: the pre-reads of #9027, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw, toggle};
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, MarkOperationReviewed, MoveFixture, TagFixture, UntagFixture};
use camcraft_app::schema::{Operation, OperationMeta};

/// The jaw has a tag and lies in the block beside one part or two, so the block
/// names the one part or none. The untag turns the jaw away from the Slot. It
/// asks, also after the user confirmed the tag, and in a setup that takes the
/// block of the setup before it. A block made from the part asks too (#9722): it can
/// be a casting, and the jaw what is cut out of it. A clamp beside the block asks nothing.
#[test]
fn an_untag_asks_where_the_body_has_a_share_of_the_block() {
    for case in ["one part", "two parts", "confirmed", "carried", "made from the part"] {
        let deg = if case == "carried" { [0.0; 3] } else { TURNS[0] };
        let (world, mut h) = slot_on_a_jaw(case != "confirmed", deg, 0.0);
        let mut setup = "Setup1";
        match case {
            "two parts" => {
                let small = camcraft_app::geometry::cube(Point3::new(-2.0, -2.0, -2.0), Point3::new(2.0, 2.0, 2.0));
                h.execute(&world, ImportModel::from_mesh("small", small));
            }
            "carried" => {
                setup = "Setup2";
                h.execute(&world, AlignPartToSetup::angles(&world, setup, TURNS[0]).expect("turn Setup2"));
                assert!(camcraft_app::setup_stock::uses_carried_stock(&world, Some(setup)), "{case}");
                h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            }
            "made from the part" => {
                let shape = StockShape::FromModel { source: "part".into() };
                h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
            }
            _ => {}
        }
        let op = Operation { src: SrcRef::Stock, setup: Some(setup.into()), ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(op);
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        if case == "confirmed" {
            toggle(&world, &mut h);
            assert_eq!(notes(&world, "Cut"), [LOOSE], "{case}: the tag");
            h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        }
        let clamp = camcraft_app::geometry::cube(Point3::new(300.0, 0.0, 0.0), Point3::new(310.0, 10.0, 10.0));
        h.execute(&world, ImportModel::from_mesh("clamp", clamp));
        h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("tag the clamp"));
        h.execute(&world, UntagFixture::new(&world, "clamp").expect("untag the clamp"));
        h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("tag it again"));
        assert!(notes(&world, "Cut").is_empty(), "{case}: the clamp, {:?}", notes(&world, "Cut"));
        let before = ends(&op_of(&world, "Cut"));
        toggle(&world, &mut h);
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{case}");
        assert_eq!(ends(&op_of(&world, "Cut")), before, "{case}: no one move");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty(), "{case}: undo");
        assert!(h.redo(&world) && notes(&world, "Cut") == [LOOSE], "{case}: redo");
        assert!(posts(&world, &mut h).is_err(), "{case}: held");
    }
}

/// The copy was made while the jaw in the block had a tag. The untag turns the
/// jaw in the turned setup, so the paste asks. With no untag it asks nothing.
#[test]
fn a_paste_asks_after_an_untag_of_a_body_in_the_block() {
    for (untag, deg, to) in [(true, TURNS[0], "Setup1"), (true, TURNS[0], "Setup2"), (false, TURNS[0], "Setup1"), (true, [0.0; 3], "Setup1")] {
        let (world, mut h) = slot_on_a_jaw(true, deg, 0.0);
        let mut op = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        let places = Places::copy(&world, &op);
        if untag {
            toggle(&world, &mut h);
        }
        op.setup = Some(to.into());
        let mut said = Vec::new();
        places.place(&world, "Cut2", &mut op, &mut said).expect("place");
        assert_eq!(said.contains(&LOOSE.to_owned()), untag && deg != [0.0; 3], "untag={untag} {deg:?} to {to}: {said:?}");
    }
}

/// Setup2 takes the block of Setup1 and holds it turned. The jaw has a tag, so it
/// stands still: it is in the block as Setup2 holds it, and away from it as Setup1
/// does. The untag turns it away from the Slot of Setup2, and a paste after it goes
/// to the old place: both ask. With the jaw away from the block in the two setups
/// they ask nothing.
#[test]
fn an_untag_asks_where_only_the_turned_setup_holds_the_body_in_the_block() {
    let mut bad = Vec::new();
    let turns = [([0.0; 3], TURNS[0]), (TURNS[1], [0.0, 0.0, -90.0])];
    for ((first, second), away) in turns.into_iter().flat_map(|t| [(t, false), (t, true)]) {
        let (world, mut h) = slot_on_a_jaw(true, first, 0.0);
        // The part is 80 x 40. The block is 160 x 40 in Setup1, 40 x 160 in Setup2.
        let block = StockShape::Box { dx: 160.0, dy: 40.0, dz: 10.0 };
        let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, block, at).expect("stock"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", second).expect("turn Setup2"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        assert!(camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2")));
        // A quarter turn puts the jaw at X-10..10, Y30..60.
        let half = 0.5_f64.sqrt();
        let x = if away { 300.0 } else { 0.0 };
        let jaw = Location { pos: Point3::new(x, 0.0, 0.0), rot: [0.0, 0.0, half, half] };
        h.execute(&world, MoveFixture::new(&world, "jaw", jaw).expect("the jaw"));
        let mut op = Operation { src: SrcRef::Stock, setup: Some("Setup2".into()), ..op_of(&world, "Cut") };
        // The Slot is clear of the part, so no gouge check holds the post.
        let OpParams::Slot { a, b, .. } = &mut op.params else { panic!("expected Slot") };
        ((a.x, a.y), (b.x, b.y)) = ((x, 45.0), (x, 55.0));
        entity(&world, "Cut").entity_view(&world).set(op.clone());
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let (before, copy) = (ends(&op), Places::copy(&world, &op));
        toggle(&world, &mut h);
        let said = notes(&world, "Cut");
        let mut pasted = Vec::new();
        copy.place(&world, "Cut2", &mut op, &mut pasted).expect("place");
        let want: &[&str] = if away { &[] } else { &[LOOSE] };
        let stay = ends(&op_of(&world, "Cut")) == before;
        let back = h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        let post = posts(&world, &mut h);
        if !(said == want && pasted == want && stay && back && (away || post.is_err())) {
            bad.push(format!("Setup1 {first:?} Setup2 {second:?} away={away}: {said:?}, paste {pasted:?}, stay={stay} undo/redo={back} post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
