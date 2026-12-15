//! #1449 (fourth slice): a 2D Adaptive with pre-drilled entry is seated
//! on the hole a Drill operation ahead of it in the same setup made, by
//! the proof the 2D Pocket uses (the drill at least the tool plus 0.1 mm
//! a side; the prior stock grid open under the tool's disc; the point
//! cone not counted). The plan grows from the hole and every level is
//! entered by one straight plunge down it. A deleted drill, a drill too
//! narrow, a hole that does not reach the last level, or a plan that
//! does not read holes (the Trochoidal method) keeps the asked plan and
//! its helix, said by name - never a plunge into stock.
//!
//! Gate map (#1449): covers app::operation (predrilled_entry, the
//! Adaptive2D arm of generate, job's drills ahead, sane's refusal).
//! A module of the `predrilled_entry` binary: it shares that file's
//! block, tools and drill. Provenance: our own fixtures; no vendor
//! material consulted.

use super::*;
use camcraft_app::machining2d::AdaptiveMethod;

fn adaptive(predrilled: bool, how: AdaptiveMethod) -> OpParams {
    let mut p = camcraft_app::operation::seed_params(kind_of("Adaptive2D"));
    let OpParams::Adaptive2D {
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        feed,
        plunge_feed,
        climb,
        entry,
        helix_radius,
        links,
        method,
        ..
    } = &mut p
    else {
        panic!("the seed of Adaptive2D is an Adaptive2D");
    };
    *stock_to_leave = 0.0;
    *clearance_z = Height::fixed(TOP + 15.0);
    *retract_z = Some(Height::fixed(TOP + 2.0));
    *top_z = Height::fixed(TOP);
    *bottom_z = Height::fixed(FLOOR);
    *stepdown = 4.0;
    *feed = 900.0;
    *plunge_feed = 200.0;
    *climb = true;
    *entry = Entry3D::Helix;
    *helix_radius = 1.0;
    *links = Links { approach: Approach { predrilled, ..Approach::DEFAULT }, ..Links::PLANAR };
    *method = how;
    p
}

/// The job: the drill (when given) then the adaptive; the adaptive's path.
fn job(drill_op: Option<(f64, f64, &str)>, predrilled: bool, how: AdaptiveMethod) -> (World, History, Toolpath) {
    let (world, mut h) = world();
    if let Some((tip, r, tool)) = drill_op {
        create(&world, &mut h, "D1", tool, drill(tip, r));
        generate(&world, &mut h, "D1");
    }
    create(&world, &mut h, "A1", "EM-0400-2FL", adaptive(predrilled, how));
    let t = regenerate(&world, &mut h);
    (world, h, t)
}

/// The verify warnings on the adaptive, by their debug names.
fn warnings(world: &World) -> Vec<String> {
    let e = model::find_by_name(world, "A1").expect("op");
    let tp = model::toolpath_of(world, &e).unwrap_or_else(|| panic!("A1 generated no path"));
    tp.warnings.iter().map(|w| format!("{w:?}")).collect()
}

/// Generate the adaptive. On this small block the asked plan (a helix
/// bore in a 16 mm square centre area) gives way to the Offset rings,
/// with or without the flag, and warns of it; no other warning is let
/// through. The asked HSM plan itself, move for move, is pinned in
/// motion (`tests/holes/predrilled_adaptive.rs`).
fn regenerate(world: &World, h: &mut History) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, "A1").expect("generate"));
    let w = warnings(world);
    assert!(w.iter().all(|w| w.starts_with("StrategyFallback")), "A1: verify silent but for the ring fallback: {w:?}");
    let e = model::find_by_name(world, "A1").expect("op");
    model::toolpath_of(world, &e).map(|tp| tp.path.clone()).unwrap_or_else(|| panic!("A1 generated no path"))
}

/// Every straight axial cutting descent, wherever it stands.
fn plunges(t: &Toolpath) -> usize {
    t.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none() && m.to.z < m.from.z)
        .filter(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9)
        .count()
}

#[test]
fn a_drilled_hole_ahead_seats_the_adaptive_and_is_plunged_to_full_depth_and_posted() {
    // DR-0600 to Z 5: its point is full Ø6 by Z 6.8, far under the floor.
    let (world, _h, t) = job(Some((5.0, 3.0, "DR-0600")), true, AdaptiveMethod::Spiral);
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR], "{:?}", t.notes);
    assert!([16.0, FLOOR].iter().all(|&z| first_entry_is_plunge(&t, z)));
    assert_eq!(plunges(&t), 2, "no plunge off the hole: {:?}", t.notes);
    assert_eq!(helix_moves(&t), 0, "no helix where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    assert!(!noted(&t, "Offset rings cut"), "the adaptive plan itself, grown from the hole: {:?}", t.notes);
    assert_eq!(warnings(&world), Vec::<String>::new(), "verify silent: the plunge down the proved hole is no dive into stock");
    // The plan counts on the proved disc only (the tool plus clearance),
    // so its first turn out of the hole is over the load - said, not hidden.
    assert!(noted(&t, "tool-size"), "{:?}", t.notes);
    let nc = std::env::temp_dir().join(format!("camcraft-predrilled-adaptive-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let at = lines.iter().position(|l| *l == "G01 X0. Y0. Z12. F200.").unwrap_or_else(|| panic!("no plunge to Z12 at X0 Y0\n{text}"));
    assert!(at > 0 && lines[at - 1].starts_with("G00 X0. Y0. Z"), "the rapid over the hole, then the plunge: {:?}", &lines[at.saturating_sub(2)..=at]);
}

#[test]
fn without_the_drill_the_adaptive_keeps_its_helix_and_says_why() {
    let (_w, _h, t) = job(None, true, AdaptiveMethod::Spiral);
    assert_eq!(plunges(&t), 0, "{:?}", t.notes);
    assert!(helix_moves(&t) > 0);
    assert!(noted(&t, "no drilling operation ahead"), "{:?}", t.notes);
}

#[test]
fn deleting_the_drill_takes_the_adaptive_plunge_away() {
    let (world, mut h, t) = job(Some((5.0, 3.0, "DR-0600")), true, AdaptiveMethod::Spiral);
    assert!(!centre_plunges(&t).is_empty());
    h.execute(&world, DeleteOperation::new(&world, "D1").expect("delete"));
    let e = model::find_by_name(&world, "A1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), camcraft_app::operation::OpStatus::Stale);
    let t = regenerate(&world, &mut h);
    assert_eq!(plunges(&t), 0, "plunged down a hole no longer drilled");
    assert!(helix_moves(&t) > 0);
}

#[test]
fn a_drill_no_wider_than_the_tool_plus_clearance_leaves_the_adaptive_helix() {
    // DR-0400 into a Ø4 end mill: 4.0 < 4.2 needed.
    let (_w, _h, t) = job(Some((9.0, 2.0, "DR-0400")), true, AdaptiveMethod::Spiral);
    assert_eq!(plunges(&t), 0, "{:?}", t.notes);
    assert!(helix_moves(&t) > 0);
    assert!(noted(&t, "is 4.000 mm across - under the 4.200 mm the 4.000 mm tool needs"), "{:?}", t.notes);
}

#[test]
fn a_hole_short_of_the_last_level_is_not_plunged_on_any_level() {
    // Tip at Z 14: full Ø4.2 only above Z 15.26. The Pocket plunges its
    // Z 16 level there; an adaptive plan has one entry spot for all its
    // levels, so it keeps the asked plan whole and says the numbers.
    let (_w, _h, t) = job(Some((14.0, 3.0, "DR-0600")), true, AdaptiveMethod::Spiral);
    assert_eq!(plunges(&t), 0, "{:?}", t.notes);
    assert!(helix_moves(&t) > 0);
    assert!(noted(&t, "above the last level at Z 12.000"), "{:?}", t.notes);
    assert!(noted(&t, "the asked entry stands"), "{:?}", t.notes);
}

#[test]
fn with_the_flag_off_the_adaptive_never_reads_the_drill() {
    let (_w, _h, t) = job(Some((5.0, 3.0, "DR-0600")), false, AdaptiveMethod::Spiral);
    assert!(centre_plunges(&t).is_empty());
    assert!(!noted(&t, "pre-drilled"), "{:?}", t.notes);
}

#[test]
fn the_trochoidal_method_does_not_read_the_hole_and_says_so() {
    let (_w, _h, t) = job(Some((5.0, 3.0, "DR-0600")), true, AdaptiveMethod::Trochoidal);
    assert!(noted(&t, "pre-drilled entry is not read by the 2D Adaptive with the Trochoidal method yet"), "{:?}", t.notes);
    assert!(!noted(&t, "down the pre-drilled hole"), "{:?}", t.notes);
    // The same path as with the flag off: the hole changed nothing.
    let (_w, _h, off) = job(Some((5.0, 3.0, "DR-0600")), false, AdaptiveMethod::Trochoidal);
    assert_eq!(t.moves, off.moves);
}

#[test]
fn the_flag_is_an_undoable_edit_on_the_adaptive() {
    let (world, mut h) = world();
    create(&world, &mut h, "A1", "EM-0400-2FL", adaptive(false, AdaptiveMethod::Spiral));
    let read = |w: &World| {
        let e = model::find_by_name(w, "A1").expect("op");
        model::operation_of(w, &e).and_then(|o| o.params.links().map(|l| l.approach.predrilled))
    };
    h.execute(&world, EditOperationParams::new(&world, "A1", adaptive(true, AdaptiveMethod::Spiral)).expect("edit"));
    assert_eq!(read(&world), Some(true));
    h.undo(&world);
    assert_eq!(read(&world), Some(false));
    h.redo(&world);
    assert_eq!(read(&world), Some(true));
    let e = model::find_by_name(&world, "A1").expect("op");
    let p = model::operation_of(&world, &e).expect("op").params;
    let back = camcraft_app::project::params_from_json(&camcraft_app::project::params_to_json(&p)).expect("round trip");
    assert_eq!(back.links().map(|l| l.approach.predrilled), Some(true));
}
