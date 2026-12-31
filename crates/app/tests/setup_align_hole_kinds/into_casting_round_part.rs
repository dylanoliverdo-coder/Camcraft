//! #10111: an operation with its places on the part cuts the casting round the part too. A jaw
//! of another setup that comes into that casting is read by no check: the gouge check reads no
//! fixture, and the strike check of a setup reads the fixtures of that setup only. So each step
//! that brings the jaw in asks the operation, as the tag does (#10060).
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw, jaw_of_setup2, plain_jaw, source, tag_for, turned_casting, typed_heights};
use super::turn_casting::reviewed;
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_into_casting::{at, import_over, move_to, pair_at_a_deeper_box, wrong_after};
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::RefitModVise;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};

type Step = fn(&World, &mut History);

/// [`wrong_after`], then the step again with its undo and redo, and the post after the review.
fn wrong_to_the_end(world: &World, h: &mut History, step: Step, by: &[&str]) -> Option<String> {
    if let Some(why) = wrong_after(world, h, step, !by.is_empty(), by) {
        return Some(why);
    }
    step(world, h);
    if !h.undo(world) || !h.redo(world) || own_notes(world, "Slot").is_empty() != by.is_empty() {
        return Some(format!("the redo says {:?}", own_notes(world, "Slot")));
    }
    reviewed(world, h);
    program(world, h).err().map(|why| format!("after the review: {why}"))
}

/// A contour of the part starts in the part, whose top is at Z5.
pub(super) fn in_the_part(world: &World) {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let mut op = model::operation_of(world, &e).expect("params");
    let OpParams::Contour { top_z, bottom_z, .. } = &mut op.params else { panic!("expected Contour") };
    (*top_z, *bottom_z) = (Height::fixed(4.0), Height::fixed(2.0));
    e.entity_view(world).set(op);
}

/// The side of the casting is at X-50, and the top of the jaw at Z7. The tool goes to Z6.
fn asks_when_a_jaw_comes_in_round_the_part(kind: OpType) {
    let away: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let inside: Step = |w, h| jaw_of_setup2(w, h, -30.0);
    let plain: Step = |w, h| plain_jaw(w, h, -80.0);
    let of_setup1: Step = |w, h| { plain_jaw(w, h, -80.0); tag_for(w, h, "Setup1"); };
    let none: Step = |_, _| ();
    let rows: [(&str, Step, Step, &[&str]); 15] = [
        ("moves in", away, |w, h| move_to(w, h, JAW, 50.0, 0.0), &[LOOSE]),
        ("a new version comes in", away, |w, h| update(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("an import over it comes in", away, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("an import over a body with no tag comes in", plain, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("an import over a jaw of Setup1 comes in", of_setup1, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("the first import", none, inside, &[LOOSE]),
        ("moves beside", away, |w, h| move_to(w, h, JAW, 10.0, 0.0), &[]),
        ("a new version beside", away, |w, h| update(w, h, JAW, jaw(-85.0)), &[]),
        ("an import over it beside", away, |w, h| import_over(w, h, JAW, jaw(-85.0)), &[]),
        ("an import over a body with no tag beside", plain, |w, h| import_over(w, h, JAW, jaw(-85.0)), &[]),
        ("an import over a jaw of Setup1 beside", of_setup1, |w, h| import_over(w, h, JAW, jaw(-85.0)), &[]),
        ("the first import beside", none, away, &[]),
        // What goes out of the casting is not cut any more, and the places are on the part.
        ("moves out", inside, |w, h| move_to(w, h, JAW, -50.0, 0.0), &[]),
        ("a new version goes out", inside, |w, h| update(w, h, JAW, jaw(-80.0)), &[]),
        ("an import over it goes out", inside, |w, h| import_over(w, h, JAW, jaw(-80.0)), &[]),
    ];
    let mut bad = Vec::new();
    for (what, before, step, by) in rows {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        source(&world, "part");
        if kind == OpType::Contour {
            in_the_part(&world);
        }
        before(&world, &mut h);
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
        if let Some(why) = wrong_to_the_end(&world, &mut h, step, by) {
            bad.push(format!("{kind:?}, {what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_on_the_part_asks_when_a_jaw_comes_into_the_casting() {
    asks_when_a_jaw_comes_in_round_the_part(OpType::Slot);
}

#[test]
fn a_face_on_the_part_asks_when_a_jaw_comes_into_the_casting() {
    asks_when_a_jaw_comes_in_round_the_part(OpType::Face);
}

#[test]
fn a_pocket_on_the_part_asks_when_a_jaw_comes_into_the_casting() {
    asks_when_a_jaw_comes_in_round_the_part(OpType::Pocket);
}

#[test]
fn a_contour_on_the_part_asks_when_a_jaw_comes_into_the_casting() {
    asks_when_a_jaw_comes_in_round_the_part(OpType::Contour);
}

/// The strike check of Setup1 reads a jaw of Setup1, so that one needs no note.
#[test]
fn a_jaw_of_the_own_setup_is_held_by_the_check_and_asks_nothing() {
    let steps: [(&str, Step); 2] = [("move", |w, h| move_to(w, h, JAW, 50.0, 0.0)), ("version", |w, h| update(w, h, JAW, jaw(-30.0)))];
    for (kind, (what, step)) in [OpType::Slot, OpType::Face, OpType::Pocket].into_iter().flat_map(|k| steps.map(|s| (k, s))) {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        source(&world, "part");
        plain_jaw(&world, &mut h, -80.0);
        tag_for(&world, &mut h, "Setup1");
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
        step(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "{kind:?}, {what}: no note");
        let why = program(&world, &mut h).expect_err("a check of Setup1 reads the jaw");
        assert!(why.contains(JAW), "{kind:?}, {what}: {why}");
    }
}

/// An operation on the jaw itself cuts it on purpose, and reads its new place and shape.
#[test]
fn an_operation_on_the_jaw_keeps_its_answer() {
    let steps: [(&str, Step, &[&str]); 2] = [("move", |w, h| move_to(w, h, JAW, 5.0, 0.0), &[LOOSE]), ("version", |w, h| update(w, h, JAW, jaw(-25.0)), &[])];
    for (kind, (what, step, says)) in [OpType::Face, OpType::Pocket].into_iter().flat_map(|k| steps.map(|s| (k, s))) {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        jaw_of_setup2(&world, &mut h, -30.0);
        source(&world, JAW);
        reviewed(&world, &mut h);
        step(&world, &mut h);
        assert_eq!(own_notes(&world, "Slot"), says, "{kind:?}, {what}");
    }
}

/// The setup holds the casting turned, and a fixture stands still. Setup1 has the casting, or
/// Setup2 takes it from Setup1. The operation is on a body that is not the jaw.
#[test]
fn a_jaw_asks_in_the_casting_as_the_setup_holds_it() {
    let mut bad = Vec::new();
    for (angle, carries) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, false), (a, true)]) {
        for (version, asks) in [(false, true), (false, false), (true, true), (true, false)] {
            let (world, mut h, middle) = if carries { carried(angle, 6.0) } else { turned_casting(angle) };
            source(&world, "next part");
            let far = at(-600.0, -500.0, block(8.0, 8.0, 14.0));
            h.execute(&world, ImportModel::from_mesh(JAW, Mesh::from_facets(far)));
            tag_for(&world, &mut h, if carries { "Setup3" } else { "Setup2" });
            reviewed(&world, &mut h);
            let (x, y) = if asks { (middle.x, middle.y) } else { (-600.0, -480.0) };
            let step = |w: &World, h: &mut History| if version { update(w, h, JAW, at(x, y, block(8.0, 8.0, 14.0))) } else { move_to(w, h, JAW, x + 600.0, y + 500.0) };
            if let Some(why) = wrong_after(&world, &mut h, step, asks, &[if version { VERSION } else { LOOSE }]) {
                bad.push(format!("turned by {angle}, carried={carries}, version={version}, asks={asks}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// `RefitModVise` gives the jaw another shape and another place in one step.
#[test]
fn a_jaw_that_is_fitted_again_asks_the_operation_on_the_part() {
    let depths = (60.0, 85.0);
    let refit = |w: &World, h: &mut History, jaw: &str| h.execute(w, RefitModVise::to_partner(w, jaw).expect("the refit"));
    let (world, mut h) = casting();
    let jaw = pair_at_a_deeper_box(&world, &mut h, depths, 0.0);
    refit(&world, &mut h, &jaw);
    let e = model::find_by_name(&world, &jaw).expect("the jaw");
    let end = model::world_facets(&world, &e).expect("its facets").iter().flat_map(|t| [t.a, t.b, t.c]).fold(f64::NEG_INFINITY, |y, p| y.max(p.y));
    for (deep, asks) in [(-2.0, false), (3.0, true), (15.0, true)] {
        let (world, mut h) = casting();
        typed_heights(&world, OpType::Slot);
        source(&world, "part");
        let jaw = pair_at_a_deeper_box(&world, &mut h, depths, deep - 30.0 - end);
        reviewed(&world, &mut h);
        program(&world, &mut h).expect("posts before");
        let why = wrong_after(&world, &mut h, |w, h| refit(w, h, &jaw), asks, &[VERSION, LOOSE]);
        assert_eq!(why, None, "{deep} mm in");
    }
}
