//! #9722: a stock that is made from a model (a casting) names that model, and not the
//! part in it. So an operation on the casting asks for a review when the part in it
//! moves, gets a tag or loses it in a turned setup, or stands still while the casting
//! turns or moves.
//! Provenance: the table of the issue, over the job of `turn_fixture_casting`.
use super::turn_fixture_casting::{SHIFT, casting, program, vise};
use super::version_places::own_notes;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ImportFixture, MarkOperationReviewed, MoveModel, TagFixture, UntagFixture};

pub(super) const HALF: [f64; 3] = [0.0, 0.0, 180.0];

/// The Slot goes down to `z`: Z6 is above the plate, and Z2 is 3 mm into it.
pub(super) fn floor(world: &World, z: f64) {
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    let OpParams::Slot { bottom_z, .. } = &mut op.params else { panic!("expected Slot") };
    *bottom_z = Height::fixed(z);
    e.entity_view(world).set(op);
}

fn turn(world: &World, h: &mut History) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", HALF).expect("turn Setup1"));
}

pub(super) fn tag(world: &World, h: &mut History) {
    h.execute(world, TagFixture::new(world, "part", Some("Setup2")).expect("the jaw of Setup2"));
}

fn untag(world: &World, h: &mut History) {
    h.execute(world, UntagFixture::new(world, "part").expect("no jaw"));
}

fn shift(world: &World, h: &mut History, name: &str) {
    h.execute(world, MoveModel::new(world, name, SHIFT).expect("move"));
}

/// A review of what came before, so that only the next change is read.
pub(super) fn reviewed(world: &World, h: &mut History) {
    if !own_notes(world, "Slot").is_empty() {
        h.execute(world, MarkOperationReviewed::new(world, "Slot").expect("review"));
    }
    assert!(own_notes(world, "Slot").is_empty());
}

type Step = fn(&World, &mut History);

/// Each row of the issue, at the two floors, and the move of the casting itself.
#[test]
fn a_change_of_a_body_in_a_casting_holds_the_operation_on_that_stock() {
    let none: Step = |_, _| {};
    let rows: [(&str, Step, Step); 6] = [
        ("move of the part", none, |w, h| shift(w, h, "part")),
        ("tag in a turned setup", turn, tag),
        ("untag in a turned setup", |w, h| { turn(w, h); tag(w, h) }, untag),
        ("turn of the setup beside a jaw", tag, turn),
        ("move of the casting round the part", none, |w, h| shift(w, h, "blank")),
        ("move of the casting round a jaw", tag, |w, h| shift(w, h, "blank")),
    ];
    let mut bad = Vec::new();
    for ((what, first, change), z) in rows.into_iter().flat_map(|r| [6.0, 2.0].map(|z| (r, z))) {
        let (world, mut h) = casting();
        floor(&world, z);
        first(&world, &mut h);
        reviewed(&world, &mut h);
        change(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let held = program(&world, &mut h).is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        // The path, then the change.
        let back = h.undo(&world) && h.undo(&world) && own_notes(&world, "Slot").is_empty();
        if said != [LOOSE] || !held || !back {
            bad.push(format!("{what}, Z{z}: {said:?}, held={held}, undo={back}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The part and the casting turn together, so the places go along with no question.
#[test]
fn a_turn_of_the_part_with_its_casting_asks_nothing() {
    let (world, mut h) = casting();
    let ends = |world: &World| {
        let op = model::operation_of(world, &model::find_by_name(world, "Slot").expect("op")).expect("params");
        let OpParams::Slot { a, b, .. } = op.params else { panic!("expected Slot") };
        [a.x, b.x].map(f64::round)
    };
    assert_eq!(ends(&world), [-34.0, -26.0]);
    turn(&world, &mut h);
    let [a, b] = ends(&world);
    assert!(own_notes(&world, "Slot").is_empty(), "the part turns with the casting");
    assert_eq!(a - b, 8.0, "the slot turned with them: {a}, {b}");
}

/// A body beside the casting, and an imported vise beside it or against it, are not
/// the part in it.
#[test]
fn a_body_that_is_not_in_the_casting_asks_nothing() {
    let (world, mut h) = casting();
    let away = Location { pos: Point3::new(320.0, 0.0, 0.0), ..SHIFT };
    h.execute(&world, MoveModel::new(&world, "next part", away).expect("the next part"));
    assert!(own_notes(&world, "Slot").is_empty(), "a body beside the casting");
    for gap in [0.0, 8.0] {
        let (world, mut h) = casting();
        let import = ImportModel::from_mesh("Vise", Mesh::from_facets(vise(gap, 50.0)));
        h.execute(&world, ImportFixture::new(&world, import, None).expect("the vise"));
        turn(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "gap {gap}: a turn of the setup beside the vise");
    }
}

/// The part in the casting moves between the copy of the operation and its paste.
#[test]
fn a_paste_after_a_move_of_the_part_in_a_casting_asks() {
    for moves in [false, true] {
        let (world, mut h) = casting();
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        if moves {
            shift(&world, &mut h, "part");
        }
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), moves, "{notes:?}");
    }
}

/// A setup turns between the copy and the paste, and a jaw in the casting stands still.
/// The review of the copied operation does not answer for the paste.
#[test]
fn a_paste_after_a_turn_beside_a_jaw_in_the_casting_asks() {
    for turns in [false, true] {
        let (world, mut h) = casting();
        tag(&world, &mut h);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        if turns {
            turn(&world, &mut h);
        }
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), turns, "{notes:?}");
    }
}
