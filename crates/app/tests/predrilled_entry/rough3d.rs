//! #1449 (fifth slice): a 3D Pocket with pre-drilled entry plunges down
//! the hole a Drill operation ahead of it in the same setup made, on the
//! plain ladder, where the stock the program ahead leaves PROVES the
//! hole open (the 2D Pocket's proof). The block of the parent suite: a
//! 20 x 20 closed pocket, 8 mm deep, cut by a whole-model 3D Pocket in
//! two levels (Z 16 and Z 12) that asks for a helix. A missing drill, a
//! narrow drill, a shallow hole and a ladder that does not read holes
//! keep the asked entry and say why by name.
//!
//! Gate map (#1449): covers app::operation (predrilled_entry::rough3d,
//! the Pocket3D arm of generate, job's drills ahead, sane's kind gate)
//! and camcraft_motion::machining3d (predrilled).
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;

fn rough3d(predrilled: bool) -> OpParams {
    OpParams::Pocket3D {
        stepover: 1.6,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: Some(Height::fixed(TOP + 2.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 4.0,
        feed: 900.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        links: Links { approach: Approach { predrilled, ..Links::ROUGH3D.approach }, ..Links::ROUGH3D },
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        method: Default::default(),
        shell: false,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// The job: the drill (when given) then the 3D Pocket `p`; its path.
fn job3(drill_op: Option<(f64, f64, &str)>, p: OpParams) -> (World, History, Toolpath) {
    let (world, mut h) = world();
    if let Some((tip, r, tool)) = drill_op {
        create(&world, &mut h, "D1", tool, drill(tip, r));
        generate(&world, &mut h, "D1");
    }
    create(&world, &mut h, "R1", "EM-0400-2FL", p);
    let t = generate(&world, &mut h, "R1");
    (world, h, t)
}

/// The descents that are not a straight vertical plunge: a helix turn or
/// a ramp leg.
fn bored(t: &Toolpath) -> usize {
    t.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9)
        .filter(|m| m.arc.is_some() || (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9)
        .count()
}

/// The first move that reaches the plane `z` while it cuts or feeds is a
/// straight plunge at the hole's centre.
fn entered_down_the_hole(t: &Toolpath, z: f64) -> bool {
    t.moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && (m.to.z - z).abs() < 1e-9)
        .is_some_and(|m| m.arc.is_none() && [m.from.x, m.from.y, m.to.x, m.to.y].iter().all(|v| v.abs() < 1e-9) && m.to.z < m.from.z)
}

#[test]
fn a_drilled_hole_ahead_is_plunged_by_the_3d_pocket_and_posted() {
    // DR-0600 to Z 5: its point is full width far under the floor.
    let (world, _h, t) = job3(Some((5.0, 3.0, "DR-0600")), rough3d(true));
    assert!(entered_down_the_hole(&t, 16.0) && entered_down_the_hole(&t, FLOOR), "{:?}", t.notes);
    assert_eq!(bored(&t), 0, "no helix or ramp where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    assert!(!noted(&t, "not used"), "{:?}", t.notes);
    // The program posts: the rapid-in-stock and gouge checks stay silent.
    let nc = std::env::temp_dir().join(format!("camcraft-predrilled-3d-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    assert!(text.lines().any(|l| l.trim().starts_with("G01") && l.contains("Z12.")), "the plunge to the floor is posted\n{text}");
}

#[test]
fn without_the_drill_the_asked_entry_stands_and_says_why() {
    let (_w, _h, t) = job3(None, rough3d(true));
    assert!(!entered_down_the_hole(&t, 16.0));
    assert!(bored(&t) > 0, "the asked helix bores the entry");
    assert!(noted(&t, "no drilling operation ahead"), "{:?}", t.notes);
}

#[test]
fn a_drill_no_wider_than_the_tool_plus_clearance_is_left_out_by_name() {
    // DR-0400 into a 4 mm end mill: 4.0 is under the 4.2 needed.
    let (_w, _h, t) = job3(Some((9.0, 2.0, "DR-0400")), rough3d(true));
    assert!(bored(&t) > 0);
    assert!(noted(&t, "is 4.000 mm across - under the 4.200 mm the 4.000 mm tool needs"), "{:?}", t.notes);
    assert!(!noted(&t, "down the pre-drilled hole"), "{:?}", t.notes);
}

#[test]
fn a_shallow_hole_serves_only_the_level_it_reaches() {
    // Tip at Z 14: full width only above Z 15.26. The Z 16 level
    // plunges; the floor level keeps the asked entry, with the numbers.
    let (_w, _h, t) = job3(Some((14.0, 3.0, "DR-0600")), rough3d(true));
    assert!(entered_down_the_hole(&t, 16.0), "{:?}", t.notes);
    assert!(!entered_down_the_hole(&t, FLOOR), "the floor level is not plunged down a hole that stops above it");
    assert!(noted(&t, "above this level at Z 12.000"), "{:?}", t.notes);
}

#[test]
fn with_the_flag_off_the_drill_is_never_read() {
    let (_w, _h, with_drill) = job3(Some((5.0, 3.0, "DR-0600")), rough3d(false));
    assert!(!noted(&with_drill, "pre-drilled"), "{:?}", with_drill.notes);
    assert!(!entered_down_the_hole(&with_drill, 16.0));
}

#[test]
fn a_ladder_that_does_not_read_holes_keeps_its_entry_by_name() {
    let mut p = rough3d(true);
    if let OpParams::Pocket3D { shell, .. } = &mut p {
        *shell = true;
    }
    let (_w, _h, t) = job3(Some((5.0, 3.0, "DR-0600")), p);
    assert!(noted(&t, "pre-drilled entry is not read with the offset shells on the 3D Pocket yet"), "{:?}", t.notes);
    assert!(!noted(&t, "down the pre-drilled hole"), "{:?}", t.notes);
}

#[test]
fn the_flag_is_an_undoable_edit_on_the_3d_pocket() {
    let (world, mut h) = world();
    create(&world, &mut h, "R1", "EM-0400-2FL", rough3d(false));
    let read = |w: &World| {
        let e = model::find_by_name(w, "R1").expect("op");
        model::operation_of(w, &e).and_then(|o| o.params.links().map(|l| l.approach.predrilled))
    };
    h.execute(&world, EditOperationParams::new(&world, "R1", rough3d(true)).expect("edit"));
    assert_eq!(read(&world), Some(true));
    h.undo(&world);
    assert_eq!(read(&world), Some(false));
    h.redo(&world);
    assert_eq!(read(&world), Some(true));
}

#[test]
fn forced_pre_drilled_entry_cannot_be_promised_for_a_3d_pocket() {
    let (w, _h) = world();
    let err = CreateOperation::new(
        &w, "R", "EM-0400-2FL", SrcRef::Entity("block".into()), only(rough3d(true)),
    ).err().expect("a 3D pocket can still fall back to a normal entry");
    assert!(err.to_string().contains("pre-drilled only is read by the 2D Pocket only"), "{err}");
}
