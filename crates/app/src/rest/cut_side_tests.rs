//! Pins of #9365: the box over a carried stock ends at a face that an earlier setup
//! cut, also when that face is a side now, and only a chain with such a side gets
//! the salt. The true extent comes from the corners of the faced stock, put through
//! the turns. Provenance: our own synthetic fixtures; no vendor material.

use flecs_ecs::prelude::World;

use super::*;
use crate::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::cube;
use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::schema::{Location, PatternKind};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

const EDGE: [f64; 3] = [90.0, 0.0, 0.0];

fn face(top: f64, to: f64) -> OpParams {
    let mut p = seed_params(OpType::Face.ordinal());
    let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut p else { panic!("a face") };
    (*clearance_z, *cut_z, *top_z) = (Height::fixed(50.0), Height::fixed(to), Some(Height::fixed(top)));
    (*stepdown, *stepover) = (Some(4.0), 2.4);
    p
}

/// A stock 30 mm high that Setup1 faces to `to` with a tool of `dia`, then a setup
/// for each of `turns` (degrees about X, Y and Z), and the operation "Reader" in the
/// last one. Without a turn the stock stays as it lies. The second model, `blank`,
/// lets a round lie down.
fn faced(shape: StockShape, dia: f64, to: Option<f64>, turns: &[[f64; 3]]) -> (World, String) {
    let w = crate::world::new_world();
    let mut h = History::default();
    let name = if dia > 6.0 { "EM-1200-2FL" } else { "EM-0600-4FL" };
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("end mill");
    h.execute(&w, AddTool::new(&w, "Mill", mill).expect("tool"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
    if matches!(shape, StockShape::Cylinder { .. }) {
        h.execute(&w, ImportModel::from_mesh("blank", cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 30.0))));
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, shape, Location::default()).expect("stock"));
    if let Some(to) = to {
        h.execute(&w, CreateOperation::new(&w, "Face1", "Mill", SrcRef::Stock, face(30.0, to)).expect("face"));
        h.execute(&w, GenerateOperation::new(&w, "Face1").expect("face path"));
    }
    let mut last = "Setup1".to_owned();
    for (i, turn) in turns.iter().enumerate() {
        let next = format!("Setup{}", i + 2);
        h.execute(&w, CreateSetup::new(&w, Some(&next), Some(&last)).expect("setup"));
        if *turn == [0.0; 3] {
            h.execute(&w, SetSetupStockSource::new(&w, &next, StockSource::FromPrevious).expect("carry"));
        } else {
            h.execute(&w, AlignPartToSetup::angles(&w, &next, *turn).expect("turn"));
        }
        last = next;
    }
    h.execute(&w, ActivateSetup::new(&w, Some(&last)).expect("activate"));
    h.execute(&w, CreateOperation::new(&w, "Reader", "Mill", SrcRef::Stock, reader()).expect("reader"));
    (w, last)
}

/// The plate on its edge has its top at Z43.
fn reader() -> OpParams {
    face(43.0, 40.0)
}

fn plate() -> StockShape {
    StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }
}

/// The bounds that the laws read, and the bounds of the columns alone.
fn read(w: &World, setup: &str, dia: f64) -> (Bounds, Bounds) {
    let (_, block) = crate::rest::carried_stock_block(w, "Reader", Some(setup)).expect("carry").expect("a carried block");
    let (body, dex) = crate::rest::carried_stock_body(w, "Reader", Some(setup), dia / 2.0, block, crate::stock_sim::TiltRead::Covering).expect("carry").expect("a carried body");
    (body, crate::rest::bounds_in(&dex, block).expect("columns"))
}

/// The box of the stock with its top at `to`, `half` mm wide on each side, in the last setup.
fn real(w: &World, setups: usize, half: f64, to: f64) -> Bounds {
    let mut points: Vec<Point3> = (0..8).map(|i| Point3::new([-half, half][i & 1], [-half, half][(i >> 1) & 1], [0.0, to][i >> 2])).collect();
    for i in 1..setups {
        let turn = crate::stock_sim::carry::carry_turn(w, &format!("Setup{i}"), &format!("Setup{}", i + 1)).expect("turn");
        points.iter_mut().for_each(|p| *p = turn.apply(*p));
    }
    points.iter().map(|p| (*p, *p)).reduce(both).expect("points")
}

/// How far the sides of `a` end inside `b`, and how far they stand past it.
fn short_and_past(a: Bounds, b: Bounds) -> (f64, f64) {
    let inside = [a.0.x - b.0.x, a.0.y - b.0.y, b.1.x - a.1.x, b.1.y - a.1.y];
    (inside.into_iter().fold(0.0, f64::max), inside.into_iter().fold(0.0, |m, d| m.max(-d)))
}

/// The heights of the issue, at the four turns that stand the plate on an edge. The
/// box is never short, and past the face only where the columns are too.
#[test]
fn the_box_ends_at_the_faced_side() {
    let mut columns_short: f64 = 0.0;
    for (dia, to) in [(12.0, 28.0), (12.0, 29.5), (6.0, 29.0), (6.0, 27.9), (12.0, 27.5)] {
        for turn in [EDGE, [-90.0, 0.0, 0.0], [0.0, 90.0, 0.0], [0.0, -90.0, 0.0]] {
            let (w, last) = faced(plate(), dia, Some(to), &[turn]);
            let (body, columns) = read(&w, &last, dia);
            let real = real(&w, 2, 40.0, to);
            let ((short, past), (was_short, was_past)) = (short_and_past(body, real), short_and_past(columns, real));
            let what = format!("{dia} mm to Z{to}, {turn:?}: {body:?}, columns {columns:?}, real {real:?}");
            assert!(short < 1e-9, "{what}");
            assert!(past <= was_past + 2e-6, "{what}");
            columns_short = columns_short.max(was_short);
        }
    }
    assert!(columns_short > 0.2, "the columns alone end in the metal, by {columns_short} mm");
}

/// The turn that reads the body again is not the last one.
#[test]
fn the_faced_side_is_read_after_a_later_turn_about_z() {
    for spin in [[90.0, 0.0, 180.0], [90.0, 0.0, 90.0], [0.0; 3]] {
        let (w, last) = faced(plate(), 12.0, Some(28.0), &[EDGE, spin]);
        let (body, columns) = read(&w, &last, 12.0);
        let real = real(&w, 3, 40.0, 28.0);
        assert!(short_and_past(columns, real).0 > 0.2, "{spin:?}: the columns are short: {columns:?}, real {real:?}");
        let (short, past) = short_and_past(body, real);
        assert!(short < 1e-9 && past < 2e-6, "{spin:?}: {body:?}, real {real:?}");
    }
}

/// The read of the sides takes seconds on a body with many cuts (#9408). All operations of
/// a setup, and the post, ask for the same body: its sides are read one time. A new cut
/// ahead makes a new body, and that one is read again.
#[test]
fn the_sides_of_a_body_are_read_one_time() {
    let reads = || crate::rest::carried_cache::SIDE_READS.with(std::cell::Cell::get);
    let (w, last) = faced(plate(), 12.0, Some(28.0), &[EDGE]);
    let mut h = History::default();
    let start = reads();
    for i in 0..4 {
        let name = format!("Reader{i}");
        h.execute(&w, CreateOperation::new(&w, &name, "Mill", SrcRef::Stock, reader()).expect("reader"));
        h.execute(&w, GenerateOperation::new(&w, &name).expect("path"));
        let _ = crate::posting::post_setup_unwritten(&w);
        let _ = read(&w, &last, 12.0);
    }
    assert_eq!(reads() - start, 1, "one body, one read of its sides");
    let before = read(&w, &last, 12.0).0;
    h.execute(&w, ActivateSetup::new(&w, Some("Setup1")).expect("Setup1"));
    h.execute(&w, CreateOperation::new(&w, "Face2", "Mill", SrcRef::Stock, face(28.0, 25.0)).expect("face"));
    h.execute(&w, GenerateOperation::new(&w, "Face2").expect("face path"));
    h.execute(&w, ActivateSetup::new(&w, Some(&last)).expect("Setup2"));
    let after = read(&w, &last, 12.0).0;
    assert_eq!(reads() - start, 2, "a new cut, a new body");
    let real = real(&w, 2, 40.0, 25.0);
    let (short, past) = short_and_past(after, real);
    assert!(short < 1e-9 && past < 2e-6 && before != after, "{before:?}, {after:?}, real {real:?}");
}

/// A round of 80 mm lies on its side in Setup2.
#[test]
fn the_faced_side_of_a_round_is_read() {
    let (w, last) = faced(StockShape::Cylinder { diameter: 80.0, height: 30.0 }, 12.0, Some(28.0), &[EDGE]);
    let (body, columns) = read(&w, &last, 12.0);
    let real = real(&w, 2, 40.0, 28.0);
    assert!(short_and_past(columns, real).0 > 0.2, "{columns:?}, real {real:?}");
    assert!(short_and_past(body, real).0 < 1e-6, "{body:?}, real {real:?}");
}

/// In a pattern folder the grids of the copies have no exact record. The face of
/// Setup1 also cuts the whole plate as the copy 5 mm along sees it.
#[test]
fn the_faced_side_is_read_in_a_pattern_folder() {
    let (w, last) = faced(plate(), 12.0, Some(28.0), &[EDGE]);
    let mut h = History::default();
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 5.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["Reader".to_owned()]).expect("folder"));
    let (body, columns) = read(&w, &last, 12.0);
    let real = real(&w, 2, 40.0, 28.0);
    assert!(short_and_past(columns, real).0 > 0.2, "{columns:?}, real {real:?}");
    let (short, past) = short_and_past(body, real);
    assert!(short < 1e-9 && past < 2e-6, "{body:?}, real {real:?}");
}

/// Out to the face, by the half cell where no face is known, and not past the block.
#[test]
fn a_side_moves_out_to_the_metal() {
    let at = |v: f64| (Point3::new(-v, -v, 0.0), Point3::new(v, v, 9.0));
    let side = |held: f64, block: f64| {
        let (lo, hi) = out(at(10.0), at(held), 0.5, at(block));
        assert!(lo.x == -hi.x && lo.y == -hi.y && hi.x == hi.y && (lo.z, hi.z) == (0.0, 9.0), "{lo:?}, {hi:?}");
        hi.x
    };
    assert_eq!(side(10.0, 20.0), 10.0);
    assert_eq!(side(10.25, 20.0), 10.25);
    assert_eq!(side(10.25, 10.125), 10.125);
    // The uncut stock ends in the last cell of the columns.
    assert_eq!((side(9.75, 20.0), side(9.75, 9.75)), (10.0, 9.75));
    // A ridge between two lines stands more than the half cell out (#9392).
    assert_eq!((side(10.75, 20.0), side(10.75, 10.625)), (10.75, 10.625));
    // A film inside, no limit, no number.
    for held in [9.5, 9.0, f64::INFINITY, f64::NAN] {
        assert_eq!(side(held, 20.0), 10.5, "{held}");
    }
}

/// Only a chain with a cut, and a turn that reads the body again after it.
#[test]
fn only_a_chain_with_a_cut_side_has_the_salt() {
    let salted = |to: Option<f64>, turns: &[[f64; 3]]| {
        let (w, last) = faced(plate(), 12.0, to, turns);
        let stamp = |before: bool| {
            SKIP_SIDE_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "Mill", &SrcRef::Stock, &reader(), "Reader", Some(&last)).expect("digest");
            SKIP_SIDE_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    assert!(salted(Some(28.0), &[EDGE]), "on its edge");
    assert!(salted(Some(28.0), &[EDGE, [90.0, 0.0, 180.0]]), "on its edge, then turned about Z");
    assert!(!salted(None, &[EDGE]), "nothing cut");
    assert!(!salted(Some(28.0), &[[0.0; 3]]), "not turned");
    assert!(!salted(Some(28.0), &[[180.0, 0.0, 0.0]]), "upside down");
    assert!(!salted(Some(28.0), &[]), "its own stock");
}

/// A path that was stored before the repair is out of date.
#[test]
fn a_path_stored_before_the_repair_reads_stale() {
    stored_before(&SKIP_SIDE_SALT);
}

/// The same for a path from between the two repairs (#9392).
#[test]
fn a_path_stored_before_the_cusp_repair_reads_stale() {
    stored_before(&SKIP_CUSP_SALT);
}

/// The same for a path from before the reads of thin metal and steep flanks (#9670).
#[test]
fn a_path_stored_before_the_thin_metal_repair_reads_stale() {
    stored_before(&SKIP_THIN_SALT);
}

/// The same for a path from before the side of a ball ramp (#9887).
#[test]
fn a_path_stored_before_the_ball_ramp_repair_reads_stale() {
    stored_before(&SKIP_RAMP_SALT);
}

/// The same for a path from before thin metal between walls that are not parallel (#10215).
#[test]
fn a_path_stored_before_the_slanted_rib_repair_reads_stale() {
    stored_before(&SKIP_SLANTED_SALT);
}

fn stored_before(salt: &'static std::thread::LocalKey<std::cell::Cell<bool>>) {
    let (w, _) = faced(plate(), 12.0, Some(28.0), &[EDGE]);
    let mut h = History::default();
    let status = || status_of(&w, &crate::model::find_by_name(&w, "Reader").expect("op"));
    salt.with(|c| c.set(true));
    h.execute(&w, GenerateOperation::new(&w, "Reader").expect("old path"));
    let before = status();
    salt.with(|c| c.set(false));
    assert!(before == OpStatus::Ok && status() == OpStatus::Stale);
    let why = format!("{:?}", crate::posting::post_setup_unwritten(&w).expect_err("refused"));
    assert!(why.contains("regenerate before posting"), "{why}");
    h.execute(&w, GenerateOperation::new(&w, "Reader").expect("new path"));
    assert!(status() == OpStatus::Ok);
}
