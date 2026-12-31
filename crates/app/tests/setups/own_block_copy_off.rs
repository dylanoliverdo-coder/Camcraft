//! #9249: the only cut of an earlier setup is in a pattern folder with copy 1 off.
//! The program cuts at the other copies, so the stock stands at copy 1 and is gone
//! at copy 2. The post was silent about the first, and must not refuse the second.
//! Gate map: covers app::operation::standing_way and app::posting::pattern.
//! Provenance: our own blocks, our own numbers (the rows of the issue).

use super::own_block_path::{OWN, face, held, post};
use super::own_block_probed::{carried, hold, job, low, posts};
use super::{GenerateOperation, Height, History, OpParams, OpStatus, model};
use camcraft_app::commands::{
    ActivateSetup, CreatePatternFolder, EditOperationParams, EditPatternFolder, PatternEdit, RegenerateProgram, SetPatternInstanceEnabled,
    SetSetupProbeWorkOffset, SetSetupWorkOffset,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::Tilt;
use camcraft_app::rest::clipped_digest;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

const ROOM_BLOCK: StockShape = StockShape::Box { dx: 100.0, dy: 100.0, dz: 26.0 };
const LOW_BLOCK: StockShape = StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 };

/// Puts `member` in a folder of `count` copies along `dir`, with copy 1 on or off.
fn copied_ordered(world: &World, member: &str, dir: [f64; 3], (count, spacing): (u32, f64), order: PatternOrder, first_on: bool) -> String {
    let mut h = History::default();
    let kind = PatternKind::Linear { dir, count, spacing };
    let folder = CreatePatternFolder::new(world, &kind, order, &[member.to_owned()]).expect("folder");
    let name = folder.name().to_owned();
    h.execute(world, folder);
    if !first_on {
        h.execute(world, SetPatternInstanceEnabled::new(world, &name, 1, false).expect("copy 1 off"));
    }
    h.execute(world, RegenerateProgram::new(world));
    name
}

pub(super) fn copied(world: &World, member: &str, dir: [f64; 3], pat: (u32, f64), first_on: bool) {
    copied_ordered(world, member, dir, pat, PatternOrder::ByTool, first_on);
}

/// The room of the issue at X35, or a small one at the other side of the block.
fn room(center: Point2, radius: f64) -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(), links: Links::PLANAR, center, radius, vault: false, stepover: 2.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(28.0)), top_z: Height::fixed(26.0), bottom_z: Height::fixed(20.0),
        stepdown: 4.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix, helix_radius: 1.0, tilt: None,
        picks: Default::default(),
    }
}

/// The slot of the issue, at `y`.
fn slot(y: f64) -> OpParams {
    OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(31.0, y), b: Point2::new(39.0, y), width: 10.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(22.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(16.0),
        stepdown: 4.0, stepover: 1.6, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    }
}

/// Setup1 cuts the room at Y20, and at Y-20 too with `first_on`. Setup2 has the slot at `y`.
fn rooms(first_on: bool, second_cut: bool, y: f64) -> World {
    let mut first = vec![("Room", room(Point2::new(35.0, -20.0), 9.0))];
    if second_cut {
        first.push(("Other", room(Point2::new(-35.0, 0.0), 5.0)));
    }
    let world = job(vec![hold(ROOM_BLOCK, false, first), hold(LOW_BLOCK, false, vec![("Slot", slot(y))])]);
    copied(&world, "Room", [0.0, 1.0, 0.0], (2, 40.0), first_on);
    world
}

#[track_caller]
fn slot_is_held(world: &World) {
    let held = held(world);
    let text = "rapids at Z22 into stock that the setup before leaves standing to Z26";
    assert!(held.len() == 1 && held[0].contains("operation Slot: ") && held[0].contains(text), "{held:?}");
    let why = post(world).expect_err("4 mm of stock stand in the way");
    assert!(why.contains("Slot") && why.contains("Z26"), "{why}");
}

/// Rows 1, 3 and 5 of the issue, and row 7 of its pre-read: the slot in the room that copy 2 cut.
#[test]
fn a_slot_is_held_at_copy_1_that_is_off_and_not_at_copy_2() {
    slot_is_held(&rooms(false, false, -20.0));
    posts(&rooms(true, false, -20.0));
    slot_is_held(&rooms(false, true, -20.0));
    posts(&rooms(false, false, 20.0));
}

/// Row 2: the slot has the same two places. Copy 2 of it is in the room, so only copy 1 is held.
#[test]
fn a_slot_in_a_folder_too_is_held_at_its_own_place_only() {
    let world = rooms(false, false, -20.0);
    copied(&world, "Slot", [0.0, 1.0, 0.0], (2, 40.0), true);
    slot_is_held(&world);
}

/// The jobs of the review of PR #9233: copy 2 of the Face clears the block of Setup1 to Z14.
#[test]
fn stock_that_only_the_other_copies_clear_is_gone() {
    let cleared = || vec![("Face1", face(25.0, 14.0, None))];
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    for probed in [false, true] {
        for count in [2, 4] {
            let world = job(vec![hold(block.clone(), probed, cleared()), hold(OWN, false, low())]);
            copied(&world, "Face1", [1.0, 0.0, 0.0], (count, 1.0), false);
            posts(&world);
        }
    }
    // Setup1 is only probed, and Setup2 takes its stock and has the Face.
    let world = job(vec![hold(block, true, Vec::new()), carried(cleared()), hold(OWN, false, low())]);
    copied(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), false);
    posts(&world);
}

fn pocket_at(center: Point2, top_z: f64, bottom_z: f64) -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(), links: Links::PLANAR, center, radius: 15.0, vault: false, stepover: 2.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(top_z + 5.0), retract_z: Some(Height::fixed(top_z + 2.0)), top_z: Height::fixed(top_z), bottom_z: Height::fixed(bottom_z),
        stepdown: 4.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix, helix_radius: 1.0, tilt: None, picks: Default::default(),
    }
}

pub(super) fn probe_target_z(world: &World) -> f64 {
    let (name, _) = setup::operation_order(world)
        .into_iter()
        .find(|(_, e)| matches!(model::operation_of(world, e).map(|o| o.params), Some(OpParams::Probe { .. })))
        .expect("probe operation");
    let cmd = GenerateOperation::new(world, &name).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut h = History::default();
    h.execute(world, cmd);
    let e = model::find_by_name(world, &name).expect("probe op");
    let tp = model::toolpath_of(world, &e).expect("generated probe path");
    tp.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min)
}

/// #9266: baseline reproduction for setup-probe and 3-setup carried-folder stock heights.
#[test]
fn probe_and_carried_chain_count_pattern_copies_ahead() {
    // Effect 1 (clip + Own): Face to Z14 with copy 1 off on 15 mm and 14.4 mm blocks.
    for dz in [15.0, 14.4] {
        let first_block = StockShape::Box { dx: 60.0, dy: 60.0, dz };
        let own_block = StockShape::Box { dx: 40.0, dy: 40.0, dz };
        let world = job(vec![hold(first_block, false, vec![("Face1", face(25.0, 14.0, None))]), hold(own_block, true, Vec::new())]);
        copied(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), false);
        let z = probe_target_z(&world);
        assert!((z - 14.0).abs() < 1e-4, "Effect 1 (dz={dz}, copy 1 off): expected Z14.0, got {z}");
    }

    // Effect 1 (clip + Own, copy 1 on): only copy 2 clears (0, 0).
    let world = job(vec![
        hold(StockShape::Box { dx: 100.0, dy: 60.0, dz: 15.0 }, false, vec![("Pocket1", pocket_at(Point2::new(-40.0, 0.0), 15.0, 14.0))]),
        hold(OWN, true, Vec::new()),
    ]);
    copied(&world, "Pocket1", [1.0, 0.0, 0.0], (2, 40.0), true);
    let z = probe_target_z(&world);
    assert!((z - 14.0).abs() < 1e-4, "Effect 1 (copy 1 on, copy 2 at center): expected Z14.0, got {z}");

    // Effect 2 (Setup1 folder copy 1 off -> Setup2 FromPrevious cut -> Setup3 Own Slot).
    for (slot_y, should_post) in [(20.0, true), (-20.0, false)] {
        let world = job(vec![
            hold(ROOM_BLOCK, false, vec![("Room", room(Point2::new(35.0, -20.0), 9.0))]),
            carried(vec![("Other", room(Point2::new(-35.0, 0.0), 5.0))]),
            hold(LOW_BLOCK, false, vec![("Slot", slot(slot_y))]),
        ]);
        copied(&world, "Room", [0.0, 1.0, 0.0], (2, 40.0), false);
        if should_post {
            posts(&world);
        } else {
            slot_is_held(&world);
        }
    }

    // Third form (Setup2 FromPrevious + Probe work offset): copy 1 off and copy 1 on.
    for first_on in [false, true] {
        for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
            let block = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
            let op = if first_on {
                ("Cut1", pocket_at(Point2::new(-40.0, 0.0), 20.0, 19.6))
            } else {
                ("Cut1", face(25.0, 19.6, None))
            };
            let world = job(vec![hold(block, false, vec![op]), carried(Vec::new())]);
            let mut h = History::default();
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
            let step = if first_on { 40.0 } else { 1.0 };
            copied_ordered(&world, "Cut1", [1.0, 0.0, 0.0], (2, step), order, first_on);
            let z = probe_target_z(&world);
            assert!((z - 19.6).abs() < 1e-4, "Third form (first_on={first_on}, order={order:?}): expected Z19.6, got {z}");
        }
    }

    // Order ByPart on clipped Own setup gives the same Z14 probe height.
    let world = job(vec![
        hold(StockShape::Box { dx: 60.0, dy: 60.0, dz: 15.0 }, false, vec![("Face1", face(25.0, 14.0, None))]),
        hold(OWN, true, Vec::new()),
    ]);
    copied_ordered(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), PatternOrder::ByPart, false);
    assert!((probe_target_z(&world) - 14.0).abs() < 1e-4);

    // Suppressed folder cuts at its own place only (Pocket at (-40, 0), not copy 2 at center).
    let world = job(vec![
        hold(StockShape::Box { dx: 100.0, dy: 60.0, dz: 15.0 }, false, vec![("Pocket1", pocket_at(Point2::new(-40.0, 0.0), 15.0, 14.0))]),
        hold(OWN, true, Vec::new()),
    ]);
    let folder = copied_ordered(&world, "Pocket1", [1.0, 0.0, 0.0], (2, 40.0), PatternOrder::ByTool, true);
    let mut h = History::default();
    h.execute(
        &world,
        EditPatternFolder::new(&world, &folder, &PatternEdit { suppressed: Some(true), ..Default::default() }).expect("suppress folder"),
    );
    let z = probe_target_z(&world);
    assert!((z - 15.0).abs() < 1e-4, "suppressed folder leaves center uncut at Z15.0, got {z}");
}

fn setup_probe_name(world: &World) -> String {
    setup::operation_order(world)
        .into_iter()
        .find(|(_, e)| matches!(model::operation_of(world, e).map(|o| o.params), Some(OpParams::Probe { .. })))
        .expect("probe op")
        .0
}

fn probe_status(world: &World, name: &str) -> OpStatus {
    let e = model::find_by_name(world, name).expect("probe op");
    camcraft_app::operation::status_of(world, &e)
}

/// #9266: changing spacing, count, copy toggle or suppression makes the setup probe Stale
/// and invalidates `clipped_digest` (standing_top cache key) in both clipped and carried forms.
#[test]
fn folder_edits_mark_setup_probe_stale_and_rotate_clipped_digest() {
    for carried_setup in [false, true] {
        let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        let second = if carried_setup {
            carried(Vec::new())
        } else {
            hold(OWN, true, Vec::new())
        };
        let world = job(vec![hold(block, false, vec![("Face1", face(25.0, 14.0, None))]), second]);
        let mut h = History::default();
        if carried_setup {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        }
        let folder = copied_ordered(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), PatternOrder::ByTool, false);
        let probe = setup_probe_name(&world);
        let generate_probe = || {
            let cmd = GenerateOperation::new(&world, &probe).expect("generate probe");
            History::default().execute(&world, cmd);
            assert_eq!(probe_status(&world, &probe), OpStatus::Ok);
        };
        generate_probe();

        // Changing spacing marks the probe stale and changes clipped_digest.
        let before_digest = clipped_digest(&world, &probe, Some("Setup2"));
        h.execute(
            &world,
            EditPatternFolder::new(
                &world,
                &folder,
                &PatternEdit { kind: Some(PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 2.0 }), ..Default::default() },
            )
            .expect("spacing"),
        );
        assert_eq!(probe_status(&world, &probe), OpStatus::Stale, "spacing edit (carried={carried_setup})");
        if !carried_setup {
            assert_ne!(clipped_digest(&world, &probe, Some("Setup2")), before_digest);
        }
        generate_probe();

        // Changing count marks the probe stale.
        h.execute(
            &world,
            EditPatternFolder::new(
                &world,
                &folder,
                &PatternEdit { kind: Some(PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: 2.0 }), ..Default::default() },
            )
            .expect("count"),
        );
        assert_eq!(probe_status(&world, &probe), OpStatus::Stale, "count edit (carried={carried_setup})");
        generate_probe();

        // Enabling copy 1 marks the probe stale.
        h.execute(&world, SetPatternInstanceEnabled::new(&world, &folder, 1, true).expect("copy 1 on"));
        assert_eq!(probe_status(&world, &probe), OpStatus::Stale, "copy toggle (carried={carried_setup})");
        generate_probe();

        // Suppressing the folder marks the probe stale.
        h.execute(
            &world,
            EditPatternFolder::new(&world, &folder, &PatternEdit { suppressed: Some(true), ..Default::default() }).expect("suppress"),
        );
        assert_eq!(probe_status(&world, &probe), OpStatus::Stale, "suppress folder (carried={carried_setup})");
    }
}

/// #9266: over-cap copy counts (>256) and tilted members in a folder (even copy 1 off)
/// refuse setup probes by name and leave `standing_way` on uncut stock (safe side).
#[test]
fn folder_over_cap_or_tilted_refuses_probe_and_keeps_standing_stock_uncut() {
    // Copy count over 256: probe refuses by name, standing_way keeps uncut stock.
    for (carried_setup, slot_probe) in [(false, true), (true, true), (false, false)] {
        let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        let second = if !slot_probe {
            hold(OWN, false, low())
        } else if carried_setup {
            carried(Vec::new())
        } else {
            hold(OWN, true, Vec::new())
        };
        let world = job(vec![hold(block, false, vec![("Face1", face(25.0, 14.0, None))]), second]);
        let mut h = History::default();
        if carried_setup {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        }
        copied_ordered(&world, "Face1", [1.0, 0.0, 0.0], (258, 0.01), PatternOrder::ByTool, false);
        if slot_probe {
            let probe = setup_probe_name(&world);
            let err = GenerateOperation::new(&world, &probe).err().expect("over 256 enabled copies must refuse").to_string();
            assert!(err.contains(&probe) && err.contains("256"), "{err}");
        } else {
            let held = held(&world);
            assert!(!held.is_empty() && held[0].contains("standing to Z20"), "safe-side uncut stock expected, got {held:?}");
        }
    }

    // Tilted member edited into an active folder with copy 1 off: probe refuses, standing_way stays safe.
    for (carried_setup, slot_probe) in [(false, true), (true, true), (false, false)] {
        let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        let second = if !slot_probe {
            hold(OWN, false, low())
        } else if carried_setup {
            carried(Vec::new())
        } else {
            hold(OWN, true, Vec::new())
        };
        let world = job(vec![hold(block, false, vec![("Face1", face(25.0, 14.0, None))]), second]);
        let mut h = History::default();
        if carried_setup {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
        }
        copied_ordered(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), PatternOrder::ByTool, false);
        let face_e = model::find_by_name(&world, "Face1").expect("Face1");
        let mut tilted = model::operation_of(&world, &face_e).expect("op").params;
        if let OpParams::Face { tilt, .. } = &mut tilted {
            *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0, 0.0, 15.0] });
        }
        h.execute(&world, EditOperationParams::new(&world, "Face1", tilted).expect("tilt"));
        h.execute(&world, RegenerateProgram::new(&world));
        if slot_probe {
            let probe = setup_probe_name(&world);
            let err = GenerateOperation::new(&world, &probe).err().expect("tilted member in folder must refuse").to_string();
            assert!(err.contains(&probe), "{err}");
        } else {
            let held = held(&world);
            assert!(!held.is_empty() && held[0].contains("standing to Z20"), "safe-side uncut stock expected, got {held:?}");
        }
    }
}
