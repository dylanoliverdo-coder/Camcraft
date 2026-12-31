//! #8877: a link says which block a setup cuts (`setup_stock::implicit`). So a
//! link or an unlink can turn the block under a fixture that stands still. So can
//! the delete of the setup before it.
//! Provenance: the pre-reads of #9027 at `83993ceeb7` and `9391743490`, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw};
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteSetup, SetOperationSetup, SetSetupStockSource, SetSetupRelative};
use camcraft_app::schema::{Operation, OperationMeta};
use camcraft_app::setup_stock::{StockSource, uses_carried_stock};

/// Setup2 holds the part turned and takes the block of Setup1. The Slot is in
/// Setup3, or in Setup4 behind it, on a stock that is made from the jaw. The jaw
/// has a tag.
///
/// Each row: the setup of the Slot, the step that is read, how Setup3 holds the
/// part before it, the angles of the step, whether Setup3 takes a block after it,
/// and whether the block under the Slot turned.
#[test]
fn a_link_or_an_unlink_that_turns_the_carried_block_asks() {
    let still = [0.0; 3];
    let rows = [
        ("Setup3", "link", still, still, true, true),
        ("Setup3", "link", still, TURNS[1], true, true),
        ("Setup3", "link", TURNS[0], still, true, true),
        ("Setup3", "unlink", TURNS[0], still, false, true),
        ("Setup4", "link", still, still, true, true),
        // Setup4 is linked to Setup3 and turns along.
        ("Setup4", "link", still, TURNS[1], true, true),
        // Controls: Setup3 leaves the carried block for its own, which stands as
        // the jaw does. Setup3 takes the block of Setup1 as Setup1 holds it.
        ("Setup3", "turn", still, TURNS[0], false, false),
        ("Setup3", "link", still, [0.0, 0.0, -90.0], true, false),
    ];
    let mut bad = Vec::new();
    for (setup, way, first, deg, carried, asks) in rows {
        let row = format!("{setup} {way} {first:?} {deg:?}");
        let (world, mut h) = slot_on_a_jaw(true, still, 0.0);
        for _ in 0..2 {
            h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
        }
        for name in ["Setup1", "Setup2", "Setup3", "Setup4"] {
            h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            let shape = StockShape::FromModel { source: "jaw".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[0]).expect("turn Setup2"));
        if first != still {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", first).expect("turn Setup3"));
        }
        if way == "unlink" {
            h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", still).expect("link"));
        }
        if setup == "Setup4" {
            h.execute(&world, SetSetupRelative::link(&world, "Setup4", "Setup3", still).expect("link Setup4"));
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(setup)).expect("the setup"));
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let before = ends(&op_of(&world, "Cut"));
        match way {
            "link" => h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", deg).expect("link")),
            "unlink" => h.execute(&world, SetSetupRelative::unlink(&world, "Setup3").expect("unlink")),
            _ => h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", deg).expect("turn Setup3")),
        }
        assert_eq!(uses_carried_stock(&world, Some("Setup3")), carried, "{row}");
        let (got, said) = (ends(&op_of(&world, "Cut")), notes(&world, "Cut"));
        let want: &[&str] = if asks { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        let post = posts(&world, &mut h);
        if !(said == want && got == before && back && (!asks || post.is_err())) {
            bad.push(format!("{row}: {before:?} to {got:?}, {said:?}, undo/redo={back}, post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// All setups hold the part as modelled, and the Slot is on the own block of
/// Setup3, which is made from the jaw. A turn of Setup2 gives Setup3 the block of
/// Setup1, and a link gives it the block of Setup2. That block stands as before,
/// but it can be another one.
#[test]
fn a_turn_or_a_link_that_gives_a_setup_another_block_asks() {
    let mut bad = Vec::new();
    for (way, source) in ["turn", "link"].into_iter().flat_map(|w| ["part", "jaw"].map(|s| (w, s))) {
        let (world, mut h) = slot_on_a_jaw(true, [0.0; 3], 0.0);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        for (name, from) in [("Setup1", source), ("Setup2", source), ("Setup3", "jaw")] {
            h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            let shape = StockShape::FromModel { source: from.into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup3")).expect("Setup3"));
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let before = ends(&op_of(&world, "Cut"));
        assert!(!uses_carried_stock(&world, Some("Setup3")));
        if way == "turn" {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[0]).expect("turn Setup2"));
        } else {
            h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", [0.0; 3]).expect("link"));
        }
        assert!(uses_carried_stock(&world, Some("Setup3")), "{way} {source}");
        let (got, said) = (ends(&op_of(&world, "Cut")), notes(&world, "Cut"));
        let want: &[&str] = if source == "part" { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        let post = posts(&world, &mut h);
        if !(said == want && got == before && back && (want.is_empty() || post.is_err())) {
            bad.push(format!("{way}, block from the {source}: {before:?} to {got:?}, {said:?}, undo/redo={back}, post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2, Setup3 and Setup4 hold the part turned alike, and the Slot is in Setup4,
/// on its own block. A link of Setup4 to Setup2 says nothing while Setup3 is between
/// them. Without Setup3 it gives Setup4 the turned block of Setup1. With no link
/// Setup4 keeps its own block.
#[test]
fn a_delete_of_the_setup_between_a_link_and_its_parent_asks() {
    for linked in [true, false] {
        let (world, mut h) = slot_on_a_jaw(true, [0.0; 3], 0.0);
        for _ in 0..2 {
            h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
        }
        for name in ["Setup1", "Setup2", "Setup3", "Setup4"] {
            h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            let shape = StockShape::FromModel { source: "jaw".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        for name in ["Setup2", "Setup3", "Setup4"] {
            h.execute(&world, AlignPartToSetup::angles(&world, name, TURNS[0]).expect("turn"));
        }
        if linked {
            h.execute(&world, SetSetupRelative::link(&world, "Setup4", "Setup2", [0.0; 3]).expect("link"));
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup4")).expect("Setup4"));
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let before = ends(&op_of(&world, "Cut"));
        assert!(!uses_carried_stock(&world, Some("Setup4")), "linked={linked}: its own block");
        h.execute(&world, DeleteSetup::new(&world, "Setup3").expect("an empty setup"));
        assert_eq!(uses_carried_stock(&world, Some("Setup4")), linked);
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(linked)], "linked={linked}");
        assert_eq!(ends(&op_of(&world, "Cut")), before, "linked={linked}: the places stay");
        assert!(!linked || posts(&world, &mut h).is_err(), "held");
    }
}

/// An empty setup before Setup3 is deleted. The Slot is in Setup3, on a stock that is made
/// from the jaw. The jaw has a tag.
///
/// Each row: how Setup1, Setup2 and Setup3 hold the part, the setup that
/// has the pick "its own stock", the setup that is deleted, whether Setup3 takes a
/// block before and after it, and whether the block under the Slot turned.
#[test]
fn a_delete_of_a_setup_that_turns_the_carried_block_asks() {
    let (still, turned) = ([0.0; 3], TURNS[0]);
    let rows = [
        // Setup3 cuts its own block, and then the turned one of Setup1.
        ([still, turned, turned], None, "Setup2", false, true, true),
        // Setup3 cuts the turned block of Setup2, and then its own.
        ([still, turned, still], Some("Setup2"), "Setup2", true, false, true),
        // The block of Setup1, and then the one of Setup2: another turn.
        ([still, turned, TURNS[1]], None, "Setup1", true, true, true),
        // Controls: the block of Setup1 as Setup1 holds it, and then an equal one.
        ([still, turned, still], None, "Setup2", true, false, false),
        // The block of Setup2 in the two states.
        ([turned, turned, still], None, "Setup1", true, true, false),
        // Setup3 has its own stock, whatever stands before it.
        ([still, turned, turned], Some("Setup3"), "Setup2", false, false, false),
    ];
    let mut bad = Vec::new();
    for (holds, own, gone, takes, then, asks) in rows {
        let row = format!("{holds:?} own={own:?} without {gone}");
        let (world, mut h) = slot_on_a_jaw(true, still, 0.0);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        for name in ["Setup1", "Setup2", "Setup3"] {
            h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            let shape = StockShape::FromModel { source: "jaw".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        for (name, deg) in ["Setup1", "Setup2", "Setup3"].into_iter().zip(holds) {
            // Only a setup that takes a block now accepts this pick.
            if name == "Setup3" && let Some(own) = own {
                h.execute(&world, SetSetupStockSource::new(&world, own, StockSource::Own).expect("the stock pick"));
            }
            if deg != still {
                h.execute(&world, AlignPartToSetup::angles(&world, name, deg).expect("turn"));
            }
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup3")).expect("Setup3"));
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let before = ends(&op_of(&world, "Cut"));
        assert_eq!(uses_carried_stock(&world, Some("Setup3")), takes, "{row}");
        h.execute(&world, DeleteSetup::new(&world, gone).expect("an empty setup"));
        assert_eq!(uses_carried_stock(&world, Some("Setup3")), then, "{row}");
        let (got, said) = (ends(&op_of(&world, "Cut")), notes(&world, "Cut"));
        let want: &[&str] = if asks { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        let post = posts(&world, &mut h);
        if !(said == want && got == before && back && (!asks || post.is_err())) {
            bad.push(format!("{row}: {before:?} to {got:?}, {said:?}, undo/redo={back}, post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
