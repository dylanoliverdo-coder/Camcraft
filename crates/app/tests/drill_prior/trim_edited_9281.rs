//! #9281, #9319: an operation of Setup1 in a folder can make the part narrower at a copy, also when it counts for no other reader. So it is
//! in the proof of one part and in the stamp of a member in Setup2.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreateOperation, CreatePatternFolder, EditOperationParams, EditPatternFolder, ImportModel, PatternEdit, SetPatternInstanceEnabled};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;

use super::*;

/// A slot along X from the top to the bottom, 20 mm wide. Its copy 2 is 16 mm nearer to the front, and cuts from Y `from` to the back.
fn trim(from: f64) -> OpParams {
    let mut slot = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
        let y = from + 10.0 + 16.0;
        (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, y), Point2::new(60.0, y), 20.0, Height::fixed(0.0));
    }
    slot
}

fn folder(d: &mut Doc, member: &str, spacing: f64, off: &[u32]) {
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
    let key = folder_of_member(w, member).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    d.generate(member);
}

/// Setup1 has the trim from Y `from` in a folder, with its copy 2 `apart`. Setup2 has a hop at Z12 past the two ends of the block, at Y-40
/// in front of it, and its copy 2 is 27 away. The drill is long and has no wide shank: only the cutter can meet the block.
fn job(from: f64, apart: f64, off: &[u32]) -> Doc {
    job_at(-40.0, from, apart, off)
}

/// The same with the hop at Y `y`.
fn job_at(y: f64, from: f64, apart: f64, off: &[u32]) -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    let narrow = camcraft_app::geometry::cube(Point3::new(-50.0, -15.0, 0.0), Point3::new(50.0, 0.0, 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", narrow));
    d.activate("Setup1");
    d.add("Trim", "Mill", SrcRef::Stock, trim(from));
    folder(&mut d, "Trim", apart, off);
    d.activate("Setup2");
    let w = &d.world;
    let long = Tool { flute_len: 60.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Long", long).expect("tool"));
    let mut hop = drill(y, 12.0, 3.0);
    if let OpParams::Drill { holes, .. } = &mut hop {
        holes.iter_mut().zip([-61.0, 61.0]).for_each(|(h, x)| h.xy.x = x);
    }
    d.add("Hop", "Long", SrcRef::Entity("part".into()), hop);
    folder(&mut d, "Hop", 27.0, &[]);
    d
}

/// The program posts. When it does not, the hop of a path that is up to date is named, and nothing else is.
fn posts(d: &Doc) -> bool {
    let ok = posting::post_setup_unwritten(&d.world).is_ok();
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Hop").expect("op")).expect("path");
    assert!(!d.fresh("Hop") || ok != tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{ok} {:?}", tp.warnings);
    ok
}

/// A part from Y-20 to Y15 meets itself 27 away, so there is one part and the hop is clear. One from Y-20 to Y5 does not, and a second part
/// can stand from Y-47 on. Only copy 2 of the trim is in the block, so it must be laid on the part, on or off.
#[test]
fn a_trim_at_copy_2_of_its_folder_makes_the_part_narrower() {
    for off in [&[][..], &[1], &[2]] {
        assert!(posts(&job(15.0, 16.0, off)), "35 wide, off {off:?}");
        for (y, clear) in [(-40.0, false), (-31.0, false), (-26.0, false), (-52.0, true)] {
            assert_eq!(posts(&job_at(y, 5.0, 16.0, off)), clear, "25 wide, the hop at Y{y}, off {off:?}");
        }
    }
}

/// The trim is made again with other moves, or its folder with an other pitch: the hop is out of date, also where no other reader counts
/// the trim.
#[test]
fn a_trim_that_is_made_again_makes_the_path_stale() {
    for off in [&[][..], &[1], &[2]] {
        let mut d = job(15.0, 16.0, off);
        assert!(posts(&d) && d.fresh("Hop"), "off {off:?}");
        let w = &d.world;
        d.history.execute(w, EditOperationParams::new(w, "Trim", trim(5.0)).expect("edit"));
        d.generate("Trim");
        assert!(!d.fresh("Hop") && !posts(&d), "a second part fits now, off {off:?}");
        d.generate("Hop");
        assert!(!posts(&d), "off {off:?}");

        // Copy 2 of the trim shows that a block can stand there (#9280): 60 away the hop goes through it, 100 away it is clear of it.
        assert_eq!(posts(&job(5.0, 60.0, off)), off == [2], "a block that the trim shows at the hop, off {off:?}");
        let mut d = job(5.0, 100.0, off);
        assert!(posts(&d), "copy 2 of the trim is in front of the block, off {off:?}");
        let w = &d.world;
        let key = folder_of_member(w, "Trim").expect("a folder").0;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 16.0 };
        d.history.execute(w, EditPatternFolder::new(w, &key, &PatternEdit { kind: Some(kind), ..Default::default() }).expect("pitch"));
        d.generate("Trim");
        assert!(!d.fresh("Hop"), "off {off:?}");
    }
}

/// An operation of Setup1 that has no path yet proves nothing: what it will cut is not known. The hop is held, and not only by the post
/// that waits for the trim.
#[test]
fn an_operation_of_setup1_with_no_path_ends_the_proof() {
    let mut d = job(15.0, 16.0, &[]);
    assert!(posts(&d));
    d.activate("Setup1");
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, "Later", "Mill", SrcRef::Stock, trim(5.0)).expect("operation"));
    d.activate("Setup2");
    d.generate("Hop");
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Hop").expect("op")).expect("path");
    assert!(tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{:?}", tp.warnings);
}
