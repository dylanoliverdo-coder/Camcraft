//! #8877: the part is in the carried box, and the block of the setup is made from a
//! body that is a fixture now. A turn read the fixture only: the places stayed and the
//! program was posted. Provenance: the pre-reads of #9027, over the parent suite.
use super::*;

/// #8877: `other` has a tag, and the block of Setup2 is made from it. The plate is the
/// part in the carried box. With a third body the box names no part, so only the box
/// itself shows the plate. A turn of the setup turns the plate: the Slot goes along with
/// it and the user is asked, and so does a paste of the places from before the turn.
#[test]
fn a_turn_takes_the_part_in_the_carried_box_along_beside_a_tagged_block() {
    use camcraft_app::commands::SetSetupRelative;
    let ends = |world: &World| match cut(world).params {
        OpParams::Slot { a, b, .. } => [a, b],
        other => panic!("expected Slot, got {other:?}"),
    };
    let mut red = Vec::new();
    for (place, third, turned) in [(INSIDE, true, "Setup1"), (FAR, true, "Setup1"), (INSIDE, true, "Setup2"), (INSIDE, false, "Setup1")] {
        let (world, mut h) = left_over(false, "other", place);
        if third {
            import(&world, &mut h, "third", [400.0, 0.0, 0.0], [410.0, 10.0, 10.0]);
        }
        h.execute(&world, TagFixture::new(&world, "other", Some("Setup2")).expect("tag"));
        // Setup2 turns along with Setup1 from here.
        if turned == "Setup1" {
            h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0, 0.0, 90.0]).expect("link"));
        }
        // The tag and the link can ask. The user confirms them before the turn.
        if !notes(&world, "Cut").is_empty() {
            h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        }
        let part = || setup_align::pose_in(&world, &model::find_by_name(&world, "part").unwrap(), Some("Setup2")).expect("the plate");
        let (before, from, was) = (cut(&world), part(), ends(&world));
        let places = Places::copy(&world, &before);
        let to = if turned == "Setup1" { 90.0 } else { 180.0 };
        h.execute(&world, AlignPartToSetup::angles(&world, turned, [0.0, 0.0, to]).expect("turn"));
        let delta = setup_align::compose(part(), setup_align::inverse(from));
        let along = |now: [camcraft_app::geo2d::Point2; 2]| {
            now.iter().zip(was).all(|(now, was)| {
                let want = transform_point(Point3::new(was.x, was.y, 0.0), delta.pos, delta.rot);
                (now.x - want.x).hypot(now.y - want.y) < 1e-9
            })
        };
        assert!(!along(was), "the plate turned");
        let (goes, said) = (along(ends(&world)), notes(&world, "Cut"));
        let (mut op, mut pasted) = (before.clone(), Vec::new());
        places.place(&world, "Cut2", &mut op, &mut pasted).expect("a paste");
        let posted = posts(&world, &mut h);
        if !goes || said != [LOOSE] || pasted != [LOOSE] || !posted.as_ref().is_err_and(|why| why.contains(LOOSE)) {
            red.push(format!("other at {place:?}, third={third}, {turned} turns: goes along={goes}, {said:?}, paste {pasted:?}, posts={}, {:?}", posted.is_ok(), posted.err()));
        }
        while !notes(&world, "Cut").is_empty() {
            assert!(h.undo(&world), "undo");
        }
        assert!(cut(&world).params == before.params, "undo brings the places back");
    }
    assert!(red.is_empty(), "{} rows:\n{}", red.len(), red.join("\n"));
}

/// #8877: the plate is in the carried box of Setup2, and Setup3 has a block of its own,
/// made from the tagged `other`. The Slot cuts another body there. The two setups can
/// hold the part differently, so the places turn on the way, and the user is asked. A
/// turn back of Setup1 takes the Slot back and asks too.
#[test]
fn a_way_out_of_the_carried_box_to_the_block_of_the_fixture_asks() {
    use camcraft_app::commands::{SetOperationSetup, SetSetupRelative};
    use camcraft_app::setup_turn::TurnPivot;
    let mut red = Vec::new();
    for between in [0.0, 90.0] {
        let (world, mut h) = left_over(false, "other", INSIDE);
        import(&world, &mut h, "third", [-1.0, 3.0, -1.0], [1.0, 5.0, 1.0]);
        h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0, 0.0, between]).expect("link"));
        h.execute(&world, TagFixture::new(&world, "other", Some("Setup2")).expect("tag"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        activate(&world, &mut h, "Setup3");
        let block = StockShape::FromModel { source: "other".into() };
        h.execute(&world, SetStock::new(&world, block, Location::default()).expect("a block of its own"));
        activate(&world, &mut h, "Setup2");
        let checked = |h: &mut History| {
            if !notes(&world, "Cut").is_empty() {
                h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
            }
        };
        checked(&mut h);
        let start = cut(&world);
        h.execute(&world, AlignPartToSetup::turn(&world, "Setup1", [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).expect("turn"));
        assert!(cut(&world).params != start.params && notes(&world, "Cut") == [LOOSE], "between={between}: the turn");
        h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("its own stock"));
        checked(&mut h);
        let turned = cut(&world);
        let (places, mut op, mut pasted) = (Places::copy(&world, &turned), turned.clone(), Vec::new());
        op.setup = Some("Setup3".into());
        places.place(&world, "Cut2", &mut op, &mut pasted).expect("a paste");
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup3")).expect("Setup3"));
        let said = notes(&world, "Cut");
        if pasted != [LOOSE] || said != [LOOSE] {
            red.push(format!("between={between}: paste {pasted:?}, the change of the setup {said:?}, the Slot changed={}", cut(&world).params != turned.params));
        }
        assert!(h.undo(&world) && cut(&world).params == turned.params && notes(&world, "Cut").is_empty(), "between={between}: undo");
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0; 3]).expect("turn back"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "between={between}: the turn back");
        let (OpParams::Slot { a, .. }, OpParams::Slot { a: was, .. }) = (cut(&world).params, start.params) else { panic!("expected Slot") };
        assert!((a.x - was.x).hypot(a.y - was.y) < 1e-9, "between={between}: {a:?} is not back at {was:?}");
    }
    assert!(red.is_empty(), "{} rows:\n{}", red.len(), red.join("\n"));
}
