//! #9809: what stands at a place that is not on the first part is the uncut block of Setup1, 30 high, whatever made the stock of the later setup
//! lower or narrower. One table: where that stock comes from, each reader of the copies, and how far the second place is.
//! Provenance: our own synthetic fixtures, specced from the jobs of the three reviews.
//!
//! Gate map (#9809): covers app::operation (stands_there, rapid_copies, blocks_beside), app::rest (one_part).

use camcraft_app::commands::SetPatternInstanceEnabled;
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::pattern_folder::folder_of_member;

use super::*;

#[path = "edge_at_a_copy_10200.rs"]
mod edge;

fn stock(dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx: 100.0, dy, dz }
}

const SOURCES: [&str; 8] =
    ["own, faced", "own, probed", "own, narrow", "own, faced, carried on", "carried, faced", "carried, probed", "carried, narrow", "carried, faced, carried on"];

/// Setup1 has the block of 100 x 40 x 30 and cuts it as `from` says. The last setup is active and sees what is left.
fn source(from: &str) -> Doc {
    let own = from.starts_with("own");
    let mut d = block(from.contains("narrow"), if own { StockSource::Own } else { StockSource::FromPrevious });
    d.activate("Setup1");
    if from.contains("probed") {
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Probe", catalog_tool("PRB-0400")).expect("probe tool"));
        let mut touch = crate::declared_over_9073::probe();
        if let OpParams::Probe { target, .. } = &mut touch {
            *target = [0.0, 0.0, 6.0];
        }
        d.add("Touch", "Probe", SrcRef::Entity("part".into()), touch);
    } else {
        d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    }
    d.activate("Setup2");
    if own {
        d.declare(stock(40.0, 10.0));
    }
    if from.contains("carried on") {
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), None).expect("Setup3"));
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        d.activate("Setup3");
    }
    d
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Reader {
    /// The hop between two holes, at Z12 along Y.
    Rapid,
    /// A feed at Z8 that ends 7 mm in front of Y. The holder is 20 wide from Z20 on, and the cutter 6.
    Feed,
    /// A feed straight down to Z27 at Y, with a mill that does not cut at its centre.
    Plunge,
    /// The first traverse at Z25. Y is no matter.
    Traverse,
}

/// "Op" for `reader`, at `y`.
fn operation(d: &mut Doc, reader: Reader, y: f64) {
    let w = &d.world;
    let part = SrcRef::Entity("part".into());
    match reader {
        Reader::Rapid | Reader::Traverse => {
            d.history.execute(w, AddTool::new(w, "Drill", Tool { flute_len: 60.0, ..catalog_tool("DR-0600") }).expect("tool"));
            let mut params = drill(if reader == Reader::Rapid { y } else { 0.0 }, 12.0, 3.0);
            if let OpParams::Drill { holes, clearance_z, .. } = &mut params {
                if reader == Reader::Rapid {
                    (holes[0].xy.x, holes[1].xy.x) = (-61.0, 61.0);
                } else {
                    *clearance_z = Height::fixed(25.0);
                }
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Drill", part, params).expect("drill"));
        }
        Reader::Feed => {
            let mut params = slot_across(0.0, 45.0);
            if let OpParams::Slot { a, b, width, top_z, bottom_z, stepdown, .. } = &mut params {
                (*a, *b, *width) = (Point2::new(0.0, y - 35.0), Point2::new(0.0, y - 7.0), 6.0);
                (*top_z, *bottom_z, *stepdown) = (Height::fixed(11.0), Height::fixed(8.0), 4.0);
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Short", part, params).expect("feed"));
        }
        Reader::Plunge => {
            let mill = Tool { center_cutting: false, flute_len: 20.0, shank_d: 6.0, holder_d: 20.0, ..catalog_tool("EM-0600-4FL") };
            d.history.execute(w, AddTool::new(w, "Flat", mill).expect("tool"));
            // The contour goes down 18.292 and 7.058 beside the middle of the coupon: at X-48, 2 mm in the end of the block. The slot ends in
            // front of the coupon.
            let coupon = camcraft_app::geometry::cube(Point3::new(-76.292, y + 2.058, 24.0), Point3::new(-56.292, y + 12.058, 30.0));
            d.history.execute(w, ImportModel::from_mesh("coupon", coupon));
            let mut params = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, stepdown, entry, .. } = &mut params {
                (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(27.0), 3.0);
                (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
                *entry = camcraft_app::machining3d::Entry3D::Plunge;
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Flat", SrcRef::Entity("coupon".into()), params).expect("plunge"));
        }
    }
}

/// "Op" at `y`, and the second place `pitch` along Y-: copy 2 of a slot of 20 mm ahead of it, or copy 2 of itself.
fn job(from: &str, reader: Reader, (pitch, y): (f64, f64), own_copy: bool) -> Doc {
    let mut d = source(from);
    if !own_copy {
        let mut slot = slot_across(0.0, 45.0);
        if let OpParams::Slot { bottom_z, .. } = &mut slot {
            *bottom_z = Height::fixed(7.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
    }
    operation(&mut d, reader, y);
    folder_of(&mut d, if own_copy { "Op" } else { "Slot" }, 2, pitch);
    generate_ahead(&mut d);
    d
}

fn generate_ahead(d: &mut Doc) {
    for op in ["Trim", "Trim2", "Touch", "Face", "Slot"] {
        if model::find_by_name(&d.world, op).is_some() {
            d.generate(op);
        }
    }
}

/// The job is held, by the law of `reader`. A job that posts has no finding.
fn held(d: &mut Doc, reader: Reader, what: &str) -> bool {
    let made = match GenerateOperation::new(&d.world, "Op") {
        Ok(made) => made,
        Err(e) => {
            assert_eq!(reader, Reader::Traverse, "{what}: {e}");
            return true;
        }
    };
    d.history.execute(&d.world, made);
    let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path").path.clone();
    let (warnings, posted) = answer(d, "Op", &what.replace([' ', ',', ':'], "-"));
    let rapid = |at: &usize| path.moves[*at].kind == MoveKind::Rapid;
    let of_reader = |w: &Warning| match (reader, w) {
        (Reader::Rapid, Warning::RapidInStock { .. }) | (Reader::Plunge, Warning::CenterCutPlunge { .. }) | (Reader::Traverse, _) => true,
        (Reader::Rapid, Warning::ShankHit { at, .. }) => rapid(at),
        (Reader::Feed, Warning::ShankHit { at, .. }) => !rapid(at),
        // Only a note that the cut is deeper than the flutes.
        (Reader::Feed, Warning::FluteShort { .. }) => true,
        _ => false,
    };
    assert!(warnings.iter().all(of_reader), "{what}: {warnings:?}");
    assert_eq!(warnings.is_empty(), posted.is_ok(), "{what}: {warnings:?}, {posted:?}");
    posted.is_err()
}

/// The second place is 45 along Y-, clear of the first block, or 40, so that the two touch, or 30, inside the uncut block. There it is one part,
/// but for a part that Setup1 cut 20 wide. Then a second block can stand there. "Op" goes along the far side of it, 15 past its middle.
fn table(reader: Reader) {
    let mut wrong = Vec::new();
    for from in SOURCES {
        for (pitch, own_copy) in [(45.0, false), (40.0, false), (30.0, false), (40.0, true)] {
            let second = pitch >= 40.0 || from.contains("narrow");
            // The feed ends in front of the block, and the stock that is carried after a probe is 30 high itself.
            let y = -pitch - if reader == Reader::Feed { 20.0 } else { 15.0 };
            let first = reader == Reader::Traverse && from == "carried, probed";
            let what = format!("{reader:?}: {from}, {pitch} beside, its own copy {own_copy}");
            let mut d = job(from, reader, (pitch, y), own_copy);
            let held = held(&mut d, reader, &what);
            if held != (second || first) {
                wrong.push(format!("{what}: held {held}"));
            }
            if held && reader == Reader::Rapid {
                assert!(d.fresh("Op"), "{what}");
                d.activate("Setup1");
                d.declare(stock(40.0, 40.0));
                assert!(!d.fresh("Op"), "{what}: the block of Setup1 is higher now");
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_rapid_meets_the_uncut_block_at_a_copy() {
    table(Reader::Rapid);
}

#[test]
fn a_holder_on_a_feed_meets_the_uncut_block_at_a_copy() {
    table(Reader::Feed);
}

#[test]
fn a_plunge_meets_the_uncut_block_at_a_copy() {
    table(Reader::Plunge);
}

#[test]
fn a_first_traverse_meets_the_uncut_block_at_a_copy() {
    table(Reader::Traverse);
}

/// The slot ahead is cut at that copy too, in the same setup, so "Op" goes through air there.
#[test]
fn what_the_setup_cuts_at_that_copy_is_air() {
    for reader in [Reader::Rapid, Reader::Plunge] {
        for from in SOURCES {
            let what = format!("in the slot, {reader:?}: {from}");
            assert!(!held(&mut job(from, reader, (45.0, -45.0), false), reader, &what), "{what}");
        }
    }
}

/// The folder of the face in Setup1, against the drill in Setup2, whose second place is 45 along Y-.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Faced {
    /// Three copies.
    SamePitch,
    OtherPitch,
    /// This one of the three is off.
    Off(u32),
    /// Setup2 turns the part by 180 about Z, so its Y- is the Y+ of Setup1.
    Turned,
    /// The face goes 1 mm lower and is not generated again.
    Edited,
}

/// A row of parts: Setup1 faces each one and Setup2 drills each one. The drill hops at Z12 over the middle of the part. Or only a slot has the
/// copy, and the drill hops one time, over the far side of the second part.
fn row_of_parts(from: StockSource, faced: Faced, own_copy: bool) -> Doc {
    let mut d = block(false, from);
    d.activate("Setup1");
    d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    folder_of(&mut d, "Face", 3, if faced == Faced::OtherPitch { 50.0 } else { 45.0 });
    if let Faced::Off(n) = faced {
        face_copy_off(&mut d, n);
    }
    if faced == Faced::Turned {
        let w = &d.world;
        d.history.execute(w, camcraft_app::commands::AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 180.0]).expect("turn"));
    }
    d.activate("Setup2");
    if from == StockSource::Own {
        d.declare(stock(40.0, 10.0));
    }
    if own_copy {
        operation(&mut d, Reader::Rapid, 0.0);
        folder_of(&mut d, "Op", 2, 45.0);
    } else {
        let mut slot = slot_across(0.0, 45.0);
        if let OpParams::Slot { bottom_z, .. } = &mut slot {
            *bottom_z = Height::fixed(7.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        operation(&mut d, Reader::Rapid, -60.0);
        folder_of(&mut d, "Slot", 2, 45.0);
    }
    generate_ahead(&mut d);
    if faced == Faced::Edited {
        let w = &d.world;
        d.history.execute(w, EditOperationParams::new(w, "Face", face_to(9.0)).expect("params"));
    }
    d
}

fn face_copy_off(d: &mut Doc, n: u32) {
    let w = &d.world;
    let key = folder_of_member(w, "Face").expect("a folder").0;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, n, false).expect("copy"));
}

/// What an earlier setup cut from the block at the copy is off it, where its own folder made that cut there and the stock is carried. Behind an
/// own stock each such job was held before, and stays so.
#[test]
fn a_row_of_parts_that_the_setup_before_faced_posts() {
    let mut wrong = Vec::new();
    for from in [StockSource::FromPrevious, StockSource::Own] {
        for faced in [Faced::SamePitch, Faced::OtherPitch, Faced::Off(2), Faced::Off(3), Faced::Turned, Faced::Edited] {
            for own_copy in [true, false] {
                // A turned setup has no own stock in the same hold.
                if from == StockSource::Own && faced == Faced::Turned {
                    continue;
                }
                let what = format!("{from:?}, {faced:?}, its own copy {own_copy}");
                let mut d = row_of_parts(from, faced, own_copy);
                let made = GenerateOperation::new(&d.world, "Op").unwrap_or_else(|e| panic!("{what}: {e}"));
                d.history.execute(&d.world, made);
                let (warnings, posted) = answer(&d, "Op", &format!("row-{from:?}-{faced:?}-{own_copy}"));
                let right = faced == Faced::SamePitch && from == StockSource::FromPrevious;
                if (warnings.is_empty(), posted.is_ok()) != (right, right) {
                    wrong.push(format!("{what}: {warnings:?}, {posted:?}"));
                }
                if right {
                    assert!(d.fresh("Op"), "{what}");
                    face_copy_off(&mut d, 3);
                    assert!(!d.fresh("Op"), "{what}: a copy of the face is off now");
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Setup2 turns the row by 180 about Z and Setup3 holds it in the same way. So the Y- of Setup3 is the Y+ of Setup1, where no block is faced, and the
/// job is held. It is held also without the check of the turn in `made_at_each_copy`, so these rows do not pin that line.
#[test]
fn a_turn_between_two_earlier_setups_is_held() {
    for (turn, own_copy) in [(0.0, true), (0.0, false), (180.0, true), (180.0, false)] {
        let mut d = block(false, StockSource::FromPrevious);
        d.activate("Setup1");
        d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
        folder_of(&mut d, "Face", 3, 45.0);
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), None).expect("Setup3"));
        for name in ["Setup2", "Setup3"].into_iter().filter(|_| turn > 0.0) {
            d.history.execute(w, camcraft_app::commands::AlignPartToSetup::angles(w, name, [0.0, 0.0, turn]).expect("turn"));
        }
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        d.activate("Setup3");
        if !own_copy {
            let mut slot = slot_across(0.0, 45.0);
            if let OpParams::Slot { bottom_z, .. } = &mut slot {
                *bottom_z = Height::fixed(7.0);
            }
            d.add("Slot", "Mill", SrcRef::Stock, slot);
        }
        operation(&mut d, Reader::Rapid, if own_copy { 0.0 } else { -60.0 });
        folder_of(&mut d, if own_copy { "Op" } else { "Slot" }, 2, 45.0);
        generate_ahead(&mut d);
        let what = format!("three setups, turned {turn}, its own copy {own_copy}");
        assert_eq!(held(&mut d, Reader::Rapid, &what), turn > 0.0, "{what}");
    }
}

/// Setup2 faces each part of the row itself, and Setup1 has only a tilted cut at each one. The columns do not follow that cut, so it gives no credit, and
/// the face of Setup2 still counts for the second part. Over the first part each low rapid is held after a tilted cut, by the law of the first place.
#[test]
fn a_tilted_cut_before_leaves_the_face_of_the_setup_as_a_cut() {
    let mut d = block(false, StockSource::FromPrevious);
    d.activate("Setup1");
    tilted_disc(&mut d, 30.0);
    folder_of(&mut d, "Disc", 3, 45.0);
    d.generate("Disc");
    d.activate("Setup2");
    d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    folder_of(&mut d, "Face", 3, 45.0);
    operation(&mut d, Reader::Rapid, -45.0);
    ["Face", "Op"].into_iter().for_each(|op| d.generate(op));
    // The usual machine has no axis that tilts, so the program does not post.
    let warnings = answer(&d, "Op", "disc-and-a-face").0;
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Setup1 cuts 15 mm off the side of Y-, and Setup2 has that side on top. Copy 2 of a slot of Setup1 is 45 along Y-, so 45 higher here. The hop
/// is over the block that is cut and under the uncut one. The note says how high the uncut one is, and has the 45 one time.
#[test]
fn the_note_has_the_height_of_the_uncut_block_one_time() {
    for count in [2, 3, 4] {
        let mut d = block(false, StockSource::FromPrevious);
        d.activate("Setup1");
        let mut trim = slot_across(-17.5, 60.0);
        if let OpParams::Slot { width, bottom_z, .. } = &mut trim {
            (*width, *bottom_z) = (25.0, Height::fixed(0.0));
        }
        d.add("Trim", "Mill", SrcRef::Stock, trim);
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(5.0, 45.0));
        folder_of(&mut d, "Slot", count, 45.0);
        let w = &d.world;
        d.history.execute(w, camcraft_app::commands::AlignPartToSetup::angles(w, "Setup2", [-90.0, 0.0, 0.0]).expect("turn"));
        d.activate("Setup2");
        generate_ahead(&mut d);
        let b = camcraft_app::setup_stock::effective_stock_aabb(&d.world, Some("Setup2")).expect("the block");
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Drill", Tool { flute_len: 60.0, ..catalog_tool("DR-0600") }).expect("tool"));
        let mut params = drill(0.5 * (b.min.y + b.max.y), b.max.z + 37.0, b.max.z - 20.0);
        if let OpParams::Drill { holes, clearance_z, .. } = &mut params {
            (holes[0].xy.x, holes[1].xy.x) = (-61.0, 61.0);
            *clearance_z = Height::fixed(b.max.z + 45.0 * f64::from(count));
        }
        d.history.execute(w, CreateOperation::new(w, "Op", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        d.generate("Op");
        let notes = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path").path.notes.clone();
        let high = format!("up to Z{:.3} at most", b.max.z + 45.0 * f64::from(count - 1));
        let stock: Vec<_> = notes.iter().filter(|n| n.contains("a rapid goes into stock")).collect();
        assert!(!stock.is_empty() && stock.iter().all(|n| n.contains(&high)), "{count} blocks, {high}: {notes:?}");
        // A cut ahead does not end such a hold at an edge (#10200), so the note does not offer it.
        assert!((count > 2 || stock.iter().any(|n| n.ends_with("over the uncut block"))) && !stock.iter().any(|n| n.contains("cut that stock ahead")), "{count} blocks: {notes:?}");
        assert!(answer(&d, "Op", "high").1.is_err());
    }
}
