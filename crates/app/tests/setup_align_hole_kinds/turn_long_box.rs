//! #8952: a setup turns the part, and its box is long in X. The place of a body in the
//! document can be in that box when the setup holds the body out of it, and a file can
//! give one box to two setups that hold the body in different places.
//! Provenance: the rows of the reviews of the PR, over the plate of the parent suite.
use super::*;

const BOX: [f64; 3] = [300.0, 90.0, 10.0];
/// In the 10 mm hole at X20: it cuts stock and no part.
const IN_THE_HOLE: [f64; 4] = [19.5, 0.0, 20.5, 0.0];
/// 0.5 mm beside a second body at X100.
const BESIDE: [f64; 4] = [94.5, -1.0, 94.5, 1.0];

/// Setup1 with the long box, and Setup2, each with its turn about Z. The second body is
/// imported after the turns, because a setup turns about the centre of all the bodies.
/// With `one_box` Setup2 names the box of Setup1, as only a file can say it.
fn long_box(turns: [f64; 2], one_box: bool, other: [f64; 2]) -> (World, History) {
    let (world, mut h) = document(Case::Baked, a_slot().1);
    let turn = |h: &mut History, name: &str, angle: f64| {
        if angle != 0.0 {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, angle]).expect("turn the setup"));
        }
    };
    turn(&mut h, "Setup1", turns[0]);
    let shape = StockShape::Box { dx: BOX[0], dy: BOX[1], dz: BOX[2] };
    let under = Location { pos: Point3::new(0.0, 0.0, -HALF_T), ..Default::default() };
    h.execute(&world, SetStock::new(&world, shape, under).expect("a long box"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    activate(&world, &mut h, "Setup2");
    turn(&mut h, "Setup2", turns[1]);
    if one_box {
        let mut def = setup::def_of(&world, "Setup2").expect("Setup2");
        def.stock = setup::stock_entity_name(&world, Some("Setup1"));
        model::find_by_name(&world, "Setup2").expect("Setup2").entity_view(&world).set(def);
    }
    let [x, y] = other;
    import(&world, &mut h, "other", [x - 2.0, y - 2.0, -2.0], [x + 2.0, y + 2.0, 2.0]);
    (world, h)
}

/// `Cut` on the stock of the setup, from the first point to the second one.
fn slot(world: &World, h: &mut History, setup: &str, [ax, ay, bx, by]: [f64; 4]) {
    let (mut p, tool) = a_slot();
    let OpParams::Slot { a, b, .. } = &mut p else { panic!("expected Slot") };
    (a.x, a.y, b.x, b.y) = (ax, ay, bx, by);
    activate(world, h, setup);
    h.execute(world, CreateOperation::new(world, "Cut", tool, SrcRef::Stock, p).expect("create"));
}

/// The setup takes what is left, and has a block of its own made from the part.
fn block_of_the_part(world: &World, h: &mut History, setup: &str) {
    activate(world, h, setup);
    let block = StockShape::FromModel { source: "part".into() };
    h.execute(world, SetStock::new(world, block, Location::default()).expect("a block of its own"));
    if !camcraft_app::setup_stock::uses_carried_stock(world, Some(setup)) {
        h.execute(world, SetSetupStockSource::new(world, setup, StockSource::FromPrevious).expect("what is left"));
    }
}

/// The part left the box, and the user confirmed it: the block says nothing of what is
/// cut from now on.
fn a_second_move_asks_and_takes_nothing_along(world: &World, h: &mut History, x: f64) {
    h.execute(world, MarkOperationReviewed::new(world, "Cut").expect("checked"));
    let there = cut(world).params;
    h.execute(world, MoveModel::new(world, "part", at(x + 1.0, 0.0)).expect("a second move"));
    assert_eq!(notes(world, "Cut"), [LOOSE], "X{x}: the second move");
    assert!(cut(world).params == there, "X{x}: nothing shows where the places go");
}

/// X100 of the document is Y100 in Setup1, out of the box.
#[test]
fn the_part_asks_when_it_leaves_the_box_of_a_turned_setup() {
    for (x, out) in [(0.2, false), (30.0, false), (100.0, true), (250.0, true)] {
        let (world, mut h) = long_box([90.0, 0.0], false, [600.0, 0.0]);
        block_of_the_part(&world, &mut h, "Setup2");
        slot(&world, &mut h, "Setup2", IN_THE_HOLE);
        posts(&world, &mut h).unwrap_or_else(|why| panic!("X{x}: before the move: {why}"));
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "part", at(x, 0.0)).expect("move"));
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(out)], "X{x}");
        assert!(cut(&world) != before, "X{x}: the places go along");
        if out {
            assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "X{x}: held");
            a_second_move_asks_and_takes_nothing_along(&world, &mut h, x);
        }
    }
}

/// The second body is in the box at its place in the document only, or only as Setup1
/// turns it. In the first case no place of the operation can be on it.
#[test]
fn a_second_body_asks_where_the_turned_setup_holds_it_in_the_box() {
    for (other, asks) in [([100.0, 0.0], false), ([0.0, 100.0], true)] {
        for x in [0.2, 3.0] {
            let row = format!("other at {other:?}, X{x}");
            let (world, mut h) = long_box([90.0, 0.0], false, other);
            block_of_the_part(&world, &mut h, "Setup2");
            slot(&world, &mut h, "Setup2", IN_THE_HOLE);
            posts(&world, &mut h).unwrap_or_else(|why| panic!("{row}: before the move: {why}"));
            h.execute(&world, MoveModel::new(&world, "other", at(x, 0.0)).expect("move"));
            assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(asks)], "{row}");
            assert_eq!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), asks, "{row}: held");
        }
    }
}

/// Two setups name one box, and only one of them holds the second body in it. The
/// operation is in that setup, so the move asks. The other setup does not hide it.
#[test]
fn a_body_in_the_box_of_two_setups_asks_as_each_of_them_holds_it() {
    let rows = [
        ([0.0, 90.0], "Setup1", [100.0, 0.0], IN_THE_HOLE, 0.2),
        ([0.0, 90.0], "Setup1", [100.0, 0.0], IN_THE_HOLE, 4.0),
        ([0.0, 90.0], "Setup1", [100.0, 0.0], BESIDE, 0.2),
        ([0.0, 90.0], "Setup1", [100.0, 0.0], BESIDE, -4.0),
        ([0.0, 90.0], "Setup1", [100.0, 0.0], BESIDE, -20.0),
        ([90.0, 0.0], "Setup2", [100.0, 0.0], IN_THE_HOLE, 0.2),
        ([45.0, 90.0], "Setup2", [0.0, 100.0], IN_THE_HOLE, 0.2),
    ];
    for (turns, setup, other, places, x) in rows {
        let row = format!("turns {turns:?}, the slot of {setup} at {places:?}, X{x}");
        let (world, mut h) = long_box(turns, true, other);
        slot(&world, &mut h, setup, places);
        if setup == "Setup1" {
            posts(&world, &mut h).unwrap_or_else(|why| panic!("{row}: before the move: {why}"));
        }
        let before = cut(&world).params;
        h.execute(&world, MoveModel::new(&world, "other", at(x, 0.0)).expect("move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}");
        assert!(cut(&world).params == before, "{row}: the places stay");
        assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{row}: held");
    }
}

/// Setup3 takes what is left of one box that Setup1 and Setup2 name. The part leaves it
/// in the turned setup, and is still in it in the other one.
#[test]
fn a_part_that_leaves_the_box_of_one_of_two_setups_asks() {
    for turns in [[0.0, 90.0], [90.0, 0.0]] {
        let (world, mut h) = long_box(turns, true, [600.0, 0.0]);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        block_of_the_part(&world, &mut h, "Setup3");
        slot(&world, &mut h, "Setup3", IN_THE_HOLE);
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "part", at(100.0, 0.0)).expect("move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "turns {turns:?}");
        assert!(cut(&world) != before, "turns {turns:?}: the places go along");
        a_second_move_asks_and_takes_nothing_along(&world, &mut h, 100.0);
    }
}
