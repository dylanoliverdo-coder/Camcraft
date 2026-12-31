//! #9212: copies in a setup whose stock an earlier setup cut. Two parts can stand nearer to each other than their uncut blocks
//! could, so the uncut shape does not prove that a copy stands on the first block.
//! Provenance: our own synthetic fixtures, with the rows of a probe of this change.

use camcraft_app::commands::{CreateOperation, CreatePatternFolder, GenerateOperation, ImportModel, SetPatternInstanceEnabled};
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;

use super::*;

/// A block of 100 x 40 x 30. With `trim` Setup1 cuts Y5 to Y20 away through the whole height, so a part of 25 is left. Setup2, active,
/// takes that stock.
pub(super) fn trimmed(trim: bool) -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    let narrow = camcraft_app::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 5.0, 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", narrow));
    if trim {
        d.activate("Setup1");
        let mut slot = super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, 12.5), Point2::new(60.0, 12.5), 15.0, Height::fixed(0.0));
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
        d.activate("Setup2");
    }
    d
}

fn folder(d: &mut Doc, member: &str, (dir, count, spacing): ([f64; 3], u32, f64), off: &[u32]) {
    let w = &d.world;
    let kind = PatternKind::Linear { dir, count, spacing };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
    let key = folder_of_member(w, member).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    d.generate(member);
}

/// The hop at Z12 past the ends of the part at Y `y`, with copies `by` apart along Y-. The holder has a radius of 10.
fn held(trim: bool, y: f64, (count, by): (u32, f64), off: &[u32]) -> bool {
    let mut d = trimmed(trim);
    let _ = hop(&mut d, [(-61.0, y), (61.0, y)]);
    folder(&mut d, "Drill1", ([0.0, -1.0, 0.0], count, by), off);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let named = tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. }));
    assert_eq!(named, posting::post_setup_unwritten(&d.world).is_err(), "{:?}", tp.warnings);
    named
}

/// The holder is 2 mm in the front of the part at Y-28, and 5 mm clear of it at Y-35.
#[test]
fn a_copy_can_have_a_part_of_its_own_nearer_than_the_uncut_block_is_wide() {
    for by in [30.0, 26.0, 39.0, 41.0] {
        assert!(held(true, -28.0, (2, by), &[1]), "only copy 2, {by} away: through its own part");
    }
    assert!(held(true, -28.0, (2, 30.0), &[]), "both copies");
    assert!(held(true, -28.0, (2, 30.0), &[2]), "only copy 1");
    assert!(!held(true, -35.0, (2, 30.0), &[1]), "clear of each part");
    assert!(held(false, -28.0, (2, 30.0), &[1]), "not cut: the first place is read as for a hop in no folder");
}

/// At Y-52 the first place is 22 mm clear of the first part and of a part 60 away, and the holder is in the front of one at 30.
#[test]
fn the_part_of_copy_2_is_read_from_copy_3() {
    // Copy 2 at Y-30 has a part from Y-50 to Y-25. Copy 1 of the hop is 2 mm in it, and so is copy 2 in the part of copy 3.
    assert!(held(true, -58.0, (3, 30.0), &[]), "through the part of the next copy");
    assert!(!held(false, -35.0, (3, 5.0), &[]), "one uncut plate for the three, and clear of it");
    assert!(held(true, -35.0, (3, 30.0), &[]), "the holder of copy 1 reaches Y-25, 0 to 20 mm in the part of copy 2");
    assert!(held(true, -35.0, (2, 30.0), &[]), "the same with two copies: the uncut blocks would be one plate");
    assert!(held(true, -58.0, (257, 30.0), &[]), "more copies than are read one by one: the low hop is held");
}

/// Setup1 cuts a room, at the first place only or at each copy. In a setup with a carried stock the rapid of a mill in the room goes under
/// the uncut top, and the post holds it. In a folder the answer is the same path with the same findings, whatever the copies have.
#[test]
fn a_path_that_is_held_in_no_folder_is_the_answer_in_a_folder() {
    let mill = |radius: f64, top: f64, bottom: f64| {
        let mut p = disc_at(-20.0, -8.0);
        if let OpParams::Circular { radius: r, top_z, bottom_z, clearance_z, retract_z, .. } = &mut p {
            (*r, *top_z, *bottom_z, *clearance_z, *retract_z) = (radius, Height::fixed(top), Height::fixed(bottom), Height::fixed(55.0), Some(Height::fixed(40.0)));
        }
        p
    };
    let row = ([1.0, 0.0, 0.0], 2, 30.0);
    for (trim, each) in [(false, false), (true, false), (true, true)] {
        let mut d = trimmed(trim);
        d.activate("Setup1");
        d.add("Room", "Mill", SrcRef::Stock, mill(10.0, 30.0, 16.0));
        if each {
            folder(&mut d, "Room", row, &[]);
        }
        d.activate("Setup2");
        d.add("Inside", "Mill", SrcRef::Stock, mill(6.0, 16.0, 12.0));
        let read = |d: &Doc| {
            let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Inside").expect("op")).expect("path");
            (tp.path.moves.clone(), tp.warnings.clone(), posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
        };
        let alone = read(&d);
        assert!(alone.2.is_err(), "trim {trim}: held in no folder");
        folder(&mut d, "Inside", row, &[]);
        assert_eq!(read(&d), alone, "trim {trim}, the room at each copy {each}");
    }
}

/// What Setup1 leaves of the block: x0, x1, y0, y1.
type Part = [f64; 4];

/// The drill at `holes` with a holder of `holder` mm that starts 12 over the tip, in Setup2 on `part`, with only the copies `on`. Held at
/// Generate or at the post.
fn refused(part: Part, (holes, holder, hop_z): ([Hole; 2], f64, f64), (dir, count, by): ([f64; 3], u32, f64), on: &[u32]) -> bool {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    let left = camcraft_app::geometry::cube(Point3::new(part[0], part[2], 0.0), Point3::new(part[1], part[3], 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", left));
    d.activate("Setup1");
    let block: Part = [-50.0, 50.0, -20.0, 20.0];
    for side in (0..4).filter(|k| part[*k] != block[*k]) {
        // The slot lies along the side, from the part to past the block.
        let (wide, past) = ((part[side] - block[side]).abs() + 4.0, if side % 2 == 0 { -1.0 } else { 1.0 });
        let mid = part[side] + 0.5 * past * wide;
        let mut slot = super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            let ends = if side < 2 { [(mid, -30.0), (mid, 30.0)] } else { [(-60.0, mid), (60.0, mid)] };
            (*a, *b, *width, *bottom_z) = (Point2::new(ends[0].0, ends[0].1), Point2::new(ends[1].0, ends[1].1), wide, Height::fixed(0.0));
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
    }
    d.activate("Setup2");
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: holder, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, hop_z, 3.0);
    if let OpParams::Drill { holes: at, .. } = &mut params {
        at.iter_mut().zip(holes).for_each(|(h, (x, y))| (h.xy.x, h.xy.y) = (x, y));
    }
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
    let kind = PatternKind::Linear { dir, count, spacing: by };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    let key = folder_of_member(w, "Drill1").expect("a folder").0;
    for n in (1..=count).filter(|n| !on.contains(n)) {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, n, false).expect("copy"));
    }
    let Ok(made) = GenerateOperation::new(w, "Drill1") else { return true };
    d.history.execute(w, made);
    posting::post_setup_unwritten(&d.world).is_err()
}

const BACK: [f64; 3] = [0.0, -1.0, 0.0];
const AHEAD: [f64; 3] = [0.0, 1.0, 0.0];

/// A low hop past the ends of a part that is nearer than the uncut block is wide. The holder is 6 mm in the part of copy 2.
#[test]
fn a_low_hop_at_a_copy_with_copy_1_off_is_held_on_each_cut_part() {
    let ends = |y: f64| [(-61.0, y), (61.0, y)];
    for (part, y, way, by) in [([-50.0, 50.0, -5.0, 20.0], -8.5, BACK, 30.0), ([-50.0, 50.0, -20.0, 14.0], 19.0, AHEAD, 39.0), ([-50.0, 50.0, -20.0, 5.0], -25.0, BACK, 39.0), ([-50.0, 50.0, 0.0, 20.0], -5.0, BACK, 23.0)] {
        assert!(refused(part, (ends(y), 14.0, 12.0), (way, 2, by), &[2]), "{part:?}, {by} apart");
    }
    let across = [(-18.0, -31.0), (-18.0, 31.0)];
    assert!(refused([-10.0, 50.0, -20.0, 20.0], (across, 20.0, 12.0), ([-1.0, 0.0, 0.0], 2, 68.0), &[2]), "cut in X");
}

/// The holder sinks to Z20 in the part beside the hole, 10 mm under its top. That is read at the first place too, also when copy 1 is
/// off.
#[test]
fn a_holder_beside_the_hole_is_read_at_the_first_place_with_copy_1_off() {
    let holes = |y: f64| [(-20.0, y), (20.0, y)];
    for (part, y, holder, way, count, by) in [
        ([-50.0, 50.0, -10.0, 20.0], -18.0, 20.0, BACK, 2, 39.0),
        ([-50.0, 50.0, 0.0, 20.0], 23.5, 20.0, AHEAD, 2, 21.0),
        ([-50.0, 50.0, -20.0, 5.0], 13.0, 20.0, AHEAD, 3, 19.0),
        ([-50.0, 50.0, -20.0, 10.0], 13.5, 14.0, AHEAD, 2, 31.0),
    ] {
        assert!(refused(part, (holes(y), holder, 31.0), (way, count, by), &[count]), "{part:?}, the holes at Y{y}");
    }
    // The holder is 6 mm clear of the first part. A second block that is not cut fits 39 away too, and at copy 2 the holder is in it (#9319).
    assert!(refused([-50.0, 50.0, -10.0, 20.0], (holes(-26.0), 20.0, 31.0), (BACK, 2, 39.0), &[2]), "an uncut block can stand at copy 2");
    assert!(!refused([-50.0, 50.0, -10.0, 20.0], (holes(-26.0), 20.0, 31.0), (BACK, 2, 39.0), &[1]), "only copy 1: 6 mm clear of the part");
    assert!(!refused([-50.0, 50.0, -10.0, 20.0], (holes(-31.0), 20.0, 31.0), (BACK, 2, 39.0), &[2]), "clear of an uncut block too");
}

/// Nothing is cut narrower: a Slot in the back half of the block and the drill have a folder each, with copies 3 and 4 on. At copy 3
/// the drill goes down into the block of copy 4. The holder in the block of the first place refuses it, as in no folder.
#[test]
fn a_drill_whose_first_place_is_refused_stays_refused_at_the_other_copies() {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-45.0, 10.0), Point2::new(45.0, 10.0), 20.0);
    }
    d.add("Slot", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 8.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(23.5, 31.0, 3.0);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes.iter_mut().zip([-20.0, 20.0]).for_each(|(h, x)| h.xy.x = x);
    }
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
    folder(&mut d, "Slot", (AHEAD, 4, 40.0), &[1, 2]);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: AHEAD, count: 4, spacing: 40.0 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    let key = folder_of_member(w, "Drill1").expect("a folder").0;
    for n in [1, 2] {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, n, false).expect("copy"));
    }
    assert!(GenerateOperation::new(w, "Drill1").is_err(), "the holder sinks into the block of the first place");
}

/// Setup1 has a Face down to Z10 with only its copy 2 on, 1 mm beside copy 1: the program clears the whole block. #9101 does not count it
/// for an operation in no folder, and so not for a member of another folder. Setup2 takes that stock and has the drill at X `x`.
fn after_a_face_that_does_not_count(declared: Option<f64>, x: f64, (r, clear): (f64, f64)) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    let mut face = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut face {
        (*clearance_z, *cut_z, *top_z) = (Height::fixed(55.0), Height::fixed(10.0), Some(Height::fixed(30.0)));
        (*stepdown, *stepover) = (Some(4.0), 2.4);
    }
    d.add("Face", "Mill", SrcRef::Stock, face);
    folder(&mut d, "Face", ([1.0, 0.0, 0.0], 2, 1.0), &[1]);
    d.activate("Setup2");
    if let Some(top) = declared {
        d.declare(full(100.0, 40.0, top));
    }
    let w = &d.world;
    let tool = Tool { diameter: 4.0, flute_len: 40.0, shank_d: 4.0, shank_len: 30.0, holder_d: 4.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, clear, 2.0);
    if let OpParams::Drill { holes, clearance_z, retract_z, top_z, .. } = &mut params {
        holes.truncate(1);
        holes[0].xy.x = x;
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(clear), None, Height::fixed(r));
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    d
}

/// The post holds the first job by a note (the drill cuts carried stock over the declared one) and the second one by a check that reads the
/// stock again at the post (the first traverse is under the top of the block). In a folder the two are held too.
#[test]
fn a_hold_that_is_no_finding_of_the_path_stays_in_a_folder() {
    for (what, declared, x, heights, words) in [
        ("a note", Some(12.0), 0.0, (31.0, 55.0), "outside this setup's declared stock"),
        ("the first traverse", None, 80.0, (14.0, 15.0), "comes from an unknown X/Y"),
    ] {
        let mut d = after_a_face_that_does_not_count(declared, x, heights);
        let post = |d: &Doc| posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
        let alone = post(&d).expect_err(what);
        assert!(alone.contains(words), "{what}: {alone}");
        folder(&mut d, "Drill1", ([1.0, 0.0, 0.0], 2, 60.0), &[]);
        let inside = post(&d).expect_err(what);
        assert!(inside.contains(words), "{what}: {inside}");
    }
}

/// The program of Setup1 leaves nothing of the block for a drill in no folder: a Face through it. The carried body is then empty, and the
/// first traverse is read against the uncut block. A copy that the Face does not reach has stock to Z10, which is lower than that block,
/// and does not clear the finding.
#[test]
fn a_stock_that_only_the_copies_have_clears_no_first_traverse() {
    let mut d = Doc::new(30.0, None);
    // The part is out of the way of the cuts.
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    d.history.execute(w, ImportModel::from_mesh("part", camcraft_app::geometry::cube(Point3::new(100.0, 40.0, 0.0), Point3::new(104.0, 44.0, 2.0))));
    d.activate("Setup1");
    let deep = |x: f64, z: f64, half: f64| {
        let mut slot = super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            (*a, *b, *width, *bottom_z) = (Point2::new(x - half, 0.0), Point2::new(x + half, 0.0), 60.0, Height::fixed(z));
        }
        slot
    };
    let row = ([1.0, 0.0, 0.0], 2, 240.0);
    d.add("Low", "Mill", SrcRef::Stock, deep(0.0, 10.0, 60.0));
    folder(&mut d, "Low", row, &[]);
    d.add("Through", "Mill", SrcRef::Stock, deep(0.0, -1.0, 60.0));
    d.activate("Setup2");
    let w = &d.world;
    let tool = Tool { diameter: 4.0, flute_len: 40.0, shank_d: 4.0, shank_len: 30.0, holder_d: 4.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, 15.0, 2.0);
    if let OpParams::Drill { holes, clearance_z, retract_z, top_z, .. } = &mut params {
        holes.truncate(1);
        holes[0].xy.x = 80.0;
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(15.0), None, Height::fixed(14.0));
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let post = |d: &Doc| posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    let words = "comes from an unknown X/Y";
    let alone = post(&d).expect_err("in no folder");
    assert!(alone.contains(words), "{alone}");
    folder(&mut d, "Drill1", row, &[]);
    let inside = post(&d).expect_err("in a folder");
    assert!(inside.contains(words), "{inside}");
}

/// Setup1 has one slot along X in a folder: copy 1 is past the block at Y28.5, and copy 2 cuts Y5 to Y20 away. So a part of 25 is left, and
/// a second one fits 27 away.
fn trimmed_by_copy_2(off: &[u32]) -> Doc {
    let mut d = trimmed(false);
    d.activate("Setup1");
    trim_with_copies(&mut d, off);
    d.activate("Setup2");
    d
}

fn trim_with_copies(d: &mut Doc, off: &[u32]) {
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
        (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, 28.5), Point2::new(60.0, 28.5), 15.0, Height::fixed(0.0));
    }
    d.add("Trim", "Mill", SrcRef::Stock, slot);
    folder(d, "Trim", (BACK, 2, 16.0), off);
}

/// #9319: what an operation of Setup1 cut at each copy of its own folder is read, and with copy 1 off nothing is proved. The hop at Y-40
/// goes through a second part that stands from Y-47 to Y-22.
#[test]
fn a_part_that_a_folder_of_setup1_cut_narrower_is_read_as_it_is_left() {
    for off in [&[][..], &[1]] {
        let mut d = trimmed_by_copy_2(off);
        let _ = hop(&mut d, [(-61.0, -40.0), (61.0, -40.0)]);
        folder(&mut d, "Drill1", (BACK, 2, 27.0), &[]);
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "copy 1 of the slot off: {off:?}");
    }
}

/// An operation that comes into Setup1 with copy 1 off counts for no path, and it ends the proof of one part. So it is in the stamp.
#[test]
fn an_operation_of_setup1_that_does_not_count_makes_the_path_stale() {
    let mut d = trimmed(false);
    d.activate("Setup1");
    d.add("Room", "Mill", SrcRef::Stock, disc_at(-20.0, 0.0));
    d.activate("Setup2");
    let _ = hop(&mut d, [(-61.0, -40.0), (61.0, -40.0)]);
    folder(&mut d, "Drill1", (BACK, 2, 27.0), &[]);
    assert!(d.fresh("Drill1"));
    d.activate("Setup1");
    trim_with_copies(&mut d, &[1]);
    d.activate("Setup2");
    assert!(!d.fresh("Drill1"), "the part can be narrower now");
    assert!(posting::post_setup_unwritten(&d.world).is_err());
}

/// A slot of Setup1 that cuts only air, at Y60 and at Y44. The answer is the same with its copy 1 on and off.
#[test]
fn a_copy_of_setup1_that_goes_on_or_off_does_not_change_the_proof() {
    let at = |off: &[u32]| {
        let mut d = trimmed(false);
        d.activate("Setup1");
        let mut slot = super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
            (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, 60.0), Point2::new(60.0, 60.0), 15.0, Height::fixed(0.0));
        }
        d.add("Trim", "Mill", SrcRef::Stock, slot);
        folder(&mut d, "Trim", (BACK, 2, 16.0), off);
        d.activate("Setup2");
        let w = &d.world;
        let long = Tool { diameter: 6.0, flute_len: 60.0, shank_d: 6.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Long", long).expect("tool"));
        let mut hop = drill(-40.0, 12.0, 3.0);
        if let OpParams::Drill { holes, .. } = &mut hop {
            holes.iter_mut().zip([-61.0, 61.0]).for_each(|(h, x)| h.xy.x = x);
        }
        d.add("Hop", "Long", SrcRef::Entity("part".into()), hop);
        folder(&mut d, "Hop", (BACK, 2, 27.0), &[]);
        posting::post_setup_unwritten(&d.world).is_err()
    };
    assert_eq!(at(&[]), at(&[1]));
    assert!(!at(&[]), "one plate that nothing cut: the hop is in front of it");
}
