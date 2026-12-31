//! #9754: a move that brings a body into a stock made from a model (a casting) asks
//! for a review, as a move out of it does. The share of the body was read at the old
//! place only, so a body that came back to a different place gave no note.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{floor, reviewed, tag};
use super::turn_fixture_casting::{casting, program, vise};
use super::version_places::{own_notes, turned, update};
use super::version_places_stock::stock_from;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places, VERSION};
use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportFixture, MoveFixture, MoveModel, SetSetupStockSource, TagFixture};
use camcraft_app::setup_stock::StockSource;

fn at(x: f64, y: f64) -> Location {
    Location { pos: Point3::new(x, y, 0.0), rot: [0.0, 0.0, 0.0, 1.0] }
}

fn jaw_to(world: &World, h: &mut History, x: f64, y: f64) {
    h.execute(world, MoveFixture::new(world, "part", at(x, y)).expect("move the jaw"));
}

fn to(world: &World, h: &mut History, name: &str, x: f64, y: f64) {
    h.execute(world, MoveModel::new(world, name, at(x, y)).expect("move"));
}

fn turn(world: &World, h: &mut History, name: &str, angle: f64) {
    h.execute(world, AlignPartToSetup::angles(world, name, [0.0, 0.0, angle]).expect("turn the setup"));
}

fn half_turn(world: &World, h: &mut History) {
    turn(world, h, "Setup1", 180.0);
}

/// A jaw that is clear of the casting now, at the place where a turn of the setup puts
/// the casting. The setup can hold the part turned before that turn.
fn jaw_where_the_turn_goes(world: &World, h: &mut History, from: Option<f64>, angle: f64) {
    tag(world, h);
    let middle = || {
        let b = model::stock_world_aabb_for(world, Some("Setup1")).expect("the casting");
        ((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)
    };
    to(world, h, "blank", 0.0, 200.0);
    if let Some(from) = from {
        turn(world, h, "Setup1", from);
    }
    let old = middle();
    turn(world, h, "Setup1", angle);
    let new = middle();
    assert!(h.undo(world), "turn back");
    // The casting is 100 by 60, so it reaches 59 mm from its middle, and the jaw less.
    assert!((new.0 - old.0).hypot(new.1 - old.1) > 120.0, "clear of it: {old:?}, {new:?}");
    jaw_to(world, h, new.0, new.1);
}

type Step = fn(&World, &mut History);

/// The first step takes the body out of the casting, and the user confirms it. The
/// second one brings it in at a place that nobody confirmed.
#[test]
fn a_move_into_a_casting_holds_the_operation_on_that_stock() {
    let rows: [(&str, Step, Step); 7] = [
        ("jaw", |w, h| { tag(w, h); jaw_to(w, h, 0.0, 200.0) }, |w, h| jaw_to(w, h, 5.0, 0.0)),
        ("part", |w, h| to(w, h, "part", 0.0, 200.0), |w, h| to(w, h, "part", 5.0, 0.0)),
        ("a different part", |_, _| {}, |w, h| to(w, h, "next part", -300.0, 0.0)),
        ("casting onto the part", |w, h| to(w, h, "blank", 0.0, 200.0), |w, h| to(w, h, "blank", 5.0, 0.0)),
        ("casting onto a jaw", |w, h| { tag(w, h); to(w, h, "blank", 0.0, 200.0) }, |w, h| to(w, h, "blank", 5.0, 0.0)),
        ("turn of the setup onto a jaw", |w, h| jaw_where_the_turn_goes(w, h, None, 180.0), half_turn),
        ("second turn of the setup onto a jaw", |w, h| jaw_where_the_turn_goes(w, h, Some(37.0), 90.0), |w, h| turn(w, h, "Setup1", 90.0)),
    ];
    let mut bad = Vec::new();
    for ((what, out, into), z) in rows.into_iter().flat_map(|r| [6.0, 2.0].map(|z| (r, z))) {
        let (world, mut h) = casting();
        floor(&world, z);
        out(&world, &mut h);
        reviewed(&world, &mut h);
        into(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let result = program(&world, &mut h);
        let held = result.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        // The path, then the move.
        let back = h.undo(&world) && h.undo(&world) && own_notes(&world, "Slot").is_empty();
        if said != [LOOSE] || !held || !back {
            bad.push(format!("{what}, Z{z}: {said:?}, {}, undo={back}", result.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Out of the casting before the move and after it.
#[test]
fn a_move_beside_a_casting_asks_nothing() {
    let quiet: [(&str, Step, Step); 3] = [
        ("jaw", |w, h| { tag(w, h); jaw_to(w, h, 0.0, 200.0) }, |w, h| jaw_to(w, h, 5.0, 150.0)),
        ("part", |w, h| to(w, h, "part", 0.0, 200.0), |w, h| to(w, h, "part", 5.0, 150.0)),
        ("casting", |w, h| to(w, h, "blank", 0.0, 200.0), |w, h| to(w, h, "blank", 5.0, 150.0)),
    ];
    for (what, out, beside) in quiet {
        let (world, mut h) = casting();
        out(&world, &mut h);
        reviewed(&world, &mut h);
        beside(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "{what}");
    }
    // The jaws of a vise come up to the casting: the box is round it, the solids are not in it.
    let (world, mut h) = casting();
    let import = ImportModel::from_mesh("Vise", Mesh::from_facets(vise(0.0, 50.0)));
    h.execute(&world, ImportFixture::new(&world, import, None).expect("the vise"));
    for y in [300.0, 0.0] {
        h.execute(&world, MoveFixture::new(&world, "Vise", at(0.0, y)).expect("move the vise"));
        assert!(own_notes(&world, "Slot").is_empty(), "vise at Y{y}");
    }
}

/// A stock that is made from a jaw stands still with the other jaw in it.
#[test]
fn a_turn_of_the_setup_beside_two_jaws_asks_nothing() {
    let (world, mut h) = casting();
    tag(&world, &mut h);
    h.execute(&world, TagFixture::new(&world, "blank", Some("Setup2")).expect("the other jaw"));
    reviewed(&world, &mut h);
    half_turn(&world, &mut h);
    assert!(own_notes(&world, "Slot").is_empty(), "nothing under the slot moves");
}

/// The body comes into the casting between the copy of the operation and its paste.
#[test]
fn a_paste_after_a_move_into_the_casting_asks() {
    for (tagged, y) in [(true, 0.0), (false, 0.0), (true, 150.0), (false, 150.0)] {
        let (world, mut h) = casting();
        if tagged {
            tag(&world, &mut h);
        }
        let go = |h: &mut History, x, y| if tagged { jaw_to(&world, h, x, y) } else { to(&world, h, "part", x, y) };
        go(&mut h, 0.0, 200.0);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        go(&mut h, 5.0, y);
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), y == 0.0, "tagged={tagged}, Y{y}: {notes:?}");
    }
}

/// The same, and the paste goes into another setup with an equal casting at the same
/// place. The review of the copied operation does not answer for the pasted one. That
/// setup can hold the part turned: then its own stock is at another place.
#[test]
fn a_paste_into_a_setup_with_an_equal_casting_asks() {
    let bodies = [(true, 0.0), (false, 0.0), (true, 150.0), (false, 150.0)];
    for ((tagged, y), angle) in bodies.into_iter().flat_map(|b| [0.0, 90.0, 180.0].map(|a| (b, a))) {
        let (world, mut h) = casting();
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        if angle != 0.0 {
            turn(&world, &mut h, "Setup2", angle);
        }
        stock_from(&world, &mut h, "blank");
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        if tagged {
            h.execute(&world, TagFixture::new(&world, "part", Some("Setup3")).expect("the jaw of Setup3"));
        }
        let go = |h: &mut History, x, y| if tagged { jaw_to(&world, h, x, y) } else { to(&world, h, "part", x, y) };
        go(&mut h, 0.0, 200.0);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        go(&mut h, 5.0, y);
        op.setup = Some("Setup2".into());
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().filter(|n| *n == LOOSE).count(), usize::from(y == 0.0), "tagged={tagged}, Y{y}, Setup2 at {angle}: {notes:?}");
    }
}

/// Setup2 takes the casting from Setup1 and holds it turned, and the jaw stands still. It
/// is clear of the casting as Setup1 holds it. The jaw comes into the casting of Setup2,
/// or the turn of Setup2 puts the casting onto the jaw.
#[test]
fn a_jaw_in_a_casting_that_a_turned_setup_carries_asks() {
    for turn_last in [false, true] {
        let (world, mut h) = casting();
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.setup = Some("Setup2".into());
        e.entity_view(&world).set(op);
        tag(&world, &mut h);
        jaw_to(&world, &mut h, 0.0, 200.0);
        let quarter = |h: &mut History| h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn Setup2"));
        quarter(&mut h);
        let held = setup_align::stored(&world, "Setup2").expect("turned");
        let middle = transform_point(Point3::new(0.0, 0.0, 0.0), held.pos, held.rot);
        assert!(middle.x.hypot(middle.y) > 100.0, "clear of the casting of Setup1: {middle:?}");
        if turn_last {
            assert!(h.undo(&world), "turn back");
            jaw_to(&world, &mut h, middle.x, middle.y);
        }
        reviewed(&world, &mut h);
        if turn_last {
            quarter(&mut h);
        } else {
            jaw_to(&world, &mut h, middle.x, middle.y);
        }
        assert_eq!(own_notes(&world, "Slot"), [LOOSE], "turn_last={turn_last}");
    }
}

/// The setup of the paste takes the casting from Setup1, and it still has a box of its
/// own. The body in the casting counts, whatever the other stock is. A jaw that is clear
/// of the casting asks too when that setup is turned: that is the strict side, and not
/// what is tested here.
#[test]
fn a_paste_into_a_setup_that_carries_the_casting_beside_a_box_asks() {
    let mut bad = Vec::new();
    let bodies = [(true, 0.0), (false, 0.0), (true, 150.0), (false, 150.0)];
    for ((tagged, y), angle) in bodies.into_iter().flat_map(|b| [0.0, 90.0, 180.0].map(|a| (b, a))) {
        if tagged && y != 0.0 && angle != 0.0 {
            continue;
        }
        let (world, mut h) = casting();
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        if angle != 0.0 {
            turn(&world, &mut h, "Setup2", angle);
        }
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 90.0, dy: 50.0, dz: 20.0 }, Location::default()).expect("a box"));
        if !camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2")) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
        }
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        if tagged {
            h.execute(&world, TagFixture::new(&world, "part", Some("Setup3")).expect("the jaw of Setup3"));
        }
        let go = |h: &mut History, x, y| if tagged { jaw_to(&world, h, x, y) } else { to(&world, h, "part", x, y) };
        go(&mut h, 0.0, 200.0);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        go(&mut h, 5.0, y);
        op.setup = Some("Setup2".into());
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        if notes.iter().filter(|n| *n == LOOSE).count() != usize::from(y == 0.0) {
            bad.push(format!("tagged={tagged}, Y{y}, Setup2 at {angle}: {notes:?}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A tag moves no body in the document. But the setup holds its parts turned, and a
/// fixture stands still: so the tag puts the body into the casting.
#[test]
fn a_paste_after_a_tag_that_puts_a_jaw_into_the_casting_asks() {
    let (world, mut h) = casting();
    to(&world, &mut h, "blank", 0.0, 200.0);
    turn(&world, &mut h, "Setup1", 90.0);
    let b = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the casting");
    to(&world, &mut h, "part", (b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0);
    reviewed(&world, &mut h);
    let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
    let places = Places::copy(&world, &op);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup2")).expect("the jaw"));
    assert_eq!(own_notes(&world, "Slot"), [LOOSE], "the tag asks the operation in the job");
    let mut notes = Vec::new();
    places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
    assert_eq!(notes, [LOOSE], "and the pasted one");
}

/// A jaw goes into the casting as Setup2 holds it. The operation of Setup1 cuts the
/// casting in another place, so it asks nothing.
#[test]
fn a_jaw_in_the_carried_casting_asks_no_operation_of_the_first_setup() {
    let (world, mut h) = casting();
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
    turn(&world, &mut h, "Setup2", 90.0);
    tag(&world, &mut h);
    jaw_to(&world, &mut h, 0.0, 200.0);
    reviewed(&world, &mut h);
    let held = setup_align::stored(&world, "Setup2").expect("turned");
    let middle = transform_point(Point3::new(0.0, 0.0, 0.0), held.pos, held.rot);
    assert!(middle.x.hypot(middle.y) > 120.0, "clear of the casting of Setup1: {middle:?}");
    jaw_to(&world, &mut h, middle.x, middle.y);
    assert!(own_notes(&world, "Slot").is_empty(), "the slot is in Setup1");
}

/// Setup2 takes the casting from Setup1, has no stock of its own, and is turned by
/// `angle`. The slot is in Setup2 and `z` deep. The body "part" is a jaw of Setup3, away
/// from the casting. The point is the middle of the casting as Setup2 holds it.
pub(super) fn carried(angle: f64, z: f64) -> (World, History, Point3) {
    let (world, mut h) = casting();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
    let e = model::find_by_name(&world, "Slot").expect("the slot");
    let mut op = model::operation_of(&world, &e).expect("params");
    op.setup = Some("Setup2".into());
    e.entity_view(&world).set(op);
    floor(&world, z);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup3")).expect("the jaw of Setup3"));
    jaw_to(&world, &mut h, 400.0, 400.0);
    if angle != 0.0 {
        turn(&world, &mut h, "Setup2", angle);
    }
    let held = setup_align::stored(&world, "Setup2").unwrap_or_default();
    (world, h, transform_point(Point3::new(0.0, 0.0, 0.0), held.pos, held.rot))
}

/// #9827: a new version of the jaw asks where its move asks: in the casting as the setup
/// of the operation holds it. Before, a turned Setup2 gave no note. In the clear rows of
/// Setup2 the gouge check holds the post, so the Slot of Setup1 shows that a clear job posts.
#[test]
fn a_new_version_of_a_jaw_in_a_carried_casting_asks() {
    let mut bad = Vec::new();
    for (angle, z) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, 6.0), (a, 2.0)]) {
        for inside in [true, false] {
            let (world, mut h, middle) = carried(angle, z);
            if inside {
                jaw_to(&world, &mut h, middle.x, middle.y);
            }
            reviewed(&world, &mut h);
            update(&world, &mut h, "part", turned(180.0));
            let said = own_notes(&world, "Slot");
            let end = program(&world, &mut h);
            let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(VERSION));
            if said.iter().any(|n| n == VERSION) != inside || said.len() != usize::from(inside) || held != inside {
                bad.push(format!("Setup2 at {angle}, Z{z}, inside={inside}: {said:?}, {}", end.err().unwrap_or_else(|| "it posts".into())));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));

    let (world, mut h) = casting();
    tag(&world, &mut h);
    jaw_to(&world, &mut h, 400.0, 400.0);
    floor(&world, 6.0);
    reviewed(&world, &mut h);
    update(&world, &mut h, "part", turned(180.0));
    assert!(own_notes(&world, "Slot").is_empty(), "a jaw clear of the casting");
    program(&world, &mut h).expect("a clear job posts");
}

/// #9827: the paste and the move of the casting read a jaw in the casting as the turned
/// Setup2 holds it (`castings::sunk_for`). The casting of Setup1 is away from the jaw.
#[test]
fn a_paste_and_a_move_of_the_casting_read_the_jaw_as_the_turned_setup_holds_it() {
    for (angle, inside) in [(90.0, true), (180.0, true), (90.0, false), (180.0, false)] {
        let (world, mut h, middle) = carried(angle, 6.0);
        reviewed(&world, &mut h);
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        if inside {
            jaw_to(&world, &mut h, middle.x, middle.y);
        }
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), inside, "paste, Setup2 at {angle}: {notes:?}");
        reviewed(&world, &mut h);
        to(&world, &mut h, "blank", 5.0, 0.0);
        assert_eq!(own_notes(&world, "Slot").iter().any(|n| n == LOOSE), inside, "move of the casting, Setup2 at {angle}");
    }
}
