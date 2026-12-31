//! #9618: a path with a leaning move in a pattern folder does not post, at
//! no copy and through no door of the post.
//!
//! `operation::rapid_stack` reads the shank and the holder on a leaning rapid
//! at the first place only. That is safe while no leaning path posts at a
//! second place, and the one thing that holds it is the refusal in
//! `cl::transform::copies`. **When `copies` learns to carry a leaning move,
//! these tests go red: read the leaning rapids at each copy first (#9618).**
//!
//! Each way to a program is `posting_streams` (`validate_unit`, `build_unit`)
//! -> `posting_pattern::path_for` -> `copies`. `path_for` gives the bare path
//! only to an operation without a shift, and a folder always has one: the
//! commands and the project reader refuse a folder with each copy off.
//!
//! Provenance: our own tests over the invented trunnion of
//! `ac_trunnion_swing`; no vendor material consulted.
//!
//! Gate map: covers app::posting (posting_pattern, posting_streams),
//! cl::transform (copies).

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{CreatePatternFolder, History, SetPatternInstanceEnabled};
use camcraft_app::geometry::Point3;
use camcraft_app::posting;
use camcraft_app::schema::{PatternKind, PatternOrder};
use flecs_ecs::prelude::*;

use super::{doc, op_of, LEAN};

const SAYS: &str = "a tilted (A/B) move";
const ORDERS: [PatternOrder; 2] = [PatternOrder::ByTool, PatternOrder::ByPart];

/// An upright approach, one rapid that leans, and an upright way out. No
/// feed leans: the rapid alone must hold the post.
fn leaning_link() -> Toolpath {
    let (a, b) = (Point3::new(-10.0, 0.0, 100.0), Point3::new(10.0, 0.0, 100.0));
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, a, a, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Rapid, a, b, None).with_axis(LEAN),
        Move::new(MoveKind::Feed, b, Point3::new(10.0, 5.0, 100.0), Some(300.0)).with_axis([0.0, 0.0, 1.0]),
    ])
}

/// FIVE1 in a folder of `count` copies, less the copies `off`, fresh.
fn in_folder(path: Toolpath, order: PatternOrder, count: u32, off: &[u32]) -> World {
    let world = doc([0.0; 3], vec![path]);
    let mut h = History::default();
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing: 60.0 };
    h.execute(&world, CreatePatternFolder::new(&world, &kind, order, &["FIVE1".to_string()]).expect("folder"));
    for n in off {
        h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", *n, false).expect("copy off"));
    }
    // The path is set by hand, so it gets its stamp in the same way.
    let (e, mut op, _) = op_of(&world, "FIVE1");
    op.stamp = camcraft_app::operation::op_stamp(&world, &op, "FIVE1");
    e.entity_view(&world).set(op);
    world
}

#[test]
fn a_leaning_rapid_in_a_pattern_folder_has_no_stream() {
    // The same path in no folder has its stream: the folder is the cause.
    let alone = doc([0.0; 3], vec![leaning_link()]);
    posting::stream_records(&alone).expect("a leaning path in no folder has its stream");
    // The same folder with an upright path has its stream: the lean is the cause.
    let mut upright = leaning_link();
    for m in &mut upright.moves {
        *m = m.with_axis([0.0, 0.0, 1.0]);
    }
    for order in ORDERS {
        // Two copies; only the second one on; only the first one on; one copy.
        for (count, off) in [(2, &[][..]), (2, &[1]), (3, &[1, 2]), (2, &[2]), (1, &[])] {
            let world = in_folder(upright.clone(), order, count, off);
            posting::stream_records(&world).unwrap_or_else(|e| panic!("{order:?} {count} less {off:?}: {e}"));
            let world = in_folder(leaning_link(), order, count, off);
            let err = posting::stream_records(&world).expect_err("a leaning path is posted at no copy");
            assert!(err.contains("FIVE1") && err.contains(SAYS), "{order:?} {count} less {off:?}: {err}");
        }
    }
}

#[test]
fn no_door_of_the_post_writes_a_leaning_path_of_a_folder() {
    for order in ORDERS {
        // Only the second copy is on: the program would never cut at the
        // first place, the one that the leaning law reads.
        let world = in_folder(leaning_link(), order, 2, &[1]);
        let dir = std::env::temp_dir().join(format!("camcraft-9618-{}-{order:?}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let doors = [
            ("one file", posting::post_setup(&world, &dir.join("one.nc")).err()),
            ("no file", posting::post_setup_unwritten(&world).err()),
            ("a file for each mount", posting::post_mounts(&world, &dir.join("mounts.nc")).err()),
            ("a file for each operation", posting::post_per_op(&world, &dir, "1001").err()),
        ];
        let written = std::fs::read_dir(&dir).expect("the folder").count();
        let _ = std::fs::remove_dir_all(&dir);
        for (door, err) in doors {
            let err = err.unwrap_or_else(|| panic!("{order:?}, {door}: posted"));
            assert!(err.contains(SAYS), "{order:?}, {door}: {err}");
        }
        assert_eq!(written, 0, "{order:?}: nothing is written");
        // Verify names the copy too, before a post is asked for.
        let said = format!("{:?}", posting::verification_report(&world));
        assert!(said.contains("FIVE1 copy 2 (Pattern1)") && said.contains(SAYS), "{order:?}: {said}");
    }
}

#[test]
fn a_folder_with_each_copy_off_is_refused() {
    // With no copy on, `path_for` would give the bare path to the post.
    let world = in_folder(leaning_link(), PatternOrder::ByTool, 2, &[1]);
    let err = SetPatternInstanceEnabled::new(&world, "Pattern1", 2, false).err().expect("the last copy stays on");
    assert!(err.to_string().contains("at least one copy must stay enabled"), "{err}");
}
