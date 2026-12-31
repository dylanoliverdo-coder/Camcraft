//! Two orders of steps that a walk rarely meets: a spare vise beside a stock that nobody
//! knows, and a question to the user that waits on an operation.
//! Provenance: our own tests.

use super::*;

/// A vise at the side, with nothing in it, has no word on a turn: the stock that the
/// turned setup takes over then waits for an operation, and nobody needs it.
#[test]
fn a_spare_vise_does_not_stop_a_turn_whose_stock_is_not_known() {
    let (world, mut h) = bare(None, None, RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(27.0)).expect("an operation, not generated"));
    activate(&world, &mut h, "Setup2");
    let own = SetStock::new(&world, RAW, Location::default()).expect("its own stock");
    h.execute(&world, own);
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup2"), VisePlacement::At(at(400.0, 0.0, 0.0))).expect("at the side");
    let (name, was) = (cmd.name().to_owned(), at(400.0, 0.0, 0.0));
    h.execute(&world, cmd);
    assert!(vise_facts(&world, Some("Setup2")).iter().all(|f| f.spare), "{:?}", vise_facts(&world, Some("Setup2")));
    let turn = TurnInVise::new(&world, "Setup2", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turns over");
    assert!(turn.moved().is_empty() && turn.left() == [name.clone()]);
    h.execute(&world, turn);
    assert!(held_stock::standing(&world, Some("Setup2")).is_err(), "the stock is not known then");
    assert_eq!(model::transform_of(&world, &model::find_by_name(&world, &name).expect("there")), Some(was));
}

/// A question that waits for the user on an operation (a new version of the part, #8811)
/// is there after each step that a twin tried out, and after its undo.
#[test]
fn a_review_note_outlives_each_step() {
    let (world, mut h) = bare(None, None, RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(27.0)).expect("an operation"));
    let e = model::find_by_name(&world, "Top").expect("there");
    let mut meta = model::operation_meta_of(&world, &e);
    meta.needs_review.push("check the places".to_owned());
    e.entity_view(&world).set(meta);
    let asks = |what: &str| assert!(model::operation_meta_of(&world, &e).needs_review.contains(&"check the places".to_owned()), "{what}");
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    asks("a vise");
    let set = SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 60.0, dz: 29.0 }, Location::default()).expect("a stock");
    let step = StockInVise::new(&world, Some("Setup1"), set);
    assert_eq!(step.moved(), std::slice::from_ref(&name));
    h.execute(&world, step);
    asks("a stock");
    h.execute(&world, RaiseInVise::new(&world, Some("Setup1"), &name, 19.0).expect("raises"));
    asks("raised");
    h.execute(&world, TurnInVise::new(&world, "Setup1", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turns"));
    asks("turned");
    while h.undo(&world) && model::find_by_name(&world, &name).is_some() {
        asks("undone");
    }
}
