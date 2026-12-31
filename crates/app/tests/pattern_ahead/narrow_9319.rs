//! #9319: an earlier setup made the part narrower, so two parts can stand nearer to each other than their uncut blocks could. A shift
//! that is shorter than the uncut block proves no plate there, and copy 2 has a part of its own with no hole in it.
//! Provenance: our own synthetic jobs, from the table of the issue.

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::setup_stock::StockSource;

use super::*;

#[path = "two_parts_9270.rs"]
mod two_parts;

/// The block from X-12 to X28. With `trim` Setup1 cuts X13 to X28 away through the whole height, so a part of 25 is left. Setup2 takes
/// that stock.
fn narrowed(trim: bool) -> (World, History) {
    let (w, mut h) = in_setup1();
    if trim {
        add(&w, &mut h, "Trim", &side(20.5)).expect("the side is cut away");
    }
    setup2(&w, &mut h);
    (w, h)
}

/// The slot along Y through the whole height, 15 wide about X `x`.
fn side(x: f64) -> Op {
    let mut o = mill(OpType::Slot, TOP, 0.0, false);
    if let OpParams::Slot { a, b, width, retract_z, entry, stepover, .. } = &mut o.p {
        (*a, *b, *width, *retract_z, *entry, *stepover) = (Point2::new(x, -30.0), Point2::new(x, 30.0), 15.0, None, Entry3D::Plunge, 2.4);
    }
    (o.tool, o.src) = (Tool { flute_len: 31.0, shank_d: 6.0, shank_len: 30.0, ..cat("EM-0600-4FL") }, SrcRef::Stock);
    o
}

fn setup2(w: &World, h: &mut History) {
    h.execute(w, CreateSetup::new(w, None, Some("Setup1")).expect("Setup2"));
    h.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::FromPrevious).expect("carry"));
}

fn in_setup1() -> (World, History) {
    let (w, mut h) = world(BLOCK, camcraft_app::geometry::cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 1.0)));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(8.0, 0.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, at).expect("stock"));
    (w, h)
}

/// Generate and post of the reader with a copy at X `at`, after a drill at the first place only or in the same folder.
fn answer(trim: bool, (ahead, o): &(Op, Op), at: f64, both: bool) -> Result<(), String> {
    let (w, mut h) = narrowed(trim);
    add(&w, &mut h, AHEAD, ahead).expect("the drill");
    add(&w, &mut h, OP, o).expect("in no folder");
    let kind = PatternKind::Linear { dir: [at.signum(), 0.0, 0.0], count: 2, spacing: at.abs() };
    folder(&w, &mut h, &kind, if both { &[AHEAD, OP] } else { &[OP] });
    generate(&w, &mut h, AHEAD).expect("the drill again");
    generate(&w, &mut h, OP)?;
    post(&w).map(|_| ())
}

#[test]
fn a_copy_nearer_than_the_uncut_block_can_have_a_part_of_its_own() {
    let rows = [("tap", (drill(5.0, &[0.0], (TOP, TOP, 4.0)), tap())), ("thread", (drill(6.6, &[0.0], (TOP, TOP, 4.0)), thread()))];
    for (what, row) in &rows {
        // At X25.5 copy 2 is where Setup1 cut the side of the first part away: a part of its own was never cut there.
        for pitch in [-26.0, -30.0, -41.0, 25.5, 30.0, 41.0] {
            let why = answer(true, row, pitch, false).expect_err(what);
            assert!(why.contains("copy 2") && why.contains("not drilled yet"), "{what}, {pitch}: {why}");
            answer(true, row, pitch, true).unwrap_or_else(|e| panic!("{what}, {pitch}, the drill in the folder: {e}"));
        }
        // An uncut block of 40: copy 2 is past the edge of the one plate, in air.
        for pitch in [-26.0, -30.0] {
            answer(false, row, pitch, false).unwrap_or_else(|e| panic!("{what}, {pitch}, one plate: {e}"));
        }
    }
}

/// #9871: Setup1 made the part narrower and drilled a hole at the place of copy 2, and that hole is no copy. At 40 mm copy 2 can have a
/// block of its own with that hole in it. A pitch a rounding step under the block keeps the answer of a shorter one: what Setup1 cut
/// there was the first part. The longer shift of #9402 would hold less here, so this reader takes the shift as it is.
#[test]
fn a_hole_of_an_earlier_setup_beside_the_first_part_is_no_hole_at_a_rounded_pitch() {
    for (pitch, counts) in [(40.0, true), (1.574_803 * 25.4, false), (1.5748 * 25.4, false), (40.0 - 0.0127, false), (39.9, false)] {
        let (w, mut h) = in_setup1();
        add(&w, &mut h, "Trim", &side(20.5)).expect("the side is cut away");
        add(&w, &mut h, "Beside", &drill(5.0, &[-pitch], (TOP, TOP, 4.0))).expect("a hole at the place of copy 2");
        setup2(&w, &mut h);
        add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (TOP, TOP, 4.0))).expect("the drill");
        add(&w, &mut h, OP, &tap()).expect("in no folder");
        folder(&w, &mut h, &PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing: pitch }, &[OP]);
        generate(&w, &mut h, AHEAD).expect("the drill again");
        let made = generate(&w, &mut h, OP);
        assert_eq!(made.is_ok(), counts, "{pitch}: {made:?}");
        if let Err(why) = made {
            assert!(why.contains("copy 2") && why.contains("not drilled yet"), "{pitch}: {why}");
        }
    }
}

/// Setup1 drilled one hole or the two in the plate: the plate meets itself after the shift, so it is one part, and
/// what Setup1 cut at the place of copy 2 counts there.
#[test]
fn a_plate_that_an_earlier_setup_cut_inside_stays_one_plate() {
    for holes in [&[0.0][..], &[0.0, 30.0]] {
        let (w, mut h) = world(PLATE, camcraft_app::geometry::cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 1.0)));
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        let at = Location { pos: Point3::new(PLATE.at, 0.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: PLATE.long, dy: 40.0, dz: TOP }, at).expect("stock"));
        for (i, x) in holes.iter().enumerate() {
            add(&w, &mut h, &format!("A{}", i + 1), &drill(5.0, &[*x], (TOP, TOP, 4.0))).expect("a hole in Setup1");
        }
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        add(&w, &mut h, OP, &tap()).expect("in no folder");
        folder(&w, &mut h, &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 30.0 }, &[OP]);
        let made = generate(&w, &mut h, OP);
        assert_eq!(made.is_ok(), holes.len() == 2, "{holes:?}: {made:?}");
        assert_eq!(post(&w).is_ok(), holes.len() == 2, "{holes:?}");
    }
}

/// The trim is in a folder of Setup1, and its copy 2 or its copy 1 is off. First it cuts only air, so the tap has one plate and posts. The
/// trim is made again with other moves, or its folder gets another pitch: a part of 25 can be left, and the tap is out of date. The enabled
/// places do not move with the pitch where copy 2 is off, and no reader but the proof counts the trim where copy 1 is off.
#[test]
fn a_tap_after_a_trim_that_is_made_again_is_out_of_date() {
    use camcraft_app::commands::{ChangeTool, EditOperationParams, EditPatternFolder, PatternEdit};
    let job = |off: &[u32]| {
        let (w, mut h) = in_setup1();
        add(&w, &mut h, "Trim", &side(60.5)).expect("in air");
        let apart = |spacing: f64| PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing };
        folder(&w, &mut h, &apart(25.0), &["Trim"]);
        change(&w, "Trim", |d| d.disabled_instances = off.to_vec());
        generate(&w, &mut h, "Trim").expect("in air");
        setup2(&w, &mut h);
        add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (TOP, TOP, 4.0))).expect("the drill");
        add(&w, &mut h, OP, &tap()).expect("in no folder");
        folder(&w, &mut h, &apart(26.0), &[OP]);
        generate(&w, &mut h, AHEAD).expect("a drill reads the tap after it");
        generate(&w, &mut h, OP).expect("one plate");
        post(&w).expect("one plate, and copy 2 is in air");
        assert_eq!(status(&w, OP), OpStatus::Ok);
        (w, h)
    };
    let old = |w: &World, h: &mut History, what: &str| {
        generate(w, h, "Trim").expect("the trim again");
        assert_eq!(status(w, OP), OpStatus::Stale, "{what}");
        assert!(post(w).is_err(), "{what}");
        let why = generate(w, h, OP).expect_err(what);
        assert!(why.contains("copy 2") && why.contains("not drilled yet"), "{what}: {why}");
    };
    for off in [&[1][..], &[2], &[]] {
        let (w, mut h) = job(off);
        h.execute(&w, EditOperationParams::new(&w, "Trim", side(45.5).p).expect("edit"));
        old(&w, &mut h, &format!("20 mm nearer, off {off:?}"));

        let (w, mut h) = job(off);
        let key = folder_of_member(&w, "Trim").expect("a folder").0;
        let kind = PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing: 40.0 };
        h.execute(&w, EditPatternFolder::new(&w, &key, &PatternEdit { kind: Some(kind), ..Default::default() }).expect("pitch"));
        old(&w, &mut h, &format!("a pitch of 40, off {off:?}"));

        let (w, mut h) = job(off);
        h.execute(&w, ChangeTool::new(&w, "T-Trim", Tool { diameter: 7.0, ..side(0.0).tool }).expect("a wider tool"));
        assert_eq!(status(&w, OP), OpStatus::Stale, "a wider tool, off {off:?}");
    }
}
