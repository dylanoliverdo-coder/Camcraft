//! Pins of #9336: the box over a carried stock holds the stock at each turn, and
//! only a chain whose box is read in a new way gets the salt. The true extent
//! comes from points on the stock itself, put through the turn between the two
//! setups. Provenance: our own synthetic fixtures; no vendor material.

use super::*;
use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geo2d::Point2;
use crate::geometry::{Mesh, Triangle, cube};
use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::schema::Location;
use crate::setup_stock::StockSource;

const HIGH: f64 = 30.0;
const FLAT: [f64; 3] = [0.0; 3];
const OVER: [f64; 3] = [180.0, 0.0, 0.0];

fn slot() -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } = &mut p else { panic!("a slot") };
    (*a, *b, *width, *stock_to_leave) = (Point2::new(0.0, 0.0), Point2::new(0.0, 5.0), 6.0, 0.0);
    (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(50.0), None, Height::fixed(HIGH), Height::fixed(26.0));
    (*stepdown, *stepover) = (4.0, 2.4);
    p
}

fn round(diameter: f64) -> StockShape {
    StockShape::Cylinder { diameter, height: HIGH }
}

/// The block of [`two_setups`] as a stock from a model.
fn blank() -> StockShape {
    StockShape::FromModel { source: "blank".into() }
}

/// The stock upright on Z0.
fn two_setups(shape: StockShape, turn: [f64; 3]) -> World {
    placed(shape, Location::default(), turn, cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, HIGH)))
}

/// A slot in Setup1, and the operation "Reader" in Setup2, which takes the
/// stock of Setup1 and is turned by `turn` degrees about X, Y and Z. The second
/// model, `blank`, lets a round lean (one part alone takes its round along, and a
/// round that would lean is refused).
fn placed(shape: StockShape, at: Location, turn: [f64; 3], blank: Mesh) -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
    h.execute(&w, AddTool::new(&w, "M6", mill).expect("tool"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 2.0))));
    if turn != FLAT || matches!(shape, StockShape::FromModel { .. }) {
        h.execute(&w, ImportModel::from_mesh("blank", blank));
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, shape, at).expect("stock"));
    h.execute(&w, CreateOperation::new(&w, "Slot1", "M6", SrcRef::Stock, slot()).expect("slot"));
    h.execute(&w, GenerateOperation::new(&w, "Slot1").expect("slot path"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    if turn == FLAT {
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    } else {
        // A turned setup takes the stock of the setup before without a word.
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", turn).expect("turn"));
    }
    h.execute(&w, CreateOperation::new(&w, "Reader", "M6", SrcRef::Stock, slot()).expect("reader"));
    w
}

/// The uncut block of the reader, the bounds of its body, the same bounds by the
/// columns alone, and the cell. A law takes the covering read (#9351), and the
/// probe takes the exact one: the two have the same box.
fn read(w: &World) -> (Bounds, Bounds, Bounds, f64) {
    let setup = Some("Setup2");
    let (_, block) = super::super::carried_stock_block(w, "Reader", setup).expect("carry").expect("a carried block");
    let by = |read| super::super::carried_stock_body(w, "Reader", setup, 3.0, block, read).expect("carry").expect("a carried body");
    let ((body, _), (exact, dex)) = (by(TiltRead::Covering), by(TiltRead::Exact));
    assert!(apart(body, exact) < 1e-4 && (body.1.z - exact.1.z).abs() < 1e-4, "covering {body:?}, exact {exact:?}");
    (block, body, bounds_in(&dex, block).expect("columns"), Columns::of_grid(&dex).cell())
}

/// The largest distance of a side of `a` in XY from the same side of `b`.
fn apart(a: Bounds, b: Bounds) -> f64 {
    [a.0.x - b.0.x, a.0.y - b.0.y, a.1.x - b.1.x, a.1.y - b.1.y].into_iter().fold(0.0, |m, d| m.max(d.abs()))
}

/// Points on the two circles of an upright round (each 0.05 degrees).
fn circles(dia: f64) -> Vec<Point3> {
    let at = |i: u32, z: f64| {
        let (s, c) = (f64::from(i) * std::f64::consts::TAU / 7200.0).sin_cos();
        Point3::new(dia / 2.0 * c, dia / 2.0 * s, z)
    };
    (0..7200).flat_map(|i| [at(i, 0.0), at(i, HIGH)]).collect()
}

fn corners(dx: f64, dy: f64) -> Vec<Point3> {
    let half = [-0.5, 0.5];
    half.iter().flat_map(|x| half.iter().flat_map(move |y| [0.0, HIGH].map(|z| Point3::new(x * dx, y * dy, z)))).collect()
}

/// The box of `points` of Setup1, in Setup2.
fn turned(w: &World, points: &[Point3]) -> Bounds {
    let turn = crate::stock_sim::carry::carry_turn(w, "Setup1", "Setup2").expect("turn");
    let all: Vec<Point3> = points.iter().map(|p| turn.apply(*p)).collect();
    super::super::bounds_of(&all).expect("points")
}

/// Upright and upside down, no side of the box is in the metal.
#[test]
fn the_box_over_a_carried_round_reaches_its_rim() {
    let mut short: f64 = 0.0;
    for turn in [FLAT, OVER] {
        for dia in [31.0, 47.3, 80.0, 100.0, 110.0, 127.0] {
            let (block, body, columns, _) = read(&two_setups(round(dia), turn));
            assert!((block.1.x - block.0.x - dia).abs() < 1e-6, "{dia} mm, {turn:?}: the block is exact: {block:?}");
            assert!(apart(body, block) < 1e-9, "{dia} mm, {turn:?}: {body:?} in {block:?}");
            short = short.max(apart(columns, block));
        }
    }
    assert!(short > 0.1, "the columns alone end in the metal, by {short} mm");
}

/// Each stock at turns that are no quarter turn, about Z and leaning: each side
/// and the top of the box are at the true extent.
#[test]
fn the_box_over_a_turned_stock_reaches_its_true_extent() {
    let stocks = [
        ("80 mm round", round(80.0), circles(80.0)),
        ("100 mm round", round(100.0), circles(100.0)),
        ("110 mm round", round(110.0), circles(110.0)),
        ("model", blank(), corners(80.0, 80.0)),
        ("box", StockShape::Box { dx: 80.1, dy: 61.3, dz: HIGH }, corners(80.1, 61.3)),
    ];
    let mut short: f64 = 0.0;
    for (what, shape, points) in stocks {
        for turn in [[0.0, 0.0, 30.0], [0.0, 0.0, 45.0], [30.0, 0.0, 0.0], [0.0, 45.0, 0.0], [30.0, 0.0, 20.0]] {
            let w = two_setups(shape.clone(), turn);
            let (_, body, columns, cell) = read(&w);
            let real = turned(&w, &points);
            assert!(apart(body, real) < 1e-4, "{what}, {turn:?}: {body:?}, real {real:?}, cell {cell}");
            assert!((body.1.z - real.1.z).abs() < 1e-4, "{what}, {turn:?}: top {}, real {}", body.1.z, real.1.z);
            short = short.max(apart(columns, real));
        }
    }
    assert!(short > 0.2, "the columns alone end in the metal, by {short} mm");
}

/// A stock from a model has the same short side with no turn.
#[test]
fn the_box_over_a_carried_model_reaches_its_faces() {
    let (block, body, columns, _) = read(&two_setups(blank(), FLAT));
    assert_eq!(body, block);
    assert!(apart(columns, block) > 0.1, "{columns:?}");
}

/// A block with four sides whose corners on X are sharp: `half` degrees on each
/// side of the axis, `reach` mm out. Its top is level, or a steep ridge along X.
fn sharp(reach: f64, half: f64, ridge: bool) -> (Mesh, Vec<Point3>) {
    let wide = reach * half.to_radians().tan();
    let ring = [(reach, 0.1), (0.0, wide), (-reach, 0.1), (0.0, -wide)];
    let low = |i: usize| Point3::new(ring[i % 4].0, ring[i % 4].1, -90.0);
    let top = |i: usize| Point3 { z: if ridge && i % 2 == 1 { HIGH - 3.0 * wide } else { HIGH }, ..low(i) };
    let mut t = vec![Triangle::new(top(0), top(1), top(2)), Triangle::new(top(0), top(2), top(3))];
    t.extend([Triangle::new(low(0), low(2), low(1)), Triangle::new(low(0), low(3), low(2))]);
    t.extend((0..4).flat_map(|i| [Triangle::new(low(i), low(i + 1), top(i + 1)), Triangle::new(low(i), top(i + 1), top(i))]));
    (Mesh::from_facets(t), (0..4).flat_map(|i| [low(i), top(i)]).collect())
}

/// Past a sharp corner, and over a steep ridge, the last column with a centre in
/// the metal is more than a cell short.
#[test]
fn the_box_over_a_sharp_model_reaches_its_corners() {
    let (mut short, mut under): (f64, f64) = (0.0, 0.0);
    for turn in [FLAT, OVER, [0.0, 0.0, 30.0], [20.0, 0.0, 10.0]] {
        for (half, ridge) in [(12.0, false), (20.0, false), (30.0, false), (20.0, true)] {
            for reach in [40.0, 40.2] {
                let (mesh, points) = sharp(reach, half, ridge);
                let w = placed(blank(), Location::default(), turn, mesh);
                let (_, body, columns, cell) = read(&w);
                let real = turned(&w, &points);
                let what = format!("{reach} mm, {half} degrees, ridge {ridge}, {turn:?}: {body:?}, real {real:?}");
                assert!(apart(body, real) < 1e-6 && (body.1.z - real.1.z).abs() < 1e-6, "{what}");
                (short, under) = (short.max(apart(columns, real) / cell), under.max((real.1.z - columns.1.z) / cell));
            }
        }
    }
    assert!(short > 1.0 && under > 1.0, "the columns alone end {short} cells inside, and {under} cells under the top");
}

/// A bar that lies along Y with its top at Z30: its widest line is a rim too, also
/// where the bar is turned about its own axis and its mesh ends inside that line.
#[test]
fn the_box_over_a_carried_bar_reaches_its_widest_line() {
    let lying = crate::geometry::quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2);
    for (dia, spin) in [47.3, 80.0, 110.0].into_iter().flat_map(|d| [(d, 0.0), (d, 2.8), (d, 5.625)]) {
        let rot = crate::geometry::quat_mul(lying, crate::geometry::quat_from_axis_angle(2, f64::to_radians(spin)));
        let at = Location { pos: Point3::new(0.0, 60.0, HIGH - dia / 2.0), rot };
        let w = placed(StockShape::Cylinder { diameter: dia, height: 120.0 }, at, FLAT, Mesh::new());
        let (_, block) = super::super::carried_stock_block(&w, "Reader", Some("Setup2")).expect("carry").expect("a carried block");
        assert!((block.1.x - block.0.x - dia).abs() < 1e-6, "{dia} mm, turned {spin}: the block is exact: {block:?}");
        assert!((block.1.z - HIGH).abs() < 1e-6, "{dia} mm, turned {spin}: the top is exact: {block:?}");
        // The grid takes no turned bar: its laws read the block alone.
        if spin == 0.0 {
            let (_, body, ..) = read(&w);
            assert!(apart(body, block) < 1e-9, "{dia} mm: {body:?} in {block:?}");
        }
    }
}

#[test]
fn a_carried_box_at_quarter_turns_reads_as_before() {
    for turn in [FLAT, OVER, [0.0, 0.0, 90.0]] {
        let (_, body, columns, _) = read(&two_setups(StockShape::Box { dx: 80.1, dy: 61.3, dz: HIGH }, turn));
        assert_eq!(body, columns, "{turn:?}");
    }
}

/// A side that the cuts took back by a cell or more is where the cuts left it,
/// and so is a top that is flat.
#[test]
fn a_side_that_was_cut_back_keeps_its_place() {
    let rim = (Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, HIGH));
    let body = (Point3::new(-39.0, -39.7, 0.0), Point3::new(39.875, 39.6, 29.9));
    let cut = |top: f64| (Point3::new(-39.0, -40.0, 0.0), Point3::new(40.0, 39.6, top));
    assert_eq!(to_rim(body, rim, rim, false, 0.375), cut(29.9));
    assert_eq!(to_rim(body, rim, rim, true, 0.375), cut(HIGH));
    // The grid has the uncut stock only out to Y 39.9: 39.6 is less than a cell from there.
    let seen = (rim.0, Point3::new(40.0, 39.9, HIGH));
    assert_eq!(to_rim(body, rim, seen, false, 0.375).1.y, 40.0);
}

/// Only an operation whose stock comes from an earlier setup, and no box at
/// quarter turns.
#[test]
fn a_stored_path_on_a_carried_round_reads_stale() {
    let salted = |shape: StockShape, turn: [f64; 3], name: &str, setup: &str| {
        let w = two_setups(shape, turn);
        let stamp = |before: bool| {
            SKIP_RIM_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "M6", &SrcRef::Stock, &slot(), name, Some(setup)).expect("digest");
            SKIP_RIM_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    let plate = || StockShape::Box { dx: 80.0, dy: 60.0, dz: HIGH };
    assert!(salted(round(80.0), FLAT, "Reader", "Setup2"), "the round of Setup1");
    assert!(salted(blank(), FLAT, "Reader", "Setup2"), "the model of Setup1");
    assert!(salted(plate(), [0.0, 0.0, 45.0], "Reader", "Setup2"), "the box of Setup1, turned");
    assert!(!salted(round(80.0), FLAT, "Slot1", "Setup1"), "its own round, no carry");
    assert!(!salted(blank(), FLAT, "Slot1", "Setup1"), "its own model, no carry");
    assert!(!salted(plate(), FLAT, "Reader", "Setup2"), "the box of Setup1");
    assert!(!salted(plate(), OVER, "Reader", "Setup2"), "the box of Setup1, upside down");
}

/// A path that was stored before the repair is out of date, and it does not post
/// until it is generated again.
#[test]
fn a_path_stored_before_the_repair_does_not_post() {
    let w = two_setups(round(80.0), FLAT);
    let mut h = History::default();
    h.execute(&w, crate::commands::ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    let status = || status_of(&w, &crate::model::find_by_name(&w, "Reader").expect("op"));
    SKIP_RIM_SALT.with(|c| c.set(true));
    h.execute(&w, GenerateOperation::new(&w, "Reader").expect("old path"));
    let (before, posts) = (status(), crate::posting::post_setup_unwritten(&w).err());
    SKIP_RIM_SALT.with(|c| c.set(false));
    assert!(before == OpStatus::Ok && posts.is_none(), "the old path posted in the old version: {posts:?}");
    assert!(status() == OpStatus::Stale);
    let why = format!("{:?}", crate::posting::post_setup_unwritten(&w).expect_err("refused"));
    assert!(why.contains("regenerate before posting"), "{why}");
    h.execute(&w, GenerateOperation::new(&w, "Reader").expect("new path"));
    assert!(status() == OpStatus::Ok && crate::posting::post_setup_unwritten(&w).is_ok());
}

/// A path that was judged after #9336 and before #9373 is out of date where the stock
/// comes from a model, and only there.
#[test]
fn a_path_on_a_carried_model_reads_stale_for_the_unseen_metal() {
    let salted = |shape: StockShape, name: &str, setup: &str| {
        let w = two_setups(shape, FLAT);
        let stamp = |before: bool| {
            SKIP_UNSEEN_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "M6", &SrcRef::Stock, &slot(), name, Some(setup)).expect("digest");
            SKIP_UNSEEN_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    assert!(salted(blank(), "Reader", "Setup2"), "the model of Setup1");
    assert!(!salted(blank(), "Slot1", "Setup1"), "its own model, no carry");
    assert!(!salted(round(80.0), "Reader", "Setup2"), "a round");
}

/// The same for a path that was judged after #9373 and before #9406 and #9415.
#[test]
fn a_path_on_a_carried_model_reads_stale_for_the_strips() {
    let salted = |shape: StockShape, name: &str, setup: &str| {
        let w = two_setups(shape, FLAT);
        let stamp = |before: bool| {
            SKIP_STRIP_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "M6", &SrcRef::Stock, &slot(), name, Some(setup)).expect("digest");
            SKIP_STRIP_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    assert!(salted(blank(), "Reader", "Setup2"), "the model of Setup1");
    assert!(!salted(blank(), "Slot1", "Setup1"), "its own model, no carry");
    assert!(!salted(round(80.0), "Reader", "Setup2"), "a round");
}

/// The same for a path that was judged after #9406 and before #9460.
#[test]
fn a_path_on_a_carried_model_reads_stale_for_the_round_cuts() {
    let salted = |shape: StockShape, name: &str, setup: &str| {
        let w = two_setups(shape, FLAT);
        let stamp = |before: bool| {
            SKIP_ROUND_CUT_SALT.with(|c| c.set(before));
            let s = current_stamp(&w, "M6", &SrcRef::Stock, &slot(), name, Some(setup)).expect("digest");
            SKIP_ROUND_CUT_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    assert!(salted(blank(), "Reader", "Setup2"), "the model of Setup1");
    assert!(!salted(blank(), "Slot1", "Setup1"), "its own model, no carry");
    assert!(!salted(round(80.0), "Reader", "Setup2"), "a round");
}
