//! #10144: the casting comes round a jaw of another setup that stands still. #10111 reads the
//! jaw when the jaw changes. Here the casting moves, gets a larger version, or turns with its
//! setup, and an operation with its places on the part cuts it all the same.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw_of_setup2, plain_jaw, source, tag_for, typed_heights};
use super::into_casting_round_part::in_the_part;
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_into_casting::at;
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, ImportFixture, MoveModel, SetSetupRelative, SetSetupStockSource, SetStockSourceOnly};
use camcraft_app::setup_stock::StockSource;

type Step = fn(&World, &mut History);

fn casting_to(world: &World, h: &mut History, x: f64) {
    let to = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    h.execute(world, MoveModel::new(world, "blank", to).expect("move the casting"));
}

fn casting_of(world: &World, h: &mut History, long: f64) {
    update(world, h, "blank", block(long, 60.0, 20.0));
}

fn raw_stock_only(world: &World, h: &mut History) {
    h.execute(world, SetStockSourceOnly::new(world, true).expect("raw stock only"));
}

/// The step ends the mark "raw stock only", and the gouge check holds the post then. The user
/// sets the mark again, and only the review note can hold the program. With no note the post
/// gives the `clear` program: the one after the same step in the job with no jaw.
fn wrong(world: &World, h: &mut History, step: Step, by: &[&str], clear: &str) -> Option<String> {
    reviewed(world, h);
    let first = program(world, h);
    step(world, h);
    let said = own_notes(world, "Slot");
    raw_stock_only(world, h);
    let end = program(world, h);
    let held = end.as_ref().is_err_and(|why| why.contains("Slot") && by.iter().any(|note| why.contains(note)));
    let right = said == by && if by.is_empty() { end.as_deref() == Ok(clear) } else { held };
    // The path, the mark, then the step.
    let undone = h.undo(world) && h.undo(world) && h.undo(world) && own_notes(world, "Slot").is_empty() && program(world, h) == first;
    step(world, h);
    let redone = h.undo(world) && h.redo(world) && own_notes(world, "Slot") == by;
    reviewed(world, h);
    raw_stock_only(world, h);
    let after = program(world, h);
    let posts = after.as_deref() == Ok(clear);
    (!right || !undone || !redone || !posts).then(|| format!("{said:?}, {}, undo={undone}, redo={redone}, after the review: {:?}", end.err().unwrap_or_else(|| "it posts".into()), after.err()))
}

/// The operation on the part, in the casting.
fn job(kind: OpType) -> (World, History) {
    let (world, h) = casting();
    typed_heights(&world, kind);
    source(&world, "part");
    if kind == OpType::Contour {
        in_the_part(&world);
    }
    (world, h)
}

/// The side of the casting is at X-50, and the top of the jaw at Z7. The tool goes to Z6.
/// The jaw at X-80 is from X-84 to X-76.
fn asks_when_the_casting_comes_round_a_jaw(kind: OpType) {
    let away: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let inside: Step = |w, h| jaw_of_setup2(w, h, -30.0);
    let rows: [(&str, Step, Step, &[&str]); 6] = [
        ("moves onto the jaw", away, |w, h| casting_to(w, h, -40.0), &[LOOSE]),
        ("grows onto the jaw", away, |w, h| casting_of(w, h, 180.0), &[VERSION]),
        ("moves, with the jaw in it before and after", inside, |w, h| casting_to(w, h, -5.0), &[LOOSE]),
        ("moves beside the jaw", away, |w, h| casting_to(w, h, -10.0), &[]),
        ("moves against the jaw", away, |w, h| casting_to(w, h, -26.0), &[]),
        ("grows beside the jaw", away, |w, h| casting_of(w, h, 110.0), &[]),
    ];
    let mut bad = Vec::new();
    for (what, before, step, by) in rows {
        let (world, mut h) = job(kind);
        step(&world, &mut h);
        raw_stock_only(&world, &mut h);
        let clear = program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts with no jaw: {why}"));
        let (world, mut h) = job(kind);
        before(&world, &mut h);
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
        if let Some(why) = wrong(&world, &mut h, step, by, &clear) {
            bad.push(format!("{kind:?}, {what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Slot);
}

#[test]
fn a_face_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Face);
}

#[test]
fn a_pocket_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Pocket);
}

#[test]
fn a_contour_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Contour);
}

/// The strike check of Setup1 reads a jaw of Setup1, so that one needs no note.
#[test]
fn a_jaw_of_the_own_setup_asks_nothing_when_the_casting_comes_round_it() {
    let steps: [(&str, Step); 2] = [("move", |w, h| casting_to(w, h, -40.0)), ("version", |w, h| casting_of(w, h, 180.0))];
    for (what, step) in steps {
        let (world, mut h) = job(OpType::Slot);
        plain_jaw(&world, &mut h, -80.0);
        tag_for(&world, &mut h, "Setup1");
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{what}: posts before: {why}"));
        step(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "{what}: {:?}", own_notes(&world, "Slot"));
    }
}

fn jaw_at(world: &World, h: &mut History, x: f64, y: f64, setup: &str) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(at(x, y, block(8.0, 8.0, 14.0))));
    h.execute(world, ImportFixture::new(world, import, Some(setup)).expect("the jaw"));
}

/// The turn about the origin, as the setup holds the part.
fn turned_by(angle: f64) -> Option<Location> {
    let half = (angle / 2.0).to_radians();
    (angle != 0.0).then(|| Location { pos: Point3::new(0.0, 0.0, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] })
}

fn turn(world: &World, h: &mut History, setup: &str, angle: f64) {
    h.execute(world, AlignPartToSetup::new(world, setup, turned_by(angle)).expect("turn the setup"));
}

/// The casting is 100 mm in X and 60 mm in Y. The jaw at Y-42 is beside it, and a quarter turn
/// of the setup puts the casting on it. Setup1 has the casting, or Setup2 takes it from Setup1.
#[test]
fn a_turn_of_the_setup_that_puts_the_casting_on_a_jaw_asks() {
    let rows = [("onto the jaw", -42.0, 90.0, true), ("a half turn beside it", -42.0, 180.0, false), ("a quarter turn beside it", -70.0, 90.0, false)];
    let mut bad = Vec::new();
    for ((what, y, angle, asks), carries) in rows.into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let (world, mut h) = if carries {
            let (world, h, _) = carried(0.0, 6.0);
            (world, h)
        } else {
            let (world, h) = casting();
            floor(&world, 6.0);
            (world, h)
        };
        // Not "part": it is a jaw itself in the carried job.
        source(&world, "next part");
        jaw_at(&world, &mut h, 0.0, y, if carries { "Setup3" } else { "Setup2" });
        reviewed(&world, &mut h);
        turn(&world, &mut h, if carries { "Setup2" } else { "Setup1" }, angle);
        let said = own_notes(&world, "Slot");
        let by: &[&str] = if asks { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && own_notes(&world, "Slot").is_empty() && h.redo(&world) && own_notes(&world, "Slot") == by;
        if said != by || !back {
            bad.push(format!("{what}, carried={carries}: {said:?}, undo and redo={back}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// P6f of #10149: a half turn of Setup1 puts the casting on a jaw of Setup2 that stands still.
#[test]
fn a_half_turn_that_puts_the_casting_on_a_jaw_asks() {
    for (src, x, asks) in [("part", -42.0, true), ("next part", -42.0, true), ("part", -100.0, false)] {
        let (world, mut h) = casting();
        floor(&world, 6.0);
        // The casting is from X-10 to X90. The half turn puts it from X-90 to X10.
        casting_to(&world, &mut h, 40.0);
        source(&world, src);
        jaw_at(&world, &mut h, x, 0.0, "Setup2");
        reviewed(&world, &mut h);
        turn(&world, &mut h, "Setup1", 180.0);
        let said = own_notes(&world, "Slot");
        raw_stock_only(&world, &mut h);
        let end = program(&world, &mut h);
        println!("P6f {src} X{x}: notes={said:?} post={:?}", end.as_ref().map(String::len));
        assert_eq!(said, if asks { vec![LOOSE.to_owned()] } else { Vec::new() }, "{src} X{x}");
        if asks {
            assert!(end.is_err_and(|why| why.contains(LOOSE)), "{src} X{x}: held by the note");
        }
    }
}

fn box_at(world: &World, h: &mut History, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, -10.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, at).expect("the box"));
}

/// The Slot on the part is in the setup `last`, which takes the box of the setup before it.
/// `others`: a second body, and then the box does not go along with the part.
fn box_job(x: f64, last: &str, others: bool) -> (World, History) {
    let (world, mut h) = casting();
    box_at(&world, &mut h, x);
    for name in ["blank", "next part"].into_iter().take(if others { 1 } else { 2 }) {
        h.execute(&world, DeleteEntity::new(&world, name).expect("one body less"));
    }
    for name in ["Setup3", "Setup4"] {
        h.execute(&world, CreateSetup::new(&world, None, None).expect(name));
    }
    if last == "Setup3" {
        // Setup2 has a box of its own, and turns along with Setup1.
        h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("link"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        box_at(&world, &mut h, x);
    }
    h.execute(&world, SetSetupStockSource::new(&world, last, StockSource::FromPrevious).expect("the box of the setup before"));
    let e = model::find_by_name(&world, "Slot").expect("the slot");
    let mut op = model::operation_of(&world, &e).expect("params");
    (op.setup, op.src) = (Some(last.into()), SrcRef::Entity("part".into()));
    e.entity_view(&world).set(op);
    floor(&world, 6.0);
    h.execute(&world, ActivateSetup::new(&world, Some(last)).expect("activate"));
    (world, h)
}

/// Pre-read of #10169: the setup that has the box turns, and the setup that takes the box stands
/// still. The box is fitted again, or stays in the axes of its setup, so the Slot cuts another
/// block. The jaw of Setup4 stands still, beside the old one.
#[test]
fn a_box_that_changes_below_a_setup_that_stands_still_asks() {
    let locate: Step = |w, h| h.execute(w, AlignPartToSetup::locating(w, "Setup1", turned_by(180.0)).expect("locate"));
    let half: Step = |w, h| turn(w, h, "Setup1", 180.0);
    let quarter: Step = |w, h| turn(w, h, "Setup1", 90.0);
    let eighth: Step = |w, h| turn(w, h, "Setup1", 45.0);
    // What, the setup of the Slot, X of the box, a second body, the jaw, the step, and if it asks.
    type Row = (&'static str, &'static str, f64, bool, (f64, f64), Step, bool);
    let rows: [Row; 9] = [
        // The box is from X-40 to X60, and from X-60 to X40 after the locate.
        ("a locate onto the jaw", "Setup2", 10.0, false, (-50.0, 0.0), locate, true),
        ("a locate beside the jaw", "Setup2", 10.0, false, (-80.0, 0.0), locate, false),
        ("a half turn, the box stays on the part", "Setup2", 10.0, false, (-50.0, 0.0), half, false),
        // The new box has its corners on the axes, 80 mm from the origin.
        ("an eighth turn onto the jaw", "Setup2", 0.0, false, (-64.0, 0.0), eighth, true),
        ("an eighth turn beside the jaw", "Setup2", 0.0, false, (-64.0, 40.0), eighth, false),
        ("the box of a linked setup, onto the jaw", "Setup3", 0.0, false, (-64.0, 0.0), eighth, true),
        ("the box of a linked setup, beside the jaw", "Setup3", 0.0, false, (-64.0, 40.0), eighth, false),
        // The box stays in the axes of Setup1, so it lies along Y for Setup2.
        ("a box beside two parts, onto the jaw", "Setup2", 0.0, true, (0.0, -42.0), quarter, true),
        ("a box beside two parts, beside the jaw", "Setup2", 0.0, true, (0.0, -70.0), quarter, false),
    ];
    let mut bad = Vec::new();
    for (what, last, x, others, (jx, jy), step, asks) in rows {
        let (world, mut h) = box_job(x, last, others);
        jaw_at(&world, &mut h, jx, jy, "Setup4");
        reviewed(&world, &mut h);
        let before = program(&world, &mut h);
        step(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let by: &[&str] = if asks { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && own_notes(&world, "Slot").is_empty() && h.redo(&world) && own_notes(&world, "Slot") == by;
        let end = program(&world, &mut h);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        if said != by || !back || held != asks || before.is_err() || end.is_ok() == asks {
            bad.push(format!("{what}: {said:?}, undo and redo={back}, before: {:?}, after: {:?}", before.err(), end.err()));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A casting turns with the part, so Setup2 sees the same block when only Setup1 turns. A jaw
/// that is in it from before is no news.
#[test]
fn a_casting_that_turns_below_a_setup_that_stands_still_asks_nothing() {
    for angle in [45.0, 90.0, 180.0] {
        let (world, mut h, _) = carried(0.0, 6.0);
        source(&world, "next part");
        jaw_at(&world, &mut h, 0.0, -20.0, "Setup3");
        reviewed(&world, &mut h);
        turn(&world, &mut h, "Setup1", angle);
        assert!(own_notes(&world, "Slot").is_empty(), "{angle}: {:?}", own_notes(&world, "Slot"));
    }
}

/// Setup2 holds the casting of Setup1 turned, and a jaw of Setup3 stands still in Setup2. The
/// casting moves in the document, and Setup2 sees that move turned: X-40 there is Y-40 here.
#[test]
fn a_carried_casting_is_read_as_the_setup_of_the_operation_holds_it() {
    let mut bad = Vec::new();
    for (what, x, y, asks) in [("on the turned casting", 0.0, -80.0, true), ("where the document has the casting", -80.0, 0.0, false)] {
        let (world, mut h, _) = carried(0.0, 6.0);
        turn(&world, &mut h, "Setup2", 90.0);
        source(&world, "next part");
        jaw_at(&world, &mut h, x, y, "Setup3");
        reviewed(&world, &mut h);
        for (step, note) in [(casting_to as fn(&World, &mut History, f64), LOOSE), (casting_of, VERSION)] {
            step(&world, &mut h, if note == LOOSE { -40.0 } else { 180.0 });
            let said = own_notes(&world, "Slot");
            if said != if asks { vec![note.to_owned()] } else { Vec::new() } {
                bad.push(format!("{what}, {note}: {said:?}"));
            }
            assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty(), "{what}: undo");
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
