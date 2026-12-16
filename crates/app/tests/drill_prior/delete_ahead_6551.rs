//! Issue #6551: deleting an operation ahead in the program makes a later
//! operation stale only when the delete changes what that operation
//! reads. An op ahead that never cut leaves no stock state behind, so
//! its delete keeps the drill fresh and the program posts without a
//! regeneration. An op ahead that cut (a face the drill's R plane
//! stands on) is a real input: its delete makes the drill stale, and the
//! post gate still refuses it by name. Generating the never-cut op still
//! makes the drill stale (the one-way ratchet of the rest digest). In a
//! mixed chain (a face that cut, then a pocket that never cut) the
//! deleted never-cut op leaves the digest of the face alone.
//!
//! Provenance: our own fixtures (this suite's block, pocket, face and
//! drill), specced from the Prime Directive; no vendor material.

use camcraft_app::commands::DeleteOperation;
use camcraft_app::operation::OpStatus;

use crate::{FANUC, FLOOR, TOP, create, drill, face, generate, mill_world, pocket, post, status};

/// The pocket block, "Op1" a pocket created but never generated, and
/// "Op2" a drill from the raw top (R on the raw top, 8 mm deep, inside
/// DR-0400's flute) generated behind it.
fn uncut_pocket_then_drill() -> (flecs_ecs::prelude::World, camcraft_app::commands::History) {
    let (world, mut h) = mill_world(Some(6.0), TOP);
    create(&world, &mut h, "Op1", "EM-0600-4FL", "block", pocket(FLOOR));
    create(&world, &mut h, "Op2", "DR-0400", "block", drill(TOP, FLOOR, TOP));
    generate(&world, &mut h, "Op2").unwrap_or_else(|e| panic!("the drill from the raw top generates: {e}"));
    assert_eq!(status(&world, "Op1"), OpStatus::Never, "the pocket ahead never cut");
    assert_eq!(status(&world, "Op2"), OpStatus::Ok);
    (world, h)
}

#[test]
fn deleting_an_op_ahead_that_never_cut_keeps_the_drill_fresh_and_posts() {
    let (world, mut h) = uncut_pocket_then_drill();
    h.execute(&world, DeleteOperation::new(&world, "Op1").expect("delete"));
    assert_eq!(status(&world, "Op2"), OpStatus::Ok, "an op that cut nothing is no input of the drill");
    let text = post(&world, FANUC, "delete-6551").unwrap_or_else(|e| panic!("posts without a regeneration: {e}"));
    assert!(text.contains("G81"), "{text}");
}

#[test]
fn the_never_cut_op_ahead_generating_still_makes_the_drill_stale() {
    let (world, mut h) = uncut_pocket_then_drill();
    generate(&world, &mut h, "Op1").expect("the pocket generates");
    assert_eq!(status(&world, "Op2"), OpStatus::Stale, "the drill was judged against the raw stock");
}

#[test]
fn deleting_an_op_ahead_that_cut_makes_the_drill_stale_and_refuses_the_post() {
    // Stock 5 mm over the part top; Op1 faces it to Z 20, the drill's R.
    let (world, mut h) = mill_world(None, TOP + 5.0);
    create(&world, &mut h, "Op1", "EM-0800-4FL", "block", face(TOP));
    generate(&world, &mut h, "Op1").expect("the face generates");
    create(&world, &mut h, "Op2", "DR-0400", "block", drill(TOP, FLOOR, TOP));
    generate(&world, &mut h, "Op2").unwrap_or_else(|e| panic!("R on the faced top generates: {e}"));
    assert_eq!(status(&world, "Op2"), OpStatus::Ok);
    h.execute(&world, DeleteOperation::new(&world, "Op1").expect("delete"));
    assert_eq!(status(&world, "Op2"), OpStatus::Stale, "the face the R plane stood on is gone");
    let e = post(&world, FANUC, "delete-cut-6551").err().unwrap_or_else(|| panic!("a stale drill posted"));
    assert!(e.contains("Op2") && e.contains("inputs moved since generation"), "{e}");
}

#[test]
fn deleting_a_never_cut_op_between_a_face_and_the_drill_keeps_the_drill_fresh_and_posts() {
    // Op1 faces the stock to Z 20 (it cut), Op2 is a pocket created but
    // never generated, Op3 the drill with R on the faced top.
    let (world, mut h) = mill_world(None, TOP + 5.0);
    create(&world, &mut h, "Op1", "EM-0800-4FL", "block", face(TOP));
    generate(&world, &mut h, "Op1").expect("the face generates");
    create(&world, &mut h, "Op2", "EM-0600-4FL", "block", pocket(FLOOR));
    create(&world, &mut h, "Op3", "DR-0400", "block", drill(TOP, FLOOR, TOP));
    generate(&world, &mut h, "Op3").unwrap_or_else(|e| panic!("R on the faced top generates: {e}"));
    assert_eq!(status(&world, "Op2"), OpStatus::Never, "the pocket between never cut");
    assert_eq!(status(&world, "Op3"), OpStatus::Ok);
    h.execute(&world, DeleteOperation::new(&world, "Op2").expect("delete"));
    assert_eq!(status(&world, "Op3"), OpStatus::Ok, "only the face that cut is an input of the drill");
    let text = post(&world, FANUC, "delete-mixed-6551").unwrap_or_else(|e| panic!("posts without a regeneration: {e}"));
    assert!(text.contains("G81") && text.contains("R20"), "{text}");
}
