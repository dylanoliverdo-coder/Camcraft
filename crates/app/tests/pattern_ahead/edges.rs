//! The edges of #9212: the end of a plate, two blocks, the point of a drill,
//! a turned setup, and each number that the stamp holds. Provenance: our own tests.

use super::*;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup};
use camcraft_app::setup_align::AlignPreset;

const DEEP: (f64, f64, f64) = (TOP, TOP, 4.0);

fn row(dir: [f64; 3], spacing: f64) -> PatternKind {
    PatternKind::Linear { dir, count: 2, spacing }
}

/// The plate ends inside the reach of copy 2: past its edge nothing stands, so the path stays as it is.
#[test]
fn nothing_stands_past_the_edge_of_the_plate() {
    let high = TOP + 6.0;
    // Copy 2 stands at X60. The plate ends at X61, and the slot goes on to X82.
    let b = Block { long: 81.0, at: 20.5, top: high };
    let mut slot = mill(OpType::Slot, TOP, 12.0, false);
    if let OpParams::Slot { b, .. } = &mut slot.p {
        *b = Point2::new(17.0, 0.0);
    }
    let low = camcraft_app::geometry::cube(Point3::new(-18.0, -18.0, 0.0), Point3::new(18.0, 18.0, 6.0));
    let (w, mut h, _, alone) = job_of(low, b, "a Face over the plate", &face(high), &slot);
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(generate(&w, &mut h, OP).expect("in the folder").moves, alone.moves);
    post(&w).expect("it posts");
}

/// The one copy that is on has a hole past the edge of the plate: it is drilled in air, and nothing there is refused.
#[test]
fn a_hole_past_the_edge_of_the_plate_is_drilled_in_air() {
    let (w, mut h) = world(PLATE, part());
    add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], DEEP)).expect("a hole of its own");
    add(&w, &mut h, "A2", &drill(5.0, &[30.0], DEEP)).expect("a hole with copies");
    folder(&w, &mut h, &row([1.0, 0.0, 0.0], 50.0), &["A2"]);
    let alone = add(&w, &mut h, OP, &drill(5.0, &[0.0, 35.0], DEEP)).expect("alone");
    folder(&w, &mut h, &row([1.0, 0.0, 0.0], 50.0), &[OP]);
    change(&w, OP, |d| d.disabled_instances = vec![1]);
    assert_eq!(generate(&w, &mut h, OP).expect("a hole at X85").moves, alone.moves);
}

/// Only copy 2 is on, and the plate ends in its reach: the raw stock of the first place does not come back there.
#[test]
fn the_edge_of_the_plate_holds_for_the_one_copy_that_is_on() {
    let high = TOP + 6.0;
    let b = Block { long: 82.0, at: 21.0, top: high };
    for o in [mill(OpType::Circular, TOP, 12.0, false), mill(OpType::Slot, TOP, 12.0, false), drill(5.0, &[0.0], (TOP + 2.0, TOP, 5.0))] {
        let (w, mut h, _, alone) = job(b, "a Face over the plate", &face(high), &o);
        folder(&w, &mut h, &ROW, &[OP]);
        change(&w, OP, |d| d.disabled_instances = vec![1]);
        assert_eq!(generate(&w, &mut h, OP).expect("copy 2").moves, alone.moves);
        post(&w).expect("it posts");
    }
}

/// Two blocks: a hole beside the place of copy 2 opens nothing there.
#[test]
fn a_block_of_its_own_stands_whole_but_for_its_own_cuts() {
    let (w, mut h, _, _) = job(BLOCK, "tap", &drill(5.0, &[0.0], DEEP), &tap());
    add(&w, &mut h, "A2", &drill(4.0, &[10.0], DEEP)).expect("the hole beside it");
    h.execute(&w, camcraft_app::commands::ReorderOperation::new(&w, "A2", OP, false).expect("ahead"));
    // Its second copy is at X65, in the second block and 5 mm beside its place.
    folder(&w, &mut h, &row([1.0, 0.0, 0.0], 55.0), &["A2"]);
    folder(&w, &mut h, &ROW, &[OP]);
    let why = generate(&w, &mut h, OP).expect_err("copy 2 has a hole beside its place");
    assert!(why.contains("not drilled yet") && why.contains("copy 2 of pattern folder"), "{why}");
}

/// A flat drill at the first place and one with a point at the second, to the same depth: the point stands in the way.
#[test]
fn the_point_of_the_drill_is_read_at_each_copy() {
    let to = (TOP, TOP, 8.5);
    let flat = |xs: &[f64]| {
        let o = drill(5.0, xs, to);
        Op { tool: Tool { tip_angle: 180.0, ..o.tool }, ..o }
    };
    for (second, open) in [(flat(&[APART]), true), (drill(5.0, &[APART], to), false)] {
        let (w, mut h, _, _) = job(PLATE, "tap", &flat(&[0.0]), &tap());
        add(&w, &mut h, "A2", &second).expect("the second place");
        h.execute(&w, camcraft_app::commands::ReorderOperation::new(&w, "A2", OP, false).expect("ahead"));
        folder(&w, &mut h, &ROW, &[OP]);
        assert_eq!(generate(&w, &mut h, OP).is_ok(), open);
    }
}

/// The drill of the first setup has a folder along +Y. Turned over about X, its second hole is on the other side.
#[test]
fn a_folder_of_an_earlier_setup_is_read_through_the_turn() {
    for (dir, open) in [([0.0, -1.0, 0.0], true), ([0.0, 1.0, 0.0], false)] {
        let (w, mut h) = world(PLATE, beside());
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (TOP, TOP, -3.0))).expect("the first setup");
        folder(&w, &mut h, &row([0.0, 1.0, 0.0], 12.0), &[AHEAD]);
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, AlignPartToSetup::preset(&w, "Setup2", AlignPreset::FlipX).expect("flip"));
        add(&w, &mut h, OP, &tap()).expect("alone");
        clean(&w);
        folder(&w, &mut h, &row(dir, 12.0), &[OP]);
        let got = generate(&w, &mut h, OP);
        assert_eq!(got.is_ok(), open, "{dir:?}: {:?}", got.err());
    }
}

/// A mill opened the hole of copy 2 from the other side: through the plate it counts, and with a thin rest it does not.
#[test]
fn a_hole_that_a_mill_made_in_an_earlier_setup_is_read_too() {
    let bore = |x: f64, bottom: f64| {
        let mut o = mill(OpType::Circular, TOP, bottom, false);
        if let OpParams::Circular { center, radius, .. } = &mut o.p {
            (*center, *radius) = (Point2::new(x, 0.0), 2.5);
        }
        o
    };
    for (bottom, open) in [(-1.0, true), (0.3, false)] {
        let (w, mut h) = world(PLATE, beside());
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (TOP, TOP, -3.0))).expect("the first place");
        add(&w, &mut h, "A2", &bore(APART, bottom)).expect("the second place");
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, AlignPartToSetup::preset(&w, "Setup2", AlignPreset::FlipX).expect("flip"));
        let alone = add(&w, &mut h, OP, &tap()).expect("alone");
        clean(&w);
        folder(&w, &mut h, &ROW, &[OP]);
        let got = generate(&w, &mut h, OP);
        assert_eq!(got.is_ok(), open, "down to Z{bottom}: {:?}", got.err());
        assert!(!open || path_of(&w, OP).moves == alone.moves);
    }
}

/// Each number of the copies is in the stamp, also where no operation ahead cuts them all, before and after.
#[test]
fn each_place_is_in_the_stamp() {
    let (w, mut h, _, _) = job(PLATE, "tap", &drill(5.0, &[0.0, APART], DEEP), &tap());
    folder(&w, &mut h, &ROW, &[OP]);
    generate(&w, &mut h, OP).expect("one drill for both");
    assert_eq!(status(&w, OP), OpStatus::Ok);
    change(&w, OP, |d| d.kind = row([1.0, 0.0, 0.0], 50.0));
    assert_eq!(status(&w, OP), OpStatus::Stale, "the copies of the tap moved");

    let (w, mut h, _, _) = job(PLATE, "tap", &drill(5.0, &[0.0, 30.0], DEEP), &tap());
    folder(&w, &mut h, &row([1.0, 0.0, 0.0], 30.0), &[AHEAD]);
    folder(&w, &mut h, &ROW, &[OP]);
    generate(&w, &mut h, OP).expect("the second hole of the second copy of the drill");
    assert_eq!(status(&w, OP), OpStatus::Ok);
    change(&w, AHEAD, |d| d.kind = row([1.0, 0.0, 0.0], 40.0));
    assert_eq!(status(&w, OP), OpStatus::Stale, "the copies of the drill moved");
}
